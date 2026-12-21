//! Private, read-only compiler subprocess contract for the language server.
use std::{
    collections::BTreeMap,
    ffi::OsString,
    io::{self, BufReader, Read, Write},
    path::{Component, Path},
};

use syle::{Edition, editor, ir::Profile, source::MAX_BYTES};

const MAX_SNAPSHOT: usize = 8 * 1024 * 1024;
const MAX_OVERLAYS: usize = 32;

pub(super) fn run(args: &[OsString]) -> Result<(), (u8, String)> {
    let usage = || (2, "invalid Syle editor subprocess request".into());
    let [
        file,
        edition_flag,
        edition,
        target_flag,
        target,
        options @ ..,
    ] = args
    else {
        return Err(usage());
    };
    if edition_flag != "--edition" || target_flag != "--target" {
        return Err(usage());
    }
    let edition = match edition.to_str() {
        Some("genesis") => Edition::Genesis,
        Some("evolution") => Edition::Evolution,
        _ => return Err(usage()),
    };
    let target = match target.to_str() {
        Some("p32") => Profile::P32,
        Some("p64") => Profile::P64,
        _ => return Err(usage()),
    };
    let format = match options {
        [] => false,
        [flag] if flag == "--format" => true,
        _ => return Err(usage()),
    };
    let path = Path::new(file);
    if !local_source_path(path) {
        return Err(usage());
    }

    let mut input = BufReader::new(io::stdin().lock());
    let (source, overlays) = snapshots(&mut input).map_err(|e| (2, e.to_string()))?;

    // A single-file editor buffer can be analyzed without touching its path.
    // Initialize the ordinary read-only, physically checked project loader only
    // when the compiler needs the first import.
    #[cfg(windows)]
    let disk = std::cell::OnceCell::new();
    #[cfg(windows)]
    let mut project = None;
    let load = |relative: &str| {
        #[cfg(windows)]
        {
            if project.is_none() {
                let file = crate::project_fs::formatter_input(path)?;
                let mut bytes = Vec::new();
                (&file).take(MAX_BYTES as u64 + 1).read_to_end(&mut bytes)?;
                disk.set((file, bytes))
                    .map_err(|_| io::Error::other("duplicate project snapshot"))?;
                let (file, bytes) = disk.get().expect("disk snapshot initialized above");
                project = Some(crate::project_fs::loader(path, file, bytes));
            }
            let persisted = project.as_mut().expect("loader initialized above")(relative)?;
            Ok(overlays.get(relative).cloned().unwrap_or(persisted))
        }
        #[cfg(not(windows))]
        {
            let _ = (relative, &overlays);
            Err(io::Error::other(
                "the native project loader is available on Windows",
            ))
        }
    };
    let reply = editor::inspect(path, &source, target, edition, format, load)
        .map_err(|e| (1, e.to_string()))?;
    writeln!(io::stdout().lock(), "{reply}").map_err(|e| (1, e.to_string()))
}

fn local_source_path(path: &Path) -> bool {
    let invalid_component = |part| match part {
        Component::Normal(word) => word.as_encoded_bytes().contains(&b':'),
        Component::CurDir | Component::ParentDir => true,
        #[cfg(windows)]
        Component::Prefix(prefix) => !matches!(prefix.kind(), std::path::Prefix::Disk(_)),
        _ => false,
    };
    path.is_absolute()
        && path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("syl"))
        && !path.components().any(invalid_component)
}

fn number(input: &mut impl Read) -> io::Result<usize> {
    let mut word = [0; 4];
    input.read_exact(&mut word)?;
    Ok(u32::from_le_bytes(word) as usize)
}

fn frame(input: &mut impl Read, max: usize) -> io::Result<Vec<u8>> {
    let size = number(input)?;
    if size > max {
        return Err(io::Error::other(
            "Syle editor snapshot exceeds its input limit",
        ));
    }
    let mut bytes = vec![0; size];
    input.read_exact(&mut bytes)?;
    Ok(bytes)
}

fn snapshots(input: &mut impl Read) -> io::Result<(String, BTreeMap<String, Vec<u8>>)> {
    let source = String::from_utf8(frame(input, MAX_BYTES)?)
        .map_err(|_| io::Error::other("Syle editor snapshots must be UTF-8"))?;
    let count = number(input)?;
    if count > MAX_OVERLAYS {
        return Err(io::Error::other(
            "Syle editor permits at most 32 dependency overlays",
        ));
    }

    let mut overlays = BTreeMap::new();
    let mut budget = MAX_SNAPSHOT - source.len();
    for _ in 0..count {
        let name = String::from_utf8(frame(input, 1024)?)
            .map_err(|_| io::Error::other("invalid Syle editor overlay path"))?;
        if !editor::portable_overlay_path(&name) || overlays.contains_key(&name) {
            return Err(io::Error::other(
                "invalid or duplicate Syle editor overlay path",
            ));
        }
        let value = frame(input, MAX_BYTES.min(budget))?;
        if std::str::from_utf8(&value).is_err() {
            return Err(io::Error::other("Syle editor snapshots must be UTF-8"));
        }
        budget -= value.len();
        overlays.insert(name, value);
    }
    if input.read(&mut [0; 1])? != 0 {
        return Err(io::Error::other("unexpected Syle editor snapshot data"));
    }
    Ok((source, overlays))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn malformed_snapshot_is_refused_before_analysis() {
        assert!(snapshots(&mut [0; 7].as_slice()).is_err());
        assert!(snapshots(&mut [0; 9].as_slice()).is_err());
        assert!(snapshots(&mut [0xff; 4].as_slice()).is_err());
        let mut invalid = [0u8; 8].to_vec();
        invalid[4] = 1;
        invalid.extend((9u32).to_le_bytes());
        invalid.extend(b"../x.syl\n");
        invalid.extend(0u32.to_le_bytes());
        assert!(snapshots(&mut invalid.as_slice()).is_err());
    }
}
