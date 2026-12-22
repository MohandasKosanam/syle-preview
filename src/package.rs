//! Offline package selection and compiler-owned import policy (ADR-0051).
//!
//! The host supplies checked local reads and its installed SHA-256 provider.
//! No package registry, network operation or platform filesystem access occurs
//! in the resolver. Only its fully verified, locked selection can establish
//! the compiler's package policy.
mod manifest;
#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::{CompiledProject, compile_project, write_lock};

use crate::modules::portable_path;
use manifest::{Manifest, Pin, channels_name, valid_digest};
use std::{
    collections::BTreeMap,
    fmt::{self, Write},
    io,
};

const MAX_PACKAGES: usize = 32;
const MAX_DEPTH: usize = 16;
const MAX_MEMBERS: usize = 128;
const MAX_SOURCE_BYTES: usize = 2 * 1024 * 1024;
const MAX_VENDOR_BYTES: usize = 8 * 1024 * 1024;
const MAX_METADATA_BYTES: usize = 1024 * 1024;
const ROOT_MANIFEST: &str = "Syle.package";

#[derive(Debug)]
pub struct Error {
    pub code: &'static str,
    pub message: String,
}

impl Error {
    fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for Error {}

/// A verified declaration closure, its exact vendored snapshots and lock.
/// A successful comparison with the selected lock yields a compiler input.
#[derive(Debug)]
pub(crate) struct Plan {
    policy: Policy,
    members: BTreeMap<String, Vec<u8>>,
    lock: Vec<u8>,
    metadata_bytes: usize,
}

#[derive(Debug)]
pub(crate) struct Locked<'a> {
    plan: &'a Plan,
}

impl Locked<'_> {
    pub(crate) fn plan(&self) -> &Plan {
        self.plan
    }
}

impl Plan {
    pub fn entry(&self) -> &str {
        self.policy.entry()
    }

    pub fn lock(&self) -> &[u8] {
        &self.lock
    }

    pub fn verify_lock(&self, bytes: &[u8]) -> Result<Locked<'_>, Error> {
        if bytes.len() > MAX_METADATA_BYTES - self.metadata_bytes {
            return Err(Error::new(
                "K008",
                "aggregate package metadata exceeds 1 MiB",
            ));
        }
        if bytes != self.lock {
            return Err(Error::new(
                "K005",
                "selected lock differs from canonical package resolution",
            ));
        }
        Ok(Locked { plan: self })
    }

    pub(crate) fn policy(&self) -> &Policy {
        &self.policy
    }

    pub(crate) fn member(&self, logical: &str) -> Option<&[u8]> {
        self.members.get(logical).map(Vec::as_slice)
    }

    pub(crate) fn physical(&self, logical: &str) -> String {
        match package_path(logical) {
            Some((owner, path)) => format!("packages/{owner}/src/{path}"),
            None => logical.to_owned(),
        }
    }
}

// These fields remain private to the resolver. The common IR's package-aware
// validation consumes a clone of this exact selection.
#[derive(Clone, Debug)]
pub(crate) struct Policy {
    root: Manifest,
    packages: BTreeMap<String, Manifest>,
}

fn reserved_namespace(path: &str) -> bool {
    path.split_once('/')
        .is_some_and(|(first, _)| first.eq_ignore_ascii_case("packages"))
}

fn package_path(path: &str) -> Option<(&str, &str)> {
    path.strip_prefix("packages/")?.split_once('/')
}

impl Policy {
    pub(crate) fn entry(&self) -> &str {
        &self.root.entry
    }

    pub(crate) fn valid_source(&self, logical: &str) -> bool {
        if !portable_path(logical) {
            return false;
        }
        if let Some((name, path)) = package_path(logical) {
            return self
                .packages
                .get(name)
                .is_some_and(|package| package.sources.contains_key(path));
        }
        !reserved_namespace(logical)
    }

    pub(crate) fn owner(&self, logical: &str) -> Option<&str> {
        let (name, path) = package_path(logical)?;
        let (owner, package) = self.packages.get_key_value(name)?;
        package.sources.contains_key(path).then_some(owner.as_str())
    }

    pub(crate) fn grant(&self, owner: &str) -> u8 {
        self.root
            .grants
            .get(owner)
            .map_or(0, |grant| grant.channels)
    }

