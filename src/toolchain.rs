use crate::msvc::{absolute, failure, setting_path, tool_dir, version};
use std::{
    env,
    fs::{self, File},
    io::{self, Read, Seek, SeekFrom},
    path::{Path, PathBuf},
};

pub(crate) struct Toolchain {
    pub linker: PathBuf,
    pub kernel32: PathBuf,
}

fn installed_sdk() -> io::Result<PathBuf> {
    if let Some(programs) = setting_path("ProgramFiles(x86)")? {
        let root = programs.join("Windows Kits/10");
        if root
            .join("Lib")
            .try_exists()
            .map_err(|e| failure("TC003", "Windows SDK root", e))?
        {
            return Ok(root);
        }
    }
    let missing = || {
        io::Error::other(
            "TC003: Windows SDK root unavailable; install the x64 SDK or set WindowsSdkDir",
        )
    };
    let system = setting_path("SystemRoot")?
        .ok_or_else(missing)?
        .join("System32");
    let query = std::process::Command::new(system.join("reg.exe"))
        .current_dir(&system)
        .args([
            "query",
            r"HKLM\SOFTWARE\Microsoft\Windows Kits\Installed Roots",
            "/v",
            "KitsRoot10",
            "/reg:64",
        ])
        .output()
        .map_err(|e| failure("TC003", "SDK registry lookup; set WindowsSdkDir", e))?;
    if !query.status.success() {
        return Err(missing());
    }
    let text = std::str::from_utf8(&query.stdout).map_err(|_| {
        io::Error::other("TC006: SDK registry path encoding unavailable; set WindowsSdkDir")
    })?;
    for line in text.lines() {
        if let Some(value) = line
            .trim_start()
            .strip_prefix("KitsRoot10")
            .and_then(|s| s.trim_start().strip_prefix("REG_SZ"))
        {
            return absolute(Path::new(value.trim()), "KitsRoot10");
        }
    }
    Err(missing())
}

fn sdk_library() -> io::Result<PathBuf> {
    let root = match setting_path("WindowsSdkDir")? {
        Some(root) => root,
        None => installed_sdk()?,
    };
    let libs = root.join("Lib");
    let suffix = Path::new("um/x64/kernel32.lib");
    if let Some(raw) = env::var_os("WindowsSDKVersion") {
        let selected = raw.to_str().unwrap_or("").trim_end_matches(['\\', '/']);
        version(selected).ok_or_else(|| {
            io::Error::other("TC001: WindowsSDKVersion must be a dotted numeric version")
        })?;
        return Ok(libs.join(selected).join(suffix));
    }
    let dirs = fs::read_dir(libs).map_err(|e| {
        failure(
            "TC003",
            "Windows SDK Lib directory; install the x64 Windows SDK or set WindowsSdkDir",
            e,
        )
    })?;
    let mut versions = Vec::new();
    for entry in dirs {
        let entry = entry.map_err(|e| failure("TC003", "Windows SDK version directory", e))?;
        if let Some(key) = entry.file_name().to_str().and_then(version) {
            versions.push((key, entry.path()));
        }
    }
    versions.sort_unstable();
    for (_, path) in versions.into_iter().rev() {
        let lib = path.join(suffix);
        if lib
            .try_exists()
            .map_err(|e| failure("TC003", "x64 Windows SDK import library", e))?
        {
            return Ok(lib);
        }
    }
    Err(io::Error::other(
        "TC003: no x64 kernel32.lib; install the Windows SDK or set SYLE_KERNEL32_LIB with SYLE_LINK_EXE",
    ))
}

fn x64_image(file: &mut File) -> io::Result<bool> {
    let mut dos = [0; 64];
    file.read_exact(&mut dos)?;
    if &dos[..2] != b"MZ" {
        return Ok(false);
    }
    file.seek(SeekFrom::Start(
        u32::from_le_bytes(dos[60..64].try_into().unwrap()).into(),
    ))?;
    let mut header = [0; 26];
    file.read_exact(&mut header)?;
    Ok(&header[..6] == b"PE\0\0\x64\x86"
        && header[24..26] == [0x0b, 0x02]
        && u16::from_le_bytes([header[22], header[23]]) & 0x2002 == 2)
}

// Skip the COFF archive's metadata members, then check its first object's machine.
// LINK /machine:x64 checks the objects actually selected to satisfy runtime imports.
fn x64_library(file: &mut File) -> io::Result<bool> {
    let mut magic = [0; 8];
    file.read_exact(&mut magic)?;
    if &magic != b"!<arch>\n" {
        return Ok(false);
    }
    let length = file.metadata()?.len();
    loop {
        let mut header = [0; 60];
        file.read_exact(&mut header)?;
        if &header[58..] != b"\x60\n" {
            return Ok(false);
        }
        let Some(size) = std::str::from_utf8(&header[48..58])
            .ok()
            .and_then(|s| s.trim().parse::<u64>().ok())
        else {
            return Ok(false);
        };
        let start = file.stream_position()?;
        if size > length.saturating_sub(start) {
            return Ok(false);
        }
        let name = std::str::from_utf8(&header[..16]).unwrap_or("").trim_end();
        if matches!(name, "/" | "//" | "/SYM64/") {
            file.seek(SeekFrom::Start(start + size + (size % 2)))?;
            continue;
        }
        if size < 8 {
            return Ok(false);
        }
        let mut object = [0; 8];
        file.read_exact(&mut object)?;
        let machine = if object[..4] == [0, 0, 255, 255] {
            &object[6..8]
        } else {
            &object[..2]
        };
        return Ok(machine == [0x64, 0x86]);
    }
}

