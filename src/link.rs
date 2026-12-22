pub use crate::adapter_object::{MAX_ADAPTER_BYTES, VerifiedAdapterObject};
use crate::{Timings, toolchain};
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    process::Command,
    sync::atomic::{AtomicU64, Ordering},
    time::Instant,
};
static NEXT: AtomicU64 = AtomicU64::new(0);
const RUNTIME: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/runtime.obj"));

struct Stage(PathBuf);
impl Stage {
    fn create(parent: &Path) -> io::Result<Self> {
        for _ in 0..128 {
            let p = parent.join(format!(
                ".syle-build-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            match fs::create_dir(&p) {
                Ok(()) => return Ok(Self(p)),
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e),
            }
        }
        Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "no free staging directory",
        ))
    }
}
impl Drop for Stage {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
pub fn executable(bytes: &[u8], output: &Path) -> io::Result<()> {
    executable_timed(bytes, output, &mut Timings::default())
}

pub fn executable_timed(bytes: &[u8], output: &Path, times: &mut Timings) -> io::Result<()> {
    executable_for_edition(bytes, output, times, crate::Edition::Genesis)
}

pub fn executable_for_edition(
    bytes: &[u8],
    output: &Path,
    times: &mut Timings,
    edition: crate::Edition,
) -> io::Result<()> {
    executable_with_adapters(bytes, output, times, edition, &[])
}

/// Link an offline package build with deterministic MSVC image metadata.
#[cfg(windows)]
pub(crate) fn package_executable(
    bytes: &[u8],
    output: &Path,
    times: &mut Timings,
) -> io::Result<()> {
    link_with_inputs(
        bytes,
        output,
        times,
        crate::Edition::Evolution,
        RUNTIME,
        &[],
        true,
    )
}

/// Link structurally verified snapshots in the caller's adapter-ID order.
/// The caller grants native execution authority to each supplied adapter.
pub fn executable_with_adapters(
    bytes: &[u8],
    output: &Path,
    times: &mut Timings,
    edition: crate::Edition,
    adapters: &[VerifiedAdapterObject],
) -> io::Result<()> {
    if !adapters.is_empty() && edition != crate::Edition::Evolution {
        return Err(io::Error::other(
            "F005: adapters require the Evolution edition",
        ));
    }
    link_with_inputs(bytes, output, times, edition, RUNTIME, adapters, false)
}

/// Link a bootstrap object against the fixed runtime in physical scratch.
/// Return the exact object, runtime, linker, SDK library and executable digests.
#[cfg(windows)]
pub fn bootstrap_executable(
    bytes: &[u8],
    scratch: &Path,
    edition: crate::Edition,
    digest: fn(&[u8]) -> io::Result<String>,
) -> io::Result<[String; 5]> {
    bootstrap_link(bytes, scratch, edition, digest, false)
}

/// A stricter form of bootstrap_executable for the ADR-0038 acceptance driver.
/// This checks the native inputs. The caller must authorize the IR and its producer.
#[cfg(windows)]
pub fn bootstrap_successor_executable(
    bytes: &[u8],
    scratch: &Path,
    digest: fn(&[u8]) -> io::Result<String>,
) -> io::Result<[String; 5]> {
    bootstrap_link(bytes, scratch, crate::Edition::Evolution, digest, true)
}

#[cfg(windows)]
const SUCCESSOR_INPUTS: [&str; 3] = [
    "5f0c718df45a3185cf3e645ee6c1eb47a611d9e493c69d5e8106d03f874c2093",
    "49a5df25c3182a22684375b1d62a025016deffccea247894fe5ca2c85610c6a6",
    "842f5ce7ad8cf5aab7491b791e7968d2be510ae93f4019d3311797289399d221",
];

#[cfg(windows)]
fn require_successor_inputs(hashes: [&str; 3]) -> io::Result<()> {
    for ((name, observed), approved) in ["runtime.obj", "link.exe", "kernel32.lib"]
        .into_iter()
        .zip(hashes)
        .zip(SUCCESSOR_INPUTS)
    {
        if observed != approved {
            return Err(io::Error::other(format!(
                "ADR-0038: unapproved {name} SHA-256"
            )));
        }
    }
    Ok(())
}

#[cfg(all(test, windows))]
#[test]
fn successor_rejects_each_substituted_native_input() {
    require_successor_inputs(SUCCESSOR_INPUTS).unwrap();
    for index in 0..3 {
        let mut substituted = SUCCESSOR_INPUTS;
        substituted[index] = SUCCESSOR_INPUTS[(index + 1) % 3];
        assert!(require_successor_inputs(substituted).is_err());
    }
}

#[cfg(windows)]
fn bootstrap_link(
    bytes: &[u8],
    scratch: &Path,
    edition: crate::Edition,
    digest: fn(&[u8]) -> io::Result<String>,
    successor: bool,
) -> io::Result<[String; 5]> {
    use std::io::Read;

    let output = scratch.join("program.exe");
    let parent = check_destination(&output)?;
    let (tools, [mut linker, mut kernel32]) = toolchain::discover_bootstrap()?;
    let hash_file = |file: &mut fs::File| {
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes)?;
        digest(&bytes)
    };
    let object_hash = digest(bytes)?;
    let runtime_hash = digest(RUNTIME)?;
    let linker_hash = hash_file(&mut linker)?;
    let kernel_hash = hash_file(&mut kernel32)?;
    if successor {
        require_successor_inputs([&runtime_hash, &linker_hash, &kernel_hash])?;
    }
    let executable_hash = link_using(
        &output,
        parent,
        &mut Timings::default(),
        Inputs {
            program: bytes,
            runtime: RUNTIME,
            edition,
            adapters: &[],
            successor,
            reproducible: false,
        },
        tools,
        |image| hash_file(&mut fs::File::open(image)?),
    )?;
    // The exact tool files remain pinned through execution and publication.
    drop((linker, kernel32));
    Ok([
        object_hash,
        runtime_hash,
        linker_hash,
        kernel_hash,
        executable_hash,
    ])
}

