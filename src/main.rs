mod adaptive_cli;
mod editor_cli;
#[cfg(windows)]
mod file_launcher;
mod formatter_cli;
mod native_adapter;
#[cfg(windows)]
mod package_cli;
#[cfg(windows)]
mod project_fs;

use std::{
    env,
    ffi::OsString,
    fs::File,
    io::Read,
    path::{Path, PathBuf},
    process::ExitCode,
    time::Instant,
};
use syle::{Edition, Timings, backend, compile_edition, ir::Profile, link, source::MAX_BYTES};

const HELP: &str = "syle 0.0.1\nsyle fmt [--check] [--edition genesis|evolution] [--target p32|p64] <source.syl>\nsyle check [--edition genesis|evolution] <source.syl> [--target p32|p64]\nsyle build [--edition genesis|evolution] <source.syl> -o <output.exe> [--target p64] [--adapter name=relative/path.obj]...\nsyle run <trusted.exe> [--input key=relative/path]... [--output key=relative/path]...\nsyle compile-session full|incremental|cached|parallel\nsyle package lock <project-directory> [--lock <fresh basename>]\nsyle package check <project-directory> [--target p32|p64] [--lock <basename>]\nsyle package build <project-directory> -o <new.exe> [--target p64] [--lock <basename>]\nDefault target: Windows x86-64 P64. Build requires a new output path.";
fn run(args: Vec<OsString>) -> Result<(), (u8, String)> {
    if args.first().is_some_and(|arg| arg == "fmt") {
        return formatter_cli::run(&args[1..]);
    }
    if args.first().is_some_and(|arg| arg == "editor") {
        return editor_cli::run(&args[1..]);
    }
    if args.first().is_some_and(|arg| arg == "compile-session") {
        return adaptive_cli::run(&args[1..]);
    }
    run_compilation(args, None)
}