    pub(crate) fn resolve_import(&self, importer: &str, raw: &str) -> Result<String, Error> {
        if !self.valid_source(importer) {
            return Err(Error::new(
                "K006",
                format!("unlisted package source {importer}"),
            ));
        }
        let owner = self.owner(importer).unwrap_or("project");
        if reserved_namespace(raw) {
            let denied = || {
                Error::new(
                    "K006",
                    format!("package {owner} has no direct pin exporting {raw}"),
                )
            };
            let (name, path) = package_path(raw).ok_or_else(denied)?;
            let from = self
                .owner(importer)
                .map_or(&self.root, |name| &self.packages[name]);
            let package = self.packages.get(name).ok_or_else(denied)?;
            if !portable_path(raw)
                || from.requires.get(name) != Some(&package.pin)
                || package.entry != path
            {
                return Err(denied());
            }
            return Ok(raw.to_owned());
        }
        let target = match importer.rsplit_once('/') {
            Some((directory, _)) => format!("{directory}/{raw}"),
            None => raw.to_owned(),
        };
        if !portable_path(&target) {
            return Err(Error::new(
                "M001",
                "expected a portable downward relative .syl path",
            ));
        }
        if !self.valid_source(&target) || self.owner(&target) != self.owner(importer) {
            return Err(Error::new(
                "K006",
                format!("package {owner} cannot import unlisted member {target}"),
            ));
        }
        Ok(target)
    }

    /// Validate exact canonical import edges in the common IR. An edge must
    /// be expressible through one of the approved source-level import forms.
    pub(crate) fn allows_edge(&self, from: &str, to: &str) -> bool {
        if !self.valid_source(from) || !self.valid_source(to) {
            return false;
        }
        let raw = if self.owner(from) != self.owner(to) {
            to
        } else if let Some((directory, _)) = from.rsplit_once('/') {
            let Some(relative) = to
                .strip_prefix(directory)
                .and_then(|tail| tail.strip_prefix('/'))
            else {
                return false;
            };
            relative
        } else {
            to
        };
        self.resolve_import(from, raw)
            .is_ok_and(|resolved| resolved == to)
    }
}

fn read_bounded(
    read: &mut impl FnMut(&str, usize) -> io::Result<Vec<u8>>,
    path: &str,
    limit: usize,
) -> Result<Vec<u8>, Error> {
    let bytes = read(path, limit).map_err(|error| {
        let code = if error.kind() == io::ErrorKind::FileTooLarge {
            "K008"
        } else {
            "K002"
        };
        Error::new(code, format!("{path}: {error}"))
    })?;
    if bytes.len() > limit {
        return Err(Error::new(
            "K008",
            format!("{path}: package byte limit exceeded"),
        ));
    }
    Ok(bytes)
}

fn hash(
    digest: &mut impl FnMut(&[u8]) -> io::Result<String>,
    path: &str,
    bytes: &[u8],
) -> Result<String, Error> {
    let hash = digest(bytes)
        .map_err(|error| Error::new("K002", format!("{path}: SHA-256 provider: {error}")))?;
    if !valid_digest(&hash) {
        return Err(Error::new(
            "K002",
            format!("{path}: invalid SHA-256 provider output"),
        ));
    }
    Ok(hash)
}

struct Resolver<R, D> {
    read: R,
    digest: D,
    packages: BTreeMap<String, Manifest>,
    // A None height indicates an active DFS node. The completed height
    // preserves the depth invariant even when reusing a diamond's tail.
    heights: BTreeMap<String, Option<usize>>,
    members: BTreeMap<String, Vec<u8>>,
    metadata_bytes: usize,
    source_bytes: usize,
}

