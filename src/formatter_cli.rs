//! File-oriented formatter command. The browser calls the same formatter library.
use std::{
    collections::BTreeMap,
    ffi::OsString,
    fs,
    io::{self, Read, Write},
    path::Path,
};

use syle::{
    Edition, Timings, formatter,
    ir::{Profile, Program},
    source::MAX_BYTES,
};

#[cfg(windows)]
#[path = "formatter_cli/stage.rs"]
mod stage;

const USAGE: &str =
    "syle fmt [--check] [--edition genesis|evolution] [--target p32|p64] <source.syl>";

pub(super) fn run(args: &[OsString]) -> Result<(), (u8, String)> {
    let usage = || (2, USAGE.to_owned());
    let mut check = false;
    let mut edition = None;
    let mut profile = None;
    let mut path = None;
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--check") if !check => check = true,
            Some("--edition") if edition.is_none() => {
                edition = Some(match args.next().and_then(|s| s.to_str()) {
                    Some("genesis") => Edition::Genesis,
                    Some("evolution") => Edition::Evolution,
                    _ => return Err(usage()),
                });
            }
            Some("--target") if profile.is_none() => {
                profile = Some(match args.next().and_then(|s| s.to_str()) {
                    Some("p32") => Profile::P32,
                    Some("p64") => Profile::P64,
                    _ => return Err(usage()),
                });
            }
            Some(flag) if flag.starts_with('-') => return Err(usage()),
            _ if path.is_none() => path = Some(Path::new(arg)),
            _ => return Err(usage()),
        }
    }
    let path = path.ok_or_else(usage)?;
    if path
        .extension()
        .is_none_or(|s| !s.eq_ignore_ascii_case("syl"))
    {
        return Err((2, "expected a .syl source path".into()));
    }
    let edition = edition.unwrap_or(Edition::Genesis);
    let profile = profile.unwrap_or(Profile::P64);
    let fail = |e: io::Error| (1, format!("{}: {e}", path.display()));
    #[cfg(windows)]
    let file = crate::project_fs::formatter_input(path).map_err(fail)?;
    #[cfg(not(windows))]
    let file = fs::File::open(path).map_err(fail)?;
    let mut source = Vec::new();
    (&file)
        .take(MAX_BYTES as u64 + 1)
        .read_to_end(&mut source)
        .map_err(fail)?;

    // A module-only source has a real declaration-only grammar role. Keep
    // its role explicit for parsing and for validation through a synthetic
    // entry importing exactly that module snapshot.
    let (formatted, entry) = match formatter::format_unit(&source, edition, true) {
        Ok(formatted) => (formatted, true),
        Err(error) if edition != Edition::Genesis => {
            match formatter::format_unit(&source, edition, false) {
                Ok(formatted) => (formatted, false),
                Err(_) => return Err((1, error.render(path, &source))),
            }
        }
        Err(error) => return Err((1, error.render(path, &source))),
    };

    if edition == Edition::Genesis {
        let before = syle::compile_edition(&source, profile, edition, &mut Timings::default())
            .map_err(|e| (1, e.render(path, &source)))?;
        let after = syle::compile_edition(
            formatted.as_bytes(),
            profile,
            edition,
            &mut Timings::default(),
        )
        .map_err(|e| {
            (
                1,
                format!(
                    "formatter validation failed: {}",
                    e.render(path, formatted.as_bytes())
                ),
            )
        })?;
        verify_meaning(&before, &after)?;
    } else {
        validate_project(
            path,
            &file,
            &source,
            formatted.as_bytes(),
            edition,
            profile,
            entry,
        )?;
    }
    if source == formatted.as_bytes() {
        return Ok(());
    }
    if check {
        return Err((
            1,
            format!("{}: FMT001: source requires formatting", path.display()),
        ));
    }
    #[cfg(windows)]
    write_source(path, file, &source, formatted.as_bytes()).map_err(fail)?;
    #[cfg(not(windows))]
    return Err((
        2,
        "in-place formatting requires Windows in this preview".into(),
    ));
    Ok(())
}

fn verify_meaning(before: &Program, after: &Program) -> Result<(), (u8, String)> {
    if !syle::same_meaning(before, after) {
        return Err((
            1,
            "FMT002: canonical program changed during formatting".into(),
        ));
    }
    Ok(())
}

