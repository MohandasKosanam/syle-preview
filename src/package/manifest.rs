//! Strict ASCII record decoding for SYL-STD-003 and SYL-SEC-001.
use super::{Error, MAX_MEMBERS, MAX_PACKAGES, reserved_namespace};
use crate::modules::portable_path;
use std::collections::BTreeMap;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct Pin {
    pub version: String,
    pub digest: String,
}

#[derive(Clone, Debug)]
pub(super) struct Grant {
    pub pin: Pin,
    pub channels: u8,
}

#[derive(Clone, Debug)]
pub(super) struct Manifest {
    pub name: String,
    pub pin: Pin,
    pub entry: String,
    pub ceiling: u8,
    pub requires: BTreeMap<String, Pin>,
    pub grants: BTreeMap<String, Grant>,
    pub sources: BTreeMap<String, String>,
}

pub(super) fn valid_digest(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn valid_name(name: &str) -> bool {
    name.as_bytes().first().is_some_and(u8::is_ascii_lowercase)
        && name.len() <= 255
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'-' | b'_'))
        && portable_path(&format!("{name}/member.syl"))
}

fn valid_version(version: &str) -> bool {
    if version.len() > 255 {
        return false;
    }
    let (core, suffix) = match version.split_once('-') {
        Some((core, suffix)) => (core, Some(suffix)),
        None => (version, None),
    };
    let mut parts = core.split('.');
    (0..3).all(|_| {
        parts.next().is_some_and(|part| {
            !part.is_empty()
                && (part == "0" || !part.starts_with('0'))
                && part.bytes().all(|b| b.is_ascii_digit())
                && part.parse::<u32>().is_ok()
        })
    }) && parts.next().is_none()
        && suffix.is_none_or(|suffix| {
            suffix.split(['.', '-']).all(|part| {
                !part.is_empty()
                    && part
                        .bytes()
                        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
            })
        })
}

pub(super) fn channels_name(channels: u8) -> &'static str {
    match channels {
        0 => "none",
        1 => "stdin",
        2 => "stdout",
        3 => "stdin+stdout",
        _ => unreachable!("validated channel mask"),
    }
}

fn parse_channels(name: &str) -> Option<u8> {
    match name {
        "none" => Some(0),
        "stdin" => Some(1),
        "stdout" => Some(2),
        "stdin+stdout" => Some(3),
        _ => None,
    }
}

struct Records<'a> {
    path: &'a str,
    lines: std::str::SplitTerminator<'a, char>,
    number: usize,
}

impl<'a> Records<'a> {
    fn new(path: &'a str, bytes: &'a [u8]) -> Result<Self, Error> {
        let text = std::str::from_utf8(bytes)
            .map_err(|_| Error::new("K001", format!("{path}: expected ASCII line records")))?;
        if !text.ends_with('\n') {
            return Err(Error::new("K001", format!("{path}: missing final LF")));
        }
        Ok(Self {
            path,
            lines: text.split_terminator('\n'),
            number: 0,
        })
    }

    fn error(&self, code: &'static str, message: &str) -> Error {
        Error::new(code, format!("{}:{}: {message}", self.path, self.number))
    }

