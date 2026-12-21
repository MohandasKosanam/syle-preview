//! Windows create-only formatter staging with a caller/SYSTEM-only DACL.
#![cfg(windows)]

use std::{
    ffi::c_void,
    io,
    os::windows::{
        ffi::OsStrExt,
        io::{AsRawHandle, FromRawHandle, OwnedHandle, RawHandle},
    },
    path::Path,
    ptr,
};

#[repr(C)]
struct SecurityAttributes {
    length: u32,
    descriptor: *mut c_void,
    inherit_handle: i32,
}

#[repr(C)]
struct TokenUser {
    sid: *mut c_void,
    attributes: u32,
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetCurrentProcess() -> RawHandle;
    fn CreateDirectoryW(name: *const u16, attributes: *mut SecurityAttributes) -> i32;
    fn LocalFree(memory: *mut c_void) -> *mut c_void;
    fn GetVolumePathNameW(file: *const u16, root: *mut u16, root_length: u32) -> i32;
    fn GetVolumeInformationW(
        root: *const u16,
        name: *mut u16,
        name_size: u32,
        serial: *mut u32,
        max_component: *mut u32,
        flags: *mut u32,
        filesystem_name: *mut u16,
        filesystem_name_size: u32,
    ) -> i32;
}
#[link(name = "advapi32")]
unsafe extern "system" {
    fn OpenProcessToken(process: RawHandle, access: u32, token: *mut RawHandle) -> i32;
    fn GetTokenInformation(
        token: RawHandle,
        class: u32,
        data: *mut c_void,
        size: u32,
        needed: *mut u32,
    ) -> i32;
    fn ConvertSidToStringSidW(sid: *mut c_void, text: *mut *mut u16) -> i32;
    fn ConvertStringSecurityDescriptorToSecurityDescriptorW(
        text: *const u16,
        version: u32,
        descriptor: *mut *mut c_void,
        size: *mut u32,
    ) -> i32;
}

struct LocalMemory(*mut c_void);
impl Drop for LocalMemory {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: these allocations are returned by Win32 LocalAlloc APIs.
            unsafe {
                LocalFree(self.0);
            }
        }
    }
}

fn user_sid() -> io::Result<String> {
    const TOKEN_QUERY: u32 = 8;
    const TOKEN_USER: u32 = 1;
    let mut handle: RawHandle = ptr::null_mut();
    // SAFETY: the output pointer owns one writable handle slot; the
    // pseudo process handle is valid for OpenProcessToken.
    if unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut handle) } == 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: OpenProcessToken returned a new handle owned by this caller.
    let token = unsafe { OwnedHandle::from_raw_handle(handle) };
    let mut needed = 0u32;
    // SAFETY: a null buffer and zero capacity only query the required size.
    unsafe {
        GetTokenInformation(
            token.as_raw_handle(),
            TOKEN_USER,
            ptr::null_mut(),
            0,
            &mut needed,
        );
    }
    if !(size_of::<TokenUser>() as u32..=4096).contains(&needed) {
        return Err(io::Error::other(
            "could not obtain a bounded Windows user SID",
        ));
    }
    let mut buffer = vec![0usize; (needed as usize).div_ceil(size_of::<usize>())];
    // SAFETY: the buffer is aligned for TokenUser; its allocation is at
    // least needed bytes and remains live until the SID is converted.
    if unsafe {
        GetTokenInformation(
            token.as_raw_handle(),
            TOKEN_USER,
            buffer.as_mut_ptr().cast(),
            needed,
            &mut needed,
        )
    } == 0
    {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: TokenUser was successfully written to the aligned buffer.
    let sid = unsafe { (*buffer.as_ptr().cast::<TokenUser>()).sid };
    let mut text = ptr::null_mut();
    // SAFETY: sid belongs to this validated token-user buffer.
    if unsafe { ConvertSidToStringSidW(sid, &mut text) } == 0 {
        return Err(io::Error::last_os_error());
    }
    let allocation = LocalMemory(text.cast());
    // SAFETY: the conversion returns a NUL-terminated allocated SID string.
    // Windows SIDs have at most 15 subauthorities. Bound the scan as well.
    let mut length = 0;
    while length < 256 && unsafe { *allocation.0.cast::<u16>().add(length) } != 0 {
        length += 1;
    }
    if length == 256 {
        return Err(io::Error::other("Windows SID exceeded its string bound"));
    }
    // SAFETY: the scan measured the live NUL-terminated allocation.
    let value = String::from_utf16(unsafe {
        std::slice::from_raw_parts(allocation.0.cast::<u16>(), length)
    })
    .map_err(io::Error::other)?;
    if !value.starts_with("S-")
        || !value[2..]
            .bytes()
            .all(|byte| byte.is_ascii_digit() || byte == b'-')
    {
        return Err(io::Error::other("unexpected Windows SID spelling"));
    }
    Ok(value)
}

