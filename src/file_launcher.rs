//! Trusted host launcher for source-local raw file capabilities.
use crate::project_fs::LaunchProject;
use std::{
    collections::{BTreeMap, BTreeSet},
    ffi::{OsString, c_void},
    fmt::Write,
    fs::{File, OpenOptions},
    io,
    mem::{MaybeUninit, size_of, size_of_val},
    os::windows::{
        ffi::OsStrExt,
        io::{AsRawHandle, FromRawHandle, OwnedHandle, RawHandle},
    },
    path::Path,
    ptr::{null, null_mut},
};
use syle::ir::adapter_name;

const MAX_GRANTS: usize = 16;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Input,
    Output,
}

struct Grant<'a> {
    path: &'a str,
    mode: Mode,
}

pub(super) fn run(args: &[OsString]) -> Result<u32, (u8, String)> {
    let bad = |message: &'static str| (2, format!("H003: {message}"));
    let executable = Path::new(
        args.first()
            .ok_or_else(|| bad("expected a trusted executable path"))?,
    );
    if executable
        .extension()
        .is_none_or(|ext| !ext.eq_ignore_ascii_case("exe"))
    {
        return Err(bad("expected a trusted .exe path"));
    }
    let (pairs, rest) = args[1..].as_chunks::<2>();
    if !rest.is_empty() || pairs.len() > MAX_GRANTS {
        return Err(bad("expected at most 16 name=path grants"));
    }
    let mut plan = BTreeMap::new();
    let mut paths = BTreeSet::new();
    for [flag, value] in pairs {
        let mode = match flag.to_str() {
            Some("--input") => Mode::Input,
            Some("--output") => Mode::Output,
            _ => return Err(bad("expected --input or --output")),
        };
        let (key, path) = value
            .to_str()
            .and_then(|value| value.split_once('='))
            .ok_or_else(|| bad("expected key=relative/path"))?;
        let valid_key = key.split_once("::").is_some_and(|(module, name)| {
            adapter_name(name)
                && (module == "entry" || module.strip_suffix(".syl").is_some_and(portable_module))
        });
        if !valid_key || !portable_path(path) {
            return Err(bad("invalid capability key or downward path"));
        }
        if plan.contains_key(key) || !paths.insert(path.to_ascii_lowercase()) {
            return Err(bad("duplicate capability key or path"));
        }
        plan.insert(key, Grant { path, mode });
    }

    let launch_error = |error: io::Error| (1, format!("H003: {error}"));
    let mut project = LaunchProject::open(executable).map_err(launch_error)?;
    let mut granted = BTreeMap::new();
    // Check every declared input before carrying out any authorized creation.
    for (&key, grant) in &plan {
        if grant.mode == Mode::Input {
            let file = project.input(grant.path).map_err(|error| {
                launch_error(io::Error::other(format!(
                    "cannot open input {key}: {error}"
                )))
            })?;
            granted.insert(key, (grant.mode, file));
        }
    }
    for (&key, grant) in &plan {
        if grant.mode == Mode::Output {
            let file = project.output(grant.path).map_err(|error| {
                launch_error(io::Error::other(format!(
                    "cannot create output {key}: {error}"
                )))
            })?;
            granted.insert(key, (grant.mode, file));
        }
    }
    launch(&project.executable, granted).map_err(launch_error)
}

fn portable_module(stem: &str) -> bool {
    stem.len() <= 1020
        && !stem.contains('.')
        && stem
            .split('/')
            .next_back()
            .is_some_and(|part| part.len() <= 251)
        && portable_path(stem)
}

fn portable_path(path: &str) -> bool {
    path.len() <= 1024
        && path.split('/').all(|part| {
            !part.is_empty()
                && part.len() <= 255
                && !part.starts_with('.')
                && !part.ends_with('.')
                && part
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
                && !reserved_device(part.split('.').next().unwrap())
        })
}

fn reserved_device(stem: &str) -> bool {
    let upper = stem.to_ascii_uppercase();
    matches!(upper.as_bytes(), b"CON" | b"PRN" | b"AUX" | b"NUL")
        || matches!(
            upper.as_bytes(),
            [b'C', b'O', b'M', digit] | [b'L', b'P', b'T', digit] if digit.is_ascii_digit()
        )
}