#[cfg(test)]
fn link_with_runtime(
    bytes: &[u8],
    output: &Path,
    times: &mut Timings,
    edition: crate::Edition,
    runtime: &[u8],
) -> io::Result<()> {
    link_with_inputs(bytes, output, times, edition, runtime, &[], false)
}

fn link_with_inputs(
    bytes: &[u8],
    output: &Path,
    times: &mut Timings,
    edition: crate::Edition,
    runtime: &[u8],
    adapters: &[VerifiedAdapterObject],
    reproducible: bool,
) -> io::Result<()> {
    let parent = check_destination(output)?;
    let start = Instant::now();
    let tools = toolchain::discover()?;
    times.record("discovery", start);
    link_using(
        output,
        parent,
        times,
        Inputs {
            program: bytes,
            runtime,
            edition,
            adapters,
            successor: false,
            reproducible,
        },
        tools,
        |_| Ok(()),
    )
}

fn check_destination(output: &Path) -> io::Result<&Path> {
    if output
        .extension()
        .is_none_or(|e| !e.eq_ignore_ascii_case("exe"))
    {
        return Err(io::Error::other("output must have the .exe extension"));
    }
    if output.try_exists()? {
        return Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "output already exists",
        ));
    }
    Ok(output
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new(".")))
}

struct Inputs<'a> {
    program: &'a [u8],
    runtime: &'a [u8],
    edition: crate::Edition,
    adapters: &'a [VerifiedAdapterObject],
    successor: bool,
    reproducible: bool,
}

// Stage an exact snapshot under the protected scratch root, then deny writes
// and deletion while MSVC consumes it. Recheck after acquiring the read pin.
#[cfg(windows)]
fn pin_staged_input(path: &Path, bytes: &[u8]) -> io::Result<fs::File> {
    use std::{io::Read, os::windows::fs::OpenOptionsExt};
    fs::File::create_new(path)?.write_all(bytes)?;
    let mut file = fs::OpenOptions::new().read(true).share_mode(1).open(path)?;
    let mut observed = Vec::with_capacity(bytes.len());
    (&mut file)
        .take(bytes.len() as u64 + 1)
        .read_to_end(&mut observed)?;
    if observed != bytes {
        return Err(io::Error::other("ADR-0038: staged object changed"));
    }
    Ok(file)
}

