//! Windows host boundary for explicit offline package compilation.
use std::{
    env,
    ffi::OsString,
    path::{Path, PathBuf},
    time::Instant,
};

use syle::{Timings, adaptive::Session, ir::Profile, package};

const USAGE: &str = "syle package lock <project-directory> [--lock <fresh basename>]
syle package check <project-directory> [--target p32|p64] [--lock <basename>]
syle package build <project-directory> -o <new.exe> [--target p64] [--lock <basename>]";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Action {
    Lock,
    Check,
    Build,
}

pub(super) fn run(args: &[OsString], adaptive: Option<&mut Session>) -> Result<(), (u8, String)> {
    let total = Instant::now();
    let usage = || (2, USAGE.into());
    let action = match args.first().and_then(|arg| arg.to_str()) {
        Some("lock") => Action::Lock,
        Some("check") => Action::Check,
        Some("build") => Action::Build,
        _ => return Err(usage()),
    };
    let root = Path::new(args.get(1).ok_or_else(usage)?);
    let mut profile = None;
    let mut output = None;
    let mut selected_lock = None;
    let mut options = args[2..].iter();
    while let Some(option) = options.next() {
        let value = options.next().ok_or_else(usage)?;
        match option.to_str() {
            Some("--lock") if selected_lock.is_none() => {
                let name = value
                    .to_str()
                    .ok_or_else(|| (2, "K005: expected a portable lock basename".into()))?;
                selected_lock = Some(name);
            }
            Some("--target") if action != Action::Lock && profile.is_none() => {
                profile = Some(match value.to_str() {
                    Some("p32") => Profile::P32,
                    Some("p64") => Profile::P64,
                    _ => return Err(usage()),
                });
            }
            Some("-o") if action == Action::Build && output.is_none() => {
                output = Some(PathBuf::from(value));
            }
            _ => return Err(usage()),
        }
    }
    let profile = profile.unwrap_or(Profile::P64);
    if action == Action::Build && (profile != Profile::P64 || output.is_none()) {
        return Err((2, "package build requires -o and Windows P64".into()));
    }
    let selected_lock = selected_lock.unwrap_or("Syle.lock");
    let mut times = Timings::default();
    if action == Action::Lock {
        return package::write_lock(root, selected_lock).map_err(|error| (1, error.to_string()));
    }
    let in_session = adaptive.is_some();
    let compiled = package::compile_project(root, selected_lock, profile, &mut times, adaptive)
        .map_err(|error| (1, error.to_string()))?;
    if let Some(output) = output {
        compiled
            .executable(&output, &mut times)
            .map_err(|error| (1, error))?;
    }
    // The checked project handles remain held through compilation/publication.
    drop(compiled);
    times.record("total", total);
    if !in_session && env::var_os("SYLE_TIMINGS").is_some() {
        for (stage, ns) in times.0 {
            eprintln!("{stage}_ns={ns}");
        }
    }
    Ok(())
}
