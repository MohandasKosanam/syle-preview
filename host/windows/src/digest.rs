use std::io;

pub fn sha256(bytes: &[u8]) -> io::Result<String> {
    use std::{ffi::c_void, fmt::Write, ptr};

    #[link(name = "bcrypt")]
    unsafe extern "system" {
        fn BCryptHash(
            algorithm: *mut c_void,
            secret: *const u8,
            secret_len: u32,
            input: *const u8,
            input_len: u32,
            output: *mut u8,
            output_len: u32,
        ) -> i32;
    }

    const BCRYPT_SHA256_ALG_HANDLE: usize = 0x41;
    let mut digest = [0u8; 32];
    let len = u32::try_from(bytes.len()).map_err(io::Error::other)?;
    // SAFETY: use the documented SHA-256 pseudo-handle with no secret. The
    // synchronous call receives live input and writable output of exact lengths.
    let status = unsafe {
        BCryptHash(
            ptr::without_provenance_mut(BCRYPT_SHA256_ALG_HANDLE),
            ptr::null(),
            0,
            bytes.as_ptr(),
            len,
            digest.as_mut_ptr(),
            digest.len() as u32,
        )
    };
    if status != 0 {
        return Err(io::Error::other(format!(
            "SHA-256 provider status {status:#010x}"
        )));
    }
    let mut result = String::with_capacity(64);
    for byte in digest {
        write!(&mut result, "{byte:02x}").unwrap();
    }
    Ok(result)
}