fn link_using<T>(
    output: &Path,
    parent: &Path,
    times: &mut Timings,
    inputs: Inputs<'_>,
    tools: toolchain::Toolchain,
    inspect_image: impl FnOnce(&Path) -> io::Result<T>,
) -> io::Result<T> {
    let start = Instant::now();
    let stage = Stage::create(parent)?;
    #[cfg(windows)]
    let _pins = if inputs.successor {
        Some([
            pin_staged_input(&stage.0.join("program.obj"), inputs.program)?,
            pin_staged_input(&stage.0.join("runtime.obj"), inputs.runtime)?,
        ])
    } else {
        None
    };
    if !inputs.successor {
        fs::write(stage.0.join("program.obj"), inputs.program)?;
        fs::write(stage.0.join("runtime.obj"), inputs.runtime)?;
    }
    let mut adapter_names = Vec::with_capacity(inputs.adapters.len());
    for (ordinal, object) in inputs.adapters.iter().enumerate() {
        let name = format!("adapter-{ordinal:02}.obj");
        fs::File::create_new(stage.0.join(&name))?.write_all(object.as_bytes())?;
        adapter_names.push(name);
    }
    times.record("staging", start);
    let start = Instant::now();
    let mut command = Command::new(tools.linker);
    command
        .current_dir(&stage.0)
        .args([
            "/nologo",
            "/nodefaultlib",
            "/incremental:no",
            "/subsystem:console",
            "/machine:x64",
            "/stack:1048576",
            match inputs.edition {
                crate::Edition::Genesis => "/entry:syle_start",
                crate::Edition::Evolution => "/entry:syle_start_evolution",
            },
            "/out:program.exe",
            "program.obj",
            "runtime.obj",
        ])
        .args(adapter_names)
        .arg(tools.kernel32)
        .env_remove("LINK")
        .env_remove("_LINK_")
        .env_remove("LIB")
        .env_remove("LIBPATH");
    if inputs.reproducible {
        command.arg("/Brepro");
    }
    if inputs.successor {
        eprintln!("ADR-0038 linker in {:?}: {command:?}", stage.0);
    }
    let linked = command.output().map_err(|e|io::Error::new(e.kind(),format!("TC007: cannot start the selected MSVC linker ({}); check installation and permissions",e.kind())))?;
    if inputs.successor {
        eprintln!(
            "ADR-0038 linker status {} stdout {:?} stderr {:?}",
            linked.status, linked.stdout, linked.stderr
        );
    }
    if !linked.status.success() {
        let message = String::from_utf8_lossy(&linked.stdout);
        let errors = String::from_utf8_lossy(&linked.stderr);
        let reason = message
            .split(|c: char| !c.is_ascii_alphanumeric())
            .chain(errors.split(|c: char| !c.is_ascii_alphanumeric()))
            .find(|s| {
                s.len() == 7 && s.starts_with("LNK") && s[3..].bytes().all(|c| c.is_ascii_digit())
            })
            .unwrap_or("no LNK code");
        return Err(io::Error::other(format!(
            "TC007: MSVC linker {} ({reason}); verify x64 tools and the SDK import library",
            linked.status
        )));
    }
    // A same-volume hard link publishes only the completed file and fails if a competing writer won.
    let image = stage.0.join("program.exe");
    toolchain::check_output(&image)?;
    let observed = inspect_image(&image)?;
    times.record("link", start);
    let start = Instant::now();
    fs::hard_link(image, output).map_err(|e| {
        io::Error::new(
            e.kind(),
            format!("publication requires a new destination on a hard-link-capable volume: {e}"),
        )
    })?;
    times.record("publish", start);
    Ok(observed)
}

#[cfg(test)]
#[path = "../tests/support/accounting.rs"]
mod accounting;