impl<R, D> Resolver<R, D>
where
    R: FnMut(&str, usize) -> io::Result<Vec<u8>>,
    D: FnMut(&[u8]) -> io::Result<String>,
{
    fn manifest(&mut self, path: &str, expected: Option<&Pin>) -> Result<Manifest, Error> {
        let bytes = read_bounded(
            &mut self.read,
            path,
            MAX_METADATA_BYTES - self.metadata_bytes,
        )?;
        self.metadata_bytes += bytes.len();
        let digest = hash(&mut self.digest, path, &bytes)?;
        if expected.is_some_and(|pin| pin.digest != digest) {
            return Err(Error::new(
                "K003",
                format!("{path}: manifest SHA-256 mismatch"),
            ));
        }
        manifest::parse(path, &bytes, digest, expected.is_some())
    }

    fn visit(&mut self, name: &str, pin: &Pin, depth: usize) -> Result<usize, Error> {
        let depth_error = || {
            Error::new(
                "K008",
                format!("dependency path to {name} exceeds 16 edges"),
            )
        };
        if depth > MAX_DEPTH {
            return Err(depth_error());
        }
        if let Some(selected) = self.packages.get(name) {
            if selected.pin != *pin {
                return Err(Error::new(
                    "K004",
                    format!("conflicting exact pins for package {name}"),
                ));
            }
            let Some(height) = self.heights[name] else {
                return Err(Error::new(
                    "K004",
                    format!("cyclic declared dependency on {name}"),
                ));
            };
            if depth + height > MAX_DEPTH {
                return Err(depth_error());
            }
            return Ok(height);
        }
        if self.packages.len() == MAX_PACKAGES {
            return Err(Error::new("K008", "more than 32 selected libraries"));
        }
        let path = format!("packages/{name}/Syle.package");
        let selected = self.manifest(&path, Some(pin))?;
        if selected.name != name || selected.pin != *pin {
            return Err(Error::new(
                "K004",
                format!("{path}: declared identity differs from exact pin"),
            ));
        }
        for (member, expected) in &selected.sources {
            if self.members.len() == MAX_MEMBERS {
                return Err(Error::new("K008", "more than 128 listed package members"));
            }
            let physical = format!("packages/{name}/src/{member}");
            let limit = MAX_SOURCE_BYTES.min(MAX_VENDOR_BYTES - self.source_bytes);
            let bytes = read_bounded(&mut self.read, &physical, limit)?;
            self.source_bytes += bytes.len();
            if hash(&mut self.digest, &physical, &bytes)? != *expected {
                return Err(Error::new(
                    "K003",
                    format!("{physical}: source SHA-256 mismatch"),
                ));
            }
            self.members
                .insert(format!("packages/{name}/{member}"), bytes);
        }
        let requires = selected.requires.clone();
        self.packages.insert(name.to_owned(), selected);
        self.heights.insert(name.to_owned(), None);
        let mut height = 0;
        for (dependency, pin) in &requires {
            height = height.max(1 + self.visit(dependency, pin, depth + 1)?);
        }
        self.heights.insert(name.to_owned(), Some(height));
        Ok(height)
    }
}

impl Policy {
    fn validate_grants(&self) -> Result<(), Error> {
        for (name, grant) in &self.root.grants {
            let Some(package) = self.packages.get(name) else {
                return Err(Error::new(
                    "K007",
                    format!("grant for unselected package {name}"),
                ));
            };
            if package.pin != grant.pin || grant.channels & !package.ceiling != 0 {
                return Err(Error::new(
                    "K007",
                    format!("grant for {name} differs from exact pin or ceiling"),
                ));
            }
        }
        Ok(())
    }

    fn canonical_lock(&self) -> Vec<u8> {
        let mut lock = format!("syle-lock 1\nroot {}\n", self.root.pin.digest);
        for (name, package) in &self.packages {
            writeln!(
                lock,
                "package {name} {} {}",
                package.pin.version, package.pin.digest
            )
            .unwrap();
        }
        // The reserved root owner participates in the same ASCII ordering as
        // every package owner. Library manifests cannot use that name.
        let mut owners: BTreeMap<&str, &Manifest> = self
            .packages
            .iter()
            .map(|(name, package)| (name.as_str(), package))
            .collect();
        owners.insert("project", &self.root);
        for (owner, package) in owners {
            for target in package.requires.keys() {
                writeln!(lock, "edge {owner} {target}").unwrap();
            }
        }
        for (name, package) in &self.packages {
            for (path, digest) in &package.sources {
                writeln!(lock, "source {name} {path} {digest}").unwrap();
            }
        }
        for (name, grant) in &self.root.grants {
            writeln!(
                lock,
                "grant {name} {} {} {}",
                grant.pin.version,
                grant.pin.digest,
                channels_name(grant.channels)
            )
            .unwrap();
        }
        lock.into_bytes()
    }
}

/// Resolve every declared exact dependency and hash every listed member.
/// The caller must enforce physical containment and provide SHA-256.
pub(crate) fn resolve(
    read: impl FnMut(&str, usize) -> io::Result<Vec<u8>>,
    digest: impl FnMut(&[u8]) -> io::Result<String>,
) -> Result<Plan, Error> {
    let mut resolver = Resolver {
        read,
        digest,
        packages: BTreeMap::new(),
        heights: BTreeMap::new(),
        members: BTreeMap::new(),
        metadata_bytes: 0,
        source_bytes: 0,
    };
    let root = resolver.manifest(ROOT_MANIFEST, None)?;
    for (name, pin) in &root.requires {
        resolver.visit(name, pin, 1)?;
    }
    let policy = Policy {
        root,
        packages: resolver.packages,
    };
    policy.validate_grants()?;
    let lock = policy.canonical_lock();
    if lock.len() > MAX_METADATA_BYTES - resolver.metadata_bytes {
        return Err(Error::new(
            "K008",
            "aggregate package metadata exceeds 1 MiB",
        ));
    }
    Ok(Plan {
        policy,
        members: resolver.members,
        lock,
        metadata_bytes: resolver.metadata_bytes,
    })
}

#[cfg(test)]
mod tests;