#[repr(C)]
struct StartupInfo {
    size: u32,
    reserved: *mut u16,
    desktop: *mut u16,
    title: *mut u16,
    x: u32,
    y: u32,
    width: u32,
    height: u32,
    columns: u32,
    rows: u32,
    fill: u32,
    flags: u32,
    show: u16,
    reserved_size: u16,
    reserved_data: *mut u8,
    input: RawHandle,
    output: RawHandle,
    error: RawHandle,
}

#[repr(C)]
struct StartupInfoEx {
    info: StartupInfo,
    attributes: *mut c_void,
}

#[repr(C)]
struct ProcessInfo {
    process: RawHandle,
    thread: RawHandle,
    process_id: u32,
    thread_id: u32,
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetCurrentProcess() -> RawHandle;
    fn GetStdHandle(which: u32) -> RawHandle;
    fn DuplicateHandle(
        source_process: RawHandle,
        source: RawHandle,
        target_process: RawHandle,
        duplicate: *mut RawHandle,
        access: u32,
        inherit: i32,
        flags: u32,
    ) -> i32;
    fn InitializeProcThreadAttributeList(
        list: *mut c_void,
        count: u32,
        flags: u32,
        bytes: *mut usize,
    ) -> i32;
    fn UpdateProcThreadAttribute(
        list: *mut c_void,
        flags: u32,
        attribute: usize,
        value: *mut c_void,
        bytes: usize,
        previous: *mut c_void,
        returned: *mut usize,
    ) -> i32;
    fn DeleteProcThreadAttributeList(list: *mut c_void);
    fn CreateProcessW(
        application: *const u16,
        command: *mut u16,
        process_security: *const c_void,
        thread_security: *const c_void,
        inherit: i32,
        flags: u32,
        environment: *const c_void,
        directory: *const u16,
        startup: *mut StartupInfo,
        result: *mut ProcessInfo,
    ) -> i32;
    fn WaitForSingleObject(handle: RawHandle, milliseconds: u32) -> u32;
    fn GetExitCodeProcess(handle: RawHandle, status: *mut u32) -> i32;
}

struct Attributes(Vec<MaybeUninit<u128>>);

impl Attributes {
    fn pointer(&mut self) -> *mut c_void {
        self.0.as_mut_ptr().cast()
    }

    fn new() -> io::Result<Self> {
        let mut size = 0;
        // SAFETY: a null list requests the required buffer size.
        unsafe { InitializeProcThreadAttributeList(null_mut(), 1, 0, &mut size) };
        if size == 0 || size > 65_536 {
            return Err(io::Error::other("invalid process attribute size"));
        }
        let storage = vec![MaybeUninit::uninit(); size.div_ceil(size_of::<u128>())];
        let mut initialized = storage;
        // SAFETY: initialized owns an aligned allocation of at least size bytes.
        if unsafe {
            InitializeProcThreadAttributeList(initialized.as_mut_ptr().cast(), 1, 0, &mut size)
        } == 0
        {
            return Err(io::Error::last_os_error());
        }
        Ok(Self(initialized))
    }