fn validate_project(
    path: &Path,
    file: &fs::File,
    source: &[u8],
    formatted: &[u8],
    edition: Edition,
    profile: Profile,
    entry: bool,
) -> Result<(), (u8, String)> {
    let module = if entry {
        None
    } else {
        let name = path
            .file_name()
            .and_then(|s| s.to_str())
            .filter(|name| {
                name.ends_with(".syl")
                    && name[..name.len() - 4]
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
            })
            .ok_or((
                1,
                "FMT003: module filenames must be portable .syl paths".into(),
            ))?;
        Some((
            name,
            format!("Import \"{name}\" as formatter_unit\nYield 0\n"),
        ))
    };
    let synthetic = path.with_file_name("<formatter-entry>");
    let root = if entry { path } else { &synthetic };
    let first = module.as_ref().map_or(source, |(_, text)| text.as_bytes());
    let second = module
        .as_ref()
        .map_or(formatted, |(_, text)| text.as_bytes());
    let mut snapshots = BTreeMap::new();
    #[cfg(windows)]
    let mut physical_loader = crate::project_fs::loader(path, file, source);
    #[cfg(not(windows))]
    let mut physical_loader = |_: &str| -> io::Result<Vec<u8>> {
        Err(io::Error::other("local module imports require Windows"))
    };
    let before = syle::compile_project(
        root,
        first,
        profile,
        edition,
        &mut Timings::default(),
        |name| {
            if module.as_ref().is_some_and(|(module, _)| name == *module) {
                return Ok(source.to_vec());
            }
            let bytes = physical_loader(name)?;
            snapshots.insert(name.to_owned(), bytes.clone());
            Ok(bytes)
        },
    )
    .map_err(|e| (1, e.render().to_owned()))?;
    let after = syle::compile_project(
        root,
        second,
        profile,
        edition,
        &mut Timings::default(),
        |name| {
            if module.as_ref().is_some_and(|(module, _)| name == *module) {
                return Ok(formatted.to_vec());
            }
            snapshots
                .get(name)
                .cloned()
                .ok_or_else(|| io::Error::other("formatter changed source dependencies"))
        },
    )
    .map_err(|e| (1, format!("formatter validation failed: {}", e.render())))?;
    verify_meaning(&before, &after)
}

// Use a create-only staging directory in the selected file's
// directory, keep a backup on the documented Windows replacement failure
// paths, and preserve the original file ACLs/streams with ReplaceFileW.
#[cfg(windows)]
fn write_source(path: &Path, file: fs::File, before: &[u8], after: &[u8]) -> io::Result<()> {
    use std::{
        os::windows::ffi::OsStrExt,
        time::{SystemTime, UNIX_EPOCH},
    };
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn ReplaceFileW(
            replaced: *const u16,
            replacement: *const u16,
            backup: *const u16,
            flags: u32,
            exclude: *mut std::ffi::c_void,
            reserved: *mut std::ffi::c_void,
        ) -> i32;
    }
    let target = fs::canonicalize(path)?;
    let parent = target
        .parent()
        .ok_or_else(|| io::Error::other("missing source directory"))?;
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(io::Error::other)?
        .as_nanos();
    let stage = parent.join(format!(".syle-fmt-{}-{timestamp}", std::process::id()));
    stage::create(&stage)?;
    let replacement = stage.join("formatted");
    let backup = stage.join("original");
    let result = (|| {
        {
            let mut output = fs::OpenOptions::new()
                .create_new(true)
                .write(true)
                .open(&replacement)?;
            output.write_all(after)?;
            output.sync_all()?;
        }
        crate::project_fs::formatter_unchanged(path, &file, before)?;
        if file.metadata()?.permissions().readonly() {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "read-only source file",
            ));
        }
        drop(file);
        let wide =
            |path: &Path| -> Vec<u16> { path.as_os_str().encode_wide().chain(Some(0)).collect() };
        // SAFETY: each pointer is a live, NUL-terminated UTF-16 path to a
        // file on the same volume. Flags zero require metadata/ACL merging.
        let success = unsafe {
            ReplaceFileW(
                wide(&target).as_ptr(),
                wide(&replacement).as_ptr(),
                wide(&backup).as_ptr(),
                0,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            )
        };
        if success == 0 {
            let error = io::Error::last_os_error();
            if backup.exists() && !target.exists() {
                // A partial ReplaceFileW failure can move the original.
                // Restore it if the original name is still absent.
                if let Err(restore) = fs::rename(&backup, &target) {
                    return Err(io::Error::other(format!(
                        "{error}; original retained at {} ({restore})",
                        backup.display()
                    )));
                }
            }
            if backup.exists() {
                return Err(io::Error::other(format!(
                    "{error}; original retained at {}",
                    backup.display()
                )));
            }
            return Err(error);
        }
        fs::remove_file(&backup).map_err(|error| {
            io::Error::other(format!(
                "source formatted; could not remove the previous bytes at {}: {error}",
                backup.display()
            ))
        })?;
        Ok(())
    })();
    // Only remove this invocation's own staging data. Never discard an original
    // file left by an unsuccessful replacement.
    if !backup.exists() {
        let _ = fs::remove_file(&replacement);
        let _ = fs::remove_dir(&stage);
    }
    result
}
