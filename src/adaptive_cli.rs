//! Local request stream for keeping a compiler session alive between edits.
use std::{
    ffi::OsString,
    io::{self, BufRead, Read, Write},
    path::Path,
    time::Instant,
};

use syle::adaptive::{Mode, Session};

const MAX_REQUEST: u64 = 32 * 1024;

pub(super) fn run(args: &[OsString]) -> Result<(), (u8, String)> {
    let usage = || {
        (
            2,
            "syle compile-session full|incremental|cached|parallel".into(),
        )
    };
    let [mode] = args else {
        return Err(usage());
    };
    let mode = match mode.to_str() {
        Some("full") => Mode::Full,
        Some("incremental") => Mode::Incremental,
        Some("cached") => Mode::Cached,
        Some("parallel") => Mode::Parallel,
        _ => return Err(usage()),
    };

    let mut session = Session::new(mode);
    let mut input = io::stdin().lock();
    let mut output = io::stdout().lock();
    let mut line = Vec::new();
    loop {
        line.clear();
        let size = (&mut input)
            .take(MAX_REQUEST + 1)
            .read_until(b'\n', &mut line)
            .map_err(|e| (1, format!("cannot read compiler request: {e}")))?;
        if size == 0 {
            return Ok(());
        }
        if size as u64 > MAX_REQUEST {
            return Err((2, "compiler request exceeds 32 KiB".into()));
        }
        session.reset_stats();
        let started = Instant::now();
        let request = std::str::from_utf8(&line).ok().and_then(request_args);
        let result = request.map(|args| super::run_compilation(args, Some(&mut session)));
        let elapsed = started.elapsed().as_nanos();
        let stats = if result.is_some() {
            session.stats()
        } else {
            Default::default()
        };
        let (status, mut diagnostic) = match result {
            Some(Ok(())) => (0, String::new()),
            Some(Err((status, message))) => (status, message),
            None => (2, "invalid compiler request".into()),
        };
        if status != 0 {
            diagnostic.push('\n');
        }
        let mut escaped = String::new();
        syle::source::quote_json(&mut escaped, &diagnostic);
        writeln!(output,
            "{{\"status\":{status},\"diagnostic\":{escaped},\"parsed\":{},\"reused\":{},\"invalidated\":{},\"rejected\":{},\"workers\":{},\"elapsedNs\":{elapsed}}}",
            stats.parsed, stats.reused, stats.invalidated, stats.rejected, stats.workers,
        ).and_then(|()| output.flush()).map_err(|e| (1, format!("cannot write compiler reply: {e}")))?;
    }
}

fn request_args(line: &str) -> Option<Vec<OsString>> {
    let mut fields = line.trim_end_matches(['\r', '\n']).split('\t');
    let action = fields.next()?;
    let edition = fields.next()?;
    let target = fields.next()?;
    let source = fields.next()?;
    if matches!(action, "package-check" | "package-build") {
        if edition != "evolution" || !matches!(target, "p32" | "p64") || !local_directory(source) {
            return None;
        }
        let subcommand = if action == "package-check" {
            "check"
        } else {
            "build"
        };
        let mut args: Vec<OsString> = ["package", subcommand, source, "--target", target]
            .into_iter()
            .map(Into::into)
            .collect();
        if action == "package-build" {
            let output = fields.next()?;
            if !local_path(output, "exe") || target != "p64" {
                return None;
            }
            args.extend([OsString::from("-o"), OsString::from(output)]);
        }
        return fields.next().is_none().then_some(args);
    }
    if !matches!(edition, "genesis" | "evolution")
        || !matches!(target, "p32" | "p64")
        || !local_path(source, "syl")
    {
        return None;
    }

    let mut args: Vec<OsString> = [action, "--edition", edition, source, "--target", target]
        .into_iter()
        .map(Into::into)
        .collect();
    match action {
        "check" => {}
        "build" => {
            let output = fields.next()?;
            if !local_path(output, "exe") {
                return None;
            }
            args.extend([OsString::from("-o"), OsString::from(output)]);
        }
        _ => return None,
    }
    fields.next().is_none().then_some(args)
}

fn local_path(value: &str, extension: &str) -> bool {
    local_directory(value)
        && Path::new(value)
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case(extension))
}

fn local_directory(value: &str) -> bool {
    use std::path::Component;
    let path = Path::new(value);
    path.is_absolute()
        && !value.chars().any(char::is_control)
        && path.components().all(|part| match part {
            Component::Normal(name) => !name.as_encoded_bytes().contains(&b':'),
            Component::CurDir | Component::ParentDir => false,
            #[cfg(windows)]
            Component::Prefix(prefix) => matches!(prefix.kind(), std::path::Prefix::Disk(_)),
            _ => true,
        })
}