    fn restrict(&mut self, handles: &mut [RawHandle]) -> io::Result<()> {
        const PROC_THREAD_ATTRIBUTE_HANDLE_LIST: usize = 0x0002_0002;
        // SAFETY: this list is initialized. Its borrowed handle array remains
        // live and unmodified until CreateProcessW and attribute-list deletion.
        if unsafe {
            UpdateProcThreadAttribute(
                self.pointer(),
                0,
                PROC_THREAD_ATTRIBUTE_HANDLE_LIST,
                handles.as_mut_ptr().cast(),
                size_of_val(handles),
                null_mut(),
                null_mut(),
            )
        } == 0
        {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }
}

impl Drop for Attributes {
    fn drop(&mut self) {
        // SAFETY: Self is created only after its list is initialized.
        unsafe { DeleteProcThreadAttributeList(self.pointer()) };
    }
}

fn duplicate(handle: RawHandle) -> io::Result<OwnedHandle> {
    let mut copied = null_mut();
    // SAFETY: the caller owns or borrows the live input handle. The current
    // process pseudo-handle is used only to identify the duplication endpoints.
    let success = unsafe {
        let current = GetCurrentProcess();
        DuplicateHandle(current, handle, current, &mut copied, 0, 1, 2)
    };
    if success == 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: a successful DuplicateHandle returned a new owned handle.
    Ok(unsafe { OwnedHandle::from_raw_handle(copied) })
}

fn std_handle(which: u32) -> io::Result<OwnedHandle> {
    // SAFETY: GetStdHandle returns a borrowed process standard handle.
    let raw = unsafe { GetStdHandle(which) };
    if !raw.is_null() && raw.addr() != usize::MAX {
        return duplicate(raw);
    }
    let file = OpenOptions::new()
        .read(which == (-10i32) as u32)
        .write(which != (-10i32) as u32)
        .open("NUL")?;
    duplicate(file.as_raw_handle())
}

fn launch(executable: &Path, opened: BTreeMap<&str, (Mode, File)>) -> io::Result<u32> {
    const STARTF_USESTDHANDLES: u32 = 0x0000_0100;
    const EXTENDED_STARTUPINFO_PRESENT: u32 = 0x0008_0000;
    let standard = [
        std_handle((-10i32) as u32)?,
        std_handle((-11i32) as u32)?,
        std_handle((-12i32) as u32)?,
    ];
    let mut startup_command = String::from("SYLECAP1 ");
    let mut grants = Vec::with_capacity(opened.len());
    for (key, (mode, file)) in opened {
        let handle = duplicate(file.as_raw_handle())?;
        let direction = match mode {
            Mode::Input => 'r',
            Mode::Output => 'w',
        };
        write!(
            startup_command,
            "{direction},{key},{:016x};",
            handle.as_raw_handle().addr()
        )
        .unwrap();
        grants.push(handle);
    }

    let app: Vec<_> = executable.as_os_str().encode_wide().chain([0]).collect();
    let mut command: Vec<_> = startup_command.encode_utf16().chain([0]).collect();
    let mut handles: Vec<_> = standard
        .iter()
        .chain(&grants)
        .map(OwnedHandle::as_raw_handle)
        .collect();
    let mut attributes = Attributes::new()?;
    attributes.restrict(&mut handles)?;

    // SAFETY: all fields are integers or nullable Win32 pointers. The
    // documented startup flags allow the unused optional fields to be zero.
    let mut startup: StartupInfoEx = unsafe { std::mem::zeroed() };
    startup.info.size = size_of::<StartupInfoEx>() as u32;
    startup.info.flags = STARTF_USESTDHANDLES;
    startup.info.input = standard[0].as_raw_handle();
    startup.info.output = standard[1].as_raw_handle();
    startup.info.error = standard[2].as_raw_handle();
    startup.attributes = attributes.pointer();
    let mut result = MaybeUninit::<ProcessInfo>::uninit();

    // SAFETY: app and command are NUL terminated with command uniquely writable.
    // The initialized attribute list references the live inherited duplicates.
    // The output points to exactly one uninitialized PROCESS_INFORMATION.
    let success = unsafe {
        CreateProcessW(
            app.as_ptr(),
            command.as_mut_ptr(),
            null(),
            null(),
            1,
            EXTENDED_STARTUPINFO_PRESENT,
            null(),
            null(),
            &mut startup.info,
            result.as_mut_ptr(),
        )
    };
    if success == 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: success wrote the complete structure and returned two owned handles.
    let result = unsafe { result.assume_init() };
    let (process, thread) = unsafe {
        (
            OwnedHandle::from_raw_handle(result.process),
            OwnedHandle::from_raw_handle(result.thread),
        )
    };
    drop((attributes, handles, standard, grants, thread));

    // SAFETY: process keeps the newly created process handle live until completion.
    if unsafe { WaitForSingleObject(process.as_raw_handle(), u32::MAX) } != 0 {
        return Err(io::Error::last_os_error());
    }
    let mut status = 0;
    // SAFETY: status is writable and the completed process handle is still live.
    if unsafe { GetExitCodeProcess(process.as_raw_handle(), &mut status) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(status)
}