fn validate(
    path: &Path,
    name: &str,
    missing: &str,
    test: fn(&mut File) -> io::Result<bool>,
) -> io::Result<()> {
    if !path
        .file_name()
        .is_some_and(|s| s.eq_ignore_ascii_case(name))
    {
        return Err(io::Error::other(format!(
            "TC001: expected an absolute path ending in {name}"
        )));
    }
    let mut f = File::open(path).map_err(|e| {
        failure(
            missing,
            &format!("{name}; check x64 toolchain installation or override paths"),
            e,
        )
    })?;
    validate_open(&mut f, name, missing, test)
}

fn validate_open(
    file: &mut File,
    name: &str,
    missing: &str,
    test: fn(&mut File) -> io::Result<bool>,
) -> io::Result<()> {
    match test(file) {
        Ok(true) => Ok(()),
        Err(e) if e.kind() != io::ErrorKind::UnexpectedEof => Err(failure(missing, name, e)),
        _ => Err(io::Error::other(format!(
            "TC004: {name} is incompatible; select MSVC Hostx64/x64 and an x64 Windows SDK import library"
        ))),
    }
}

fn installed() -> io::Result<(PathBuf, PathBuf)> {
    if env::var_os("VSCMD_ARG_TGT_ARCH")
        .is_some_and(|s| !s.eq_ignore_ascii_case("x64") && !s.eq_ignore_ascii_case("amd64"))
    {
        return Err(io::Error::other(
            "TC004: select an x64 developer shell or configure the explicit x64 toolchain pair",
        ));
    }
    Ok((tool_dir("link.exe")?.join("link.exe"), sdk_library()?))
}

pub(crate) fn discover() -> io::Result<Toolchain> {
    let (linker, kernel32) = match (
        env::var_os("SYLE_LINK_EXE"),
        env::var_os("SYLE_KERNEL32_LIB"),
    ) {
        (Some(link), Some(lib)) => (
            absolute(Path::new(&link), "SYLE_LINK_EXE")?,
            absolute(Path::new(&lib), "SYLE_KERNEL32_LIB")?,
        ),
        (None, None) => installed()?,
        _ => {
            return Err(io::Error::other(
                "TC001: set both SYLE_LINK_EXE and SYLE_KERNEL32_LIB to absolute paths, or unset both",
            ));
        }
    };
    validate(&linker, "link.exe", "TC002", x64_image)?;
    validate(&kernel32, "kernel32.lib", "TC003", x64_library)?;
    Ok(Toolchain { linker, kernel32 })
}

#[cfg(windows)]
pub(crate) fn discover_bootstrap() -> io::Result<(Toolchain, [File; 2])> {
    use std::{fs::OpenOptions, os::windows::fs::OpenOptionsExt};

    if env::var_os("SYLE_LINK_EXE").is_some() || env::var_os("SYLE_KERNEL32_LIB").is_some() {
        return Err(io::Error::other(
            "TC001: bootstrap emission requires the installed toolchain without direct file overrides",
        ));
    }
    let pin = |path: &Path,
               name: &str,
               code: &str,
               test: fn(&mut File) -> io::Result<bool>|
     -> io::Result<(PathBuf, File)> {
        let path = fs::canonicalize(path).map_err(|e| failure(code, name, e))?;
        if !path
            .file_name()
            .is_some_and(|s| s.eq_ignore_ascii_case(name))
        {
            return Err(io::Error::other(format!(
                "TC001: expected installed {name}"
            )));
        }
        let mut file = OpenOptions::new()
            .read(true)
            .share_mode(1) // FILE_SHARE_READ
            .open(&path)
            .map_err(|e| failure(code, name, e))?;
        if !file.metadata()?.is_file() {
            return Err(io::Error::other(format!("TC001: expected regular {name}")));
        }
        validate_open(&mut file, name, code, test)?;
        file.rewind()?;
        Ok((path, file))
    };
    let (linker, kernel32) = installed()?;
    let (linker, linker_file) = pin(&linker, "link.exe", "TC002", x64_image)?;
    let (kernel32, kernel32_file) = pin(&kernel32, "kernel32.lib", "TC003", x64_library)?;
    Ok((Toolchain { linker, kernel32 }, [linker_file, kernel32_file]))
}

pub(crate) fn check_output(path: &Path) -> io::Result<()> {
    let valid = File::open(path).and_then(|mut f| x64_image(&mut f));
    if matches!(valid, Ok(true)) {
        Ok(())
    } else {
        Err(io::Error::other(
            "TC007: linker did not produce a Windows x64 PE32+ executable; verify the selected native tools",
        ))
    }
}
