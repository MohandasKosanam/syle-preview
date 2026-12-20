//! Locate the compiler tools from the caller's installed Visual Studio.
use std::{
    env,
    ffi::OsStr,
    fs, io,
    path::{Component, Path, PathBuf, Prefix},
    process::Command,
};

pub fn setting_path(name: &str) -> io::Result<Option<PathBuf>> {
    env::var_os(name)
        .map(|v| absolute(Path::new(&v), name))
        .transpose()
}

pub fn absolute(path: &Path, name: &str) -> io::Result<PathBuf> {
    let disk_or_share = matches!(path.components().next(), Some(Component::Prefix(p)) if
        matches!(p.kind(), Prefix::Disk(_) | Prefix::UNC(_, _) | Prefix::VerbatimDisk(_) | Prefix::VerbatimUNC(_, _)));
    if !disk_or_share || !path.is_absolute() {
        return Err(io::Error::other(format!(
            "TC001: {name} requires an absolute filesystem path"
        )));
    }
    Ok(path.to_owned())
}

pub fn version(value: &str) -> Option<Vec<u32>> {
    let parts: Vec<_> = value
        .split('.')
        .map(|s| {
            if s.is_empty() || !s.bytes().all(|c| c.is_ascii_digit()) {
                None
            } else {
                s.parse().ok()
            }
        })
        .collect::<Option<_>>()?;
    (parts.len() >= 2).then_some(parts)
}

pub fn failure(code: &str, component: &str, e: io::Error) -> io::Error {
    if e.kind() == io::ErrorKind::PermissionDenied || matches!(e.raw_os_error(), Some(32 | 33)) {
        io::Error::new(
            e.kind(),
            format!("TC005: cannot access {component}; check permissions and file locks"),
        )
    } else {
        io::Error::new(
            e.kind(),
            format!("{code}: {component} unavailable ({})", e.kind()),
        )
    }
}

fn default_bin(installation: &Path) -> io::Result<PathBuf> {
    let vc = installation.join("VC");
    let value = fs::read_to_string(vc.join("Auxiliary/Build/Microsoft.VCToolsVersion.default.txt"))
        .map_err(|e| {
            failure(
                "TC002",
                "default MSVC toolset version; check Visual Studio C++ tools",
                e,
            )
        })?;
    let name = value.trim();
    version(name).ok_or_else(|| {
        io::Error::other("TC006: unusable default MSVC version; set VCToolsInstallDir")
    })?;
    Ok(vc
        .join("Tools/MSVC")
        .join(OsStr::new(name))
        .join("bin/Hostx64/x64"))
}

// A single complete installation in the conventional layout avoids a locator subprocess.
// Multiple candidates are delegated to Visual Studio's own newest-instance selection.
fn conventional_bin(tool: &str) -> io::Result<Option<PathBuf>> {
    let mut bins = std::collections::BTreeSet::new();
    for variable in ["ProgramFiles", "ProgramFiles(x86)"] {
        let Some(root) = setting_path(variable)? else {
            continue;
        };
        let base = root.join("Microsoft Visual Studio");
        let years = match fs::read_dir(&base) {
            Ok(entries) => entries,
            Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
            Err(e) => return Err(failure("TC002", "Visual Studio installation directory", e)),
        };
        for entry in years {
            let year =
                entry.map_err(|e| failure("TC002", "Visual Studio installation directory", e))?;
            if !year
                .file_name()
                .to_str()
                .is_some_and(|s| !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit()))
            {
                continue;
            }
            for edition in ["Community", "Professional", "Enterprise", "BuildTools"] {
                match default_bin(&year.path().join(edition)) {
                    Ok(bin)
                        if bin
                            .join(tool)
                            .try_exists()
                            .map_err(|e| failure("TC002", "MSVC tools", e))? =>
                    {
                        bins.insert(bin);
                    }
                    Err(e) if e.kind() == io::ErrorKind::PermissionDenied => return Err(e),
                    _ => continue,
                }
            }
        }
    }
    Ok(if bins.len() == 1 {
        bins.pop_first()
    } else {
        None
    })
}

pub fn tool_dir(tool: &str) -> io::Result<PathBuf> {
    if let Some(root) = setting_path("VCToolsInstallDir")? {
        return Ok(root.join("bin/Hostx64/x64"));
    }
    let installation = if let Some(root) = setting_path("VSINSTALLDIR")? {
        root
    } else if let Some(bin) = conventional_bin(tool)? {
        return Ok(bin);
    } else {
        let root = setting_path("ProgramFiles(x86)")?.ok_or_else(|| io::Error::other(
            "TC002: Visual Studio locator unavailable; use an x64 developer shell or configure the toolchain"))?;
        let finder = root.join("Microsoft Visual Studio/Installer/vswhere.exe");
        let result = Command::new(&finder)
            .current_dir(finder.parent().unwrap())
            .args([
                "-latest",
                "-products",
                "*",
                "-requires",
                "Microsoft.VisualStudio.Component.VC.Tools.x86.x64",
                "-property",
                "installationPath",
                "-utf8",
            ])
            .output()
            .map_err(|e| {
                failure(
                    "TC002",
                    "Visual Studio locator; install MSVC x64 C++ tools or configure the toolchain",
                    e,
                )
            })?;
        let text = std::str::from_utf8(&result.stdout)
            .map_err(|_| io::Error::other("TC006: invalid UTF-8 from Visual Studio locator"))?;
        let mut paths = text
            .trim_start_matches('\u{feff}')
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty());
        let first = paths.next().filter(|_| result.status.success()).ok_or_else(|| io::Error::other(
            "TC002: no usable Visual Studio installation; install MSVC x64 tools or set VCToolsInstallDir"))?;
        if paths.next().is_some() {
            return Err(io::Error::other(
                "TC006: ambiguous Visual Studio locator result; set VCToolsInstallDir",
            ));
        }
        absolute(Path::new(first), "Visual Studio locator result")?
    };
    default_bin(&installation)
}