/// Create a fresh directory with explicit inheritable access for the current
/// account and SYSTEM. No source bytes are written until creation succeeds.
pub(super) fn create(path: &Path) -> io::Result<()> {
    const FILE_PERSISTENT_ACLS: u32 = 8;
    let parent = path
        .parent()
        .ok_or_else(|| io::Error::other("missing formatter staging parent"))?;
    let parent: Vec<u16> = parent.as_os_str().encode_wide().chain(Some(0)).collect();
    let mut volume = vec![0u16; 32_768];
    // SAFETY: parent is a terminated path; volume has the advertised capacity.
    if unsafe { GetVolumePathNameW(parent.as_ptr(), volume.as_mut_ptr(), volume.len() as u32) } == 0
    {
        return Err(io::Error::last_os_error());
    }
    let mut flags = 0;
    // SAFETY: volume is the terminated volume path from Win32. Only the
    // mandatory output flags pointer is supplied.
    if unsafe {
        GetVolumeInformationW(
            volume.as_ptr(),
            ptr::null_mut(),
            0,
            ptr::null_mut(),
            ptr::null_mut(),
            &mut flags,
            ptr::null_mut(),
            0,
        )
    } == 0
    {
        return Err(io::Error::last_os_error());
    }
    if flags & FILE_PERSISTENT_ACLS == 0 {
        return Err(io::Error::other(
            "formatter staging requires persistent filesystem ACLs",
        ));
    }
    let sid = user_sid()?;
    let sddl = format!("D:P(A;OICI;FA;;;{sid})(A;OICI;FA;;;SY)");
    let descriptor_text: Vec<u16> = sddl.encode_utf16().chain(Some(0)).collect();
    let mut descriptor = ptr::null_mut();
    // SAFETY: the input is NUL-terminated SDDL; the output receives a
    // LocalAlloc-owned security descriptor. Version 1 is the SDDL revision.
    if unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            descriptor_text.as_ptr(),
            1,
            &mut descriptor,
            ptr::null_mut(),
        )
    } == 0
    {
        return Err(io::Error::last_os_error());
    }
    let allocation = LocalMemory(descriptor);
    let mut attributes = SecurityAttributes {
        length: size_of::<SecurityAttributes>() as u32,
        descriptor: allocation.0,
        inherit_handle: 0,
    };
    let name: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    // SAFETY: the path and SECURITY_ATTRIBUTES, including the descriptor,
    // remain live for the synchronous create-only call.
    if unsafe { CreateDirectoryW(name.as_ptr(), &mut attributes) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[link(name = "advapi32")]
    unsafe extern "system" {
        fn GetNamedSecurityInfoW(
            name: *const u16,
            object_type: u32,
            info: u32,
            owner: *mut *mut c_void,
            group: *mut *mut c_void,
            dacl: *mut *mut c_void,
            sacl: *mut *mut c_void,
            descriptor: *mut *mut c_void,
        ) -> u32;
        fn ConvertSecurityDescriptorToStringSecurityDescriptorW(
            descriptor: *mut c_void,
            revision: u32,
            info: u32,
            text: *mut *mut u16,
            length: *mut u32,
        ) -> i32;
    }
    fn dacl(path: &Path) -> String {
        let name: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
        let mut descriptor = ptr::null_mut();
        let mut acl = ptr::null_mut();
        // SAFETY: all input and output buffers are valid for the synchronous
        // Win32 security descriptor query and returned LocalAlloc ownership.
        assert_eq!(
            unsafe {
                GetNamedSecurityInfoW(
                    name.as_ptr(),
                    1,
                    4,
                    ptr::null_mut(),
                    ptr::null_mut(),
                    &mut acl,
                    ptr::null_mut(),
                    &mut descriptor,
                )
            },
            0
        );
        let descriptor = LocalMemory(descriptor);
        let mut text = ptr::null_mut();
        let mut length = 0;
        // SAFETY: the returned descriptor remains live until conversion.
        assert_ne!(
            unsafe {
                ConvertSecurityDescriptorToStringSecurityDescriptorW(
                    descriptor.0,
                    1,
                    4,
                    &mut text,
                    &mut length,
                )
            },
            0
        );
        let text = LocalMemory(text.cast());
        assert!((1..4096).contains(&length));
        // SAFETY: length is the documented UTF-16 string length including NUL.
        String::from_utf16(unsafe {
            std::slice::from_raw_parts(text.0.cast::<u16>(), length as usize - 1)
        })
        .unwrap()
    }

    #[test]
    fn staging_directory_and_child_are_caller_and_system_only() {
        let scratch = std::env::temp_dir().join(format!("syle-fmt-acl-{}", std::process::id()));
        create(&scratch).unwrap();
        let child = scratch.join("test");
        std::fs::write(&child, b"test").unwrap();
        let sid = user_sid().unwrap();
        let parent_acl = dacl(&scratch);
        let child_acl = dacl(&child);
        assert!(parent_acl.starts_with("D:P"));
        for actual in [parent_acl, child_acl] {
            assert_eq!(actual.matches('(').count(), 2);
            assert!(actual.contains(&format!(";;;{sid})")) && actual.contains(";;;SY)"));
        }
        std::fs::remove_file(child).unwrap();
        std::fs::remove_dir(scratch).unwrap();
    }
}