    fn next(&mut self) -> Result<Option<Vec<&'a str>>, Error> {
        self.number += 1;
        let Some(line) = self.lines.next() else {
            return Ok(None);
        };
        let fields: Vec<_> = line.splitn(6, ' ').collect();
        if fields
            .iter()
            .any(|s| s.is_empty() || !s.bytes().all(|b| (b'!'..=b'~').contains(&b)))
        {
            return Err(self.error("K001", "expected canonical ASCII fields with one space"));
        }
        Ok(Some(fields))
    }

    fn field(&mut self, key: &str) -> Result<&'a str, Error> {
        let record = self.next()?;
        if let Some([actual, value]) = record.as_deref()
            && *actual == key
        {
            return Ok(value);
        }
        Err(self.error("K001", &format!("expected {key} record")))
    }

    fn expect(&mut self, key: &str, expected: &str) -> Result<(), Error> {
        if self.field(key)? != expected {
            return Err(self.error("K001", &format!("expected {key} {expected}")));
        }
        Ok(())
    }

    fn insert<T>(
        &self,
        group: &mut BTreeMap<String, T>,
        key: &str,
        value: T,
        limit: usize,
    ) -> Result<(), Error> {
        if group
            .last_key_value()
            .is_some_and(|(last, _)| last.as_str() >= key)
        {
            return Err(self.error("K001", "duplicate or unordered record key"));
        }
        if group.len() == limit {
            return Err(self.error("K008", "too many records in group"));
        }
        group.insert(key.to_owned(), value);
        Ok(())
    }

    fn pin(&self, name: &str, version: &str, digest: &str) -> Result<Pin, Error> {
        if !valid_name(name)
            || name == "project"
            || !valid_version(version)
            || !valid_digest(digest)
        {
            return Err(self.error("K001", "invalid dependency pin"));
        }
        Ok(Pin {
            version: version.to_owned(),
            digest: digest.to_owned(),
        })
    }
}

pub(super) fn parse(
    path: &str,
    bytes: &[u8],
    digest: String,
    library: bool,
) -> Result<Manifest, Error> {
    let mut records = Records::new(path, bytes)?;
    records.expect("syle-package", "1")?;
    records.expect("kind", if library { "library" } else { "project" })?;
    let name = records.field("name")?;
    if !valid_name(name) || (library && name == "project") {
        return Err(records.error("K001", "invalid package name"));
    }
    let version = records.field("version")?;
    if !valid_version(version) {
        return Err(records.error("K001", "invalid exact version"));
    }
    records.expect("edition", "evolution")?;
    let entry = records.field("entry")?;
    if !portable_path(entry) || (!library && reserved_namespace(entry)) {
        return Err(records.error("K001", "invalid entry path"));
    }
    let ceiling = if library {
        parse_channels(records.field("authority")?)
            .ok_or_else(|| records.error("K001", "invalid authority ceiling"))?
    } else {
        3
    };
    let mut manifest = Manifest {
        name: name.to_owned(),
        pin: Pin {
            version: version.to_owned(),
            digest,
        },
        entry: entry.to_owned(),
        ceiling,
        requires: BTreeMap::new(),
        grants: BTreeMap::new(),
        sources: BTreeMap::new(),
    };
    let mut requires_group = true;
    while let Some(record) = records.next()? {
        match record.as_slice() {
            ["requires", name, version, digest] if requires_group => {
                let pin = records.pin(name, version, digest)?;
                records.insert(&mut manifest.requires, name, pin, MAX_PACKAGES)?;
            }
            ["grant", name, version, digest, channels] if !library => {
                requires_group = false;
                let pin = records.pin(name, version, digest)?;
                let channels = parse_channels(channels)
                    .filter(|&channels| channels != 0)
                    .ok_or_else(|| records.error("K001", "invalid grant channels"))?;
                records.insert(
                    &mut manifest.grants,
                    name,
                    Grant { pin, channels },
                    MAX_PACKAGES,
                )?;
            }
            ["source", source, digest] if library => {
                requires_group = false;
                if !portable_path(source)
                    || !portable_path(&format!("packages/{name}/{source}"))
                    || !valid_digest(digest)
                {
                    return Err(records.error("K001", "invalid source path or digest"));
                }
                records.insert(
                    &mut manifest.sources,
                    source,
                    (*digest).to_owned(),
                    MAX_MEMBERS,
                )?;
            }
            _ => return Err(records.error("K001", "unknown or misplaced record")),
        }
    }
    if library && !manifest.sources.contains_key(entry) {
        return Err(records.error("K001", "source inventory must include the exported entry"));
    }
    Ok(manifest)
}