fn run_compilation(
    args: Vec<OsString>,
    adaptive: Option<&mut syle::adaptive::Session>,
) -> Result<(), (u8, String)> {
    if args.first().is_some_and(|arg| arg == "package") {
        #[cfg(windows)]
        return package_cli::run(&args[1..], adaptive);
        #[cfg(not(windows))]
        return Err((2, "K002: package mode requires Windows".into()));
    }
    let total = Instant::now();
    if args.as_slice() == ["--help"] {
        println!("{HELP}");
        return Ok(());
    }
    if args.as_slice() == ["--version"] {
        println!("syle {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    if matches!(
        args.first().and_then(|arg| arg.to_str()),
        Some(
            "emit-bootstrap"
                | "emit-bootstrap-evolution"
                | "emit-bootstrap-scanner"
                | "emit-bootstrap-component"
        )
    ) {
        return Err((
            2,
            "B107: bootstrap publication is unavailable in this Development Preview".into(),
        ));
    }
    let usage = || (2, HELP.to_owned());
    let build = match args.first().and_then(|v| v.to_str()) {
        Some("check") => false,
        Some("build") => true,
        _ => return Err(usage()),
    };
    let (edition, source_index) = if args.get(1).is_some_and(|s| s == "--edition") {
        let edition = match args.get(2).and_then(|s| s.to_str()) {
            Some("genesis") => Edition::Genesis,
            Some("evolution") => Edition::Evolution,
            _ => return Err((2, "expected --edition genesis or evolution".into())),
        };
        (edition, 3)
    } else {
        (Edition::Genesis, 1)
    };
    let src = Path::new(args.get(source_index).ok_or_else(usage)?);
    if src
        .extension()
        .is_none_or(|e| !e.eq_ignore_ascii_case("syl"))
    {
        return Err((2, "expected a .syl source path".into()));
    }
    let mut target = None;
    let mut output = None;
    let mut grants = native_adapter::Grants::default();
    let mut options = args[source_index + 1..].iter();
    while let Some(opt) = options.next() {
        let value = options.next().ok_or_else(usage)?;
        match opt.to_str() {
            Some("-o") if build && output.is_none() => output = Some(PathBuf::from(value)),
            Some("--target") if target.is_none() => {
                target = Some(match value.to_str() {
                    Some("p32") => Profile::P32,
                    Some("p64") => Profile::P64,
                    _ => return Err((2, "unsupported target profile".into())),
                })
            }
            Some("--adapter") => {
                if !build || edition != Edition::Evolution || !cfg!(windows) {
                    return Err((
                        2,
                        "F005: adapter grants require an Evolution Windows P64 build".into(),
                    ));
                }
                let value = value
                    .to_str()
                    .ok_or((2, "F005: adapter grant requires ASCII ID and path".into()))?;
                grants.insert(value).map_err(|e| (2, e))?;
            }
            _ => return Err(usage()),
        }
    }
    let profile = target.unwrap_or(Profile::P64);
    if build && (output.is_none() || profile != Profile::P64) {
        return Err((
            2,
            "build requires -o and supports only Windows x86-64 P64".into(),
        ));
    }
    let mut times = Timings::default();
    let start = Instant::now();
    let mut bytes = Vec::new();
    let entry = File::open(src).map_err(|e| (1, format!("{}: {e}", src.display())))?;
    (&entry)
        .take(MAX_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| (1, format!("{}: {e}", src.display())))?;
    times.record("read", start);
    let in_session = adaptive.is_some();
    let program = if in_session || edition != Edition::Genesis {
        #[cfg(windows)]
        let load = project_fs::loader(src, &entry, &bytes);
        #[cfg(not(windows))]
        let load = |_: &str| Err(std::io::Error::other("local imports require Windows"));
        let result = match adaptive {
            Some(session) => {
                session.compile_project(src, &bytes, profile, edition, &mut times, load)
            }
            None => syle::compile_project(src, &bytes, profile, edition, &mut times, load),
        };
        result.map_err(|e| (1, e.render().to_owned()))?
    } else {
        compile_edition(&bytes, profile, edition, &mut times)
            .map_err(|e| (1, e.render(src, &bytes)))?
    };
    if let Some(out) = output {
        #[cfg(windows)]
        let read_adapter = project_fs::adapter_loader(src, &entry, &bytes);
        #[cfg(not(windows))]
        let read_adapter = |_: &str| Err(std::io::Error::other("native adapters require Windows"));
        let (objects, receipts) = grants
            .snapshots(&program, read_adapter)
            .map_err(|e| (1, e))?;
        drop(entry);
        let obj =
            backend::object(&program, &mut times).map_err(|e| (1, format!("backend: {e}")))?;
        let start = Instant::now();
        link::executable_with_adapters(&obj, &out, &mut times, edition, &objects)
            .map_err(|e| (1, format!("{}: {e}", out.display())))?;
        times.record("stage_link_publish", start);
        for receipt in receipts {
            eprintln!("{receipt}");
        }
    }
    times.record("total", total);
    if !in_session && env::var_os("SYLE_TIMINGS").is_some() {
        for (stage, ns) in times.0 {
            eprintln!("{stage}_ns={ns}");
        }
    }
    Ok(())
}
fn main() -> ExitCode {
    let args: Vec<_> = env::args_os().skip(1).collect();
    if args.first().is_some_and(|arg| arg == "run") {
        #[cfg(windows)]
        match file_launcher::run(&args[1..]) {
            Ok(code) => std::process::exit(i32::from_ne_bytes(code.to_ne_bytes())),
            Err((code, message)) => {
                eprintln!("{message}");
                return ExitCode::from(code);
            }
        }
        #[cfg(not(windows))]
        {
            eprintln!("H003: the capability launcher requires Windows");
            return ExitCode::from(2);
        }
    }
    match run(args) {
        Ok(()) => ExitCode::SUCCESS,
        Err((code, msg)) => {
            eprintln!("{msg}");
            ExitCode::from(code)
        }
    }
}
