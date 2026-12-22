//! Native admission binds the logical package plan to one checked project root.
use std::{io, path::Path, time::Instant};

use syle_windows_host::{PackageProject, sha256};

use super::{Error, MAX_METADATA_BYTES, Plan, resolve};
use crate::{
    Timings,
    adaptive::Session,
    ir::{Profile, Program},
    source::MAX_BYTES,
};

/// A typed program and the checked physical snapshots held until publication.
pub struct CompiledProject {
    program: Program,
    _host: PackageProject,
}

impl CompiledProject {
    pub fn program(&self) -> &Program {
        &self.program
    }

    /// Emit a fresh Windows P64 executable from the checked package program.
    pub fn executable(&self, output: &Path, times: &mut Timings) -> Result<(), String> {
        let object = crate::backend::object(&self.program, times)
            .map_err(|error| format!("backend: {error}"))?;
        let start = Instant::now();
        crate::link::package_executable(&object, output, times)
            .map_err(|error| format!("{}: {error}", output.display()))?;
        times.record("stage_link_publish", start);
        Ok(())
    }
}

fn portable_lock_name(name: &str) -> bool {
    let stem = name
        .split('.')
        .next()
        .unwrap_or_default()
        .to_ascii_uppercase();
    !name.is_empty()
        && name.len() <= 255
        && !name.starts_with('.')
        && !name.ends_with('.')
        && name
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'_' | b'-'))
        && !matches!(stem.as_bytes(), b"CON" | b"PRN" | b"AUX" | b"NUL")
        && !matches!(
            stem.as_bytes(),
            [b'C', b'O', b'M', digit] | [b'L', b'P', b'T', digit] if digit.is_ascii_digit()
        )
}

fn physical_error(code: &'static str, path: impl std::fmt::Display, error: io::Error) -> Error {
    let code = if error.kind() == io::ErrorKind::FileTooLarge {
        "K008"
    } else {
        code
    };
    Error::new(code, format!("{path}: {error}"))
}

fn resolve_project(root: &Path, lock_name: &str) -> Result<(PackageProject, Plan), Error> {
    if !portable_lock_name(lock_name) {
        return Err(Error::new("K005", "expected a portable lock basename"));
    }
    let mut host = PackageProject::open(root)
        .map_err(|error| physical_error("K002", root.display(), error))?;
    let plan = resolve(|path, limit| host.read(path, limit), sha256)?;
    Ok((host, plan))
}

/// Publish the verified canonical lock to a fresh, explicit project basename.
pub fn write_lock(root: &Path, lock_name: &str) -> Result<(), Error> {
    let (mut host, plan) = resolve_project(root, lock_name)?;
    host.read(plan.entry(), MAX_BYTES)
        .map_err(|error| physical_error("K002", plan.entry(), error))?;
    host.publish_lock(lock_name, plan.lock())
        .map_err(|error| physical_error("K005", lock_name, error))
}

/// Verify physical metadata and the stored lock before compiling via the
/// production Evolution frontend. A session can reuse only identical parses.
pub fn compile_project(
    root: &Path,
    lock_name: &str,
    profile: Profile,
    times: &mut Timings,
    mut adaptive: Option<&mut Session>,
) -> Result<CompiledProject, Box<dyn std::error::Error>> {
    if let Some(session) = adaptive.as_deref_mut() {
        session.reset_stats();
    }
    let start = Instant::now();
    let (mut host, plan) = resolve_project(root, lock_name)?;
    let lock = host
        .read(lock_name, MAX_METADATA_BYTES - plan.metadata_bytes)
        .map_err(|error| physical_error("K005", lock_name, error))?;
    let locked = plan.verify_lock(&lock)?;
    let entry = host
        .read(plan.entry(), MAX_BYTES)
        .map_err(|error| physical_error("K002", plan.entry(), error))?;
    let root = host.root().to_owned();
    times.record("package_read_verify", start);
    let load = |relative: &str| host.read(relative, MAX_BYTES);
    let program = match adaptive {
        Some(session) => {
            session.compile_locked_package(&root, &locked, &entry, profile, times, load)
        }
        None => crate::compile_locked_package(&root, &locked, &entry, profile, times, load),
    }?;
    Ok(CompiledProject {
        program,
        _host: host,
    })
}
