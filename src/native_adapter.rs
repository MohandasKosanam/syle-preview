//! Validate explicit, trusted Win64 adapter snapshots before they reach the linker.
use std::{
    collections::{BTreeMap, BTreeSet},
    io,
};
use syle::{
    ir::{Program, adapter_name},
    link::VerifiedAdapterObject,
};

pub(super) const MAX_ADAPTERS: usize = 16;

#[derive(Default)]
pub(super) struct Grants<'a>(BTreeMap<&'a str, &'a str>);

impl<'a> Grants<'a> {
    pub fn insert(&mut self, argument: &'a str) -> Result<(), String> {
        let Some((name, path)) = argument.split_once('=') else {
            return Err("F005: expected --adapter name=relative/path.obj".into());
        };
        if !adapter_name(name) || !object_path(path) {
            return Err("F005: invalid adapter ID or project-relative .obj path".into());
        }
        if self.0.len() == MAX_ADAPTERS
            || self.0.contains_key(name)
            || self.0.values().any(|&known| known == path)
        {
            return Err("F005: duplicate adapter grant, object path or excess grants".into());
        }
        self.0.insert(name, path);
        Ok(())
    }

    pub fn snapshots(
        &self,
        program: &Program,
        mut read: impl FnMut(&str) -> io::Result<Vec<u8>>,
    ) -> Result<(Vec<VerifiedAdapterObject>, Vec<String>), String> {
        let mut expected: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
        for declaration in program
            .functions()
            .iter()
            .filter_map(|f| f.external.as_ref())
        {
            expected
                .entry(&declaration.adapter)
                .or_default()
                .insert(&declaration.symbol);
        }
        if let Some(name) = expected.keys().find(|name| !self.0.contains_key(**name)) {
            return Err(format!("F005: missing explicit adapter grant for {name}"));
        }
        if let Some(name) = self.0.keys().find(|name| !expected.contains_key(**name)) {
            return Err(format!("F005: unused adapter grant for {name}"));
        }
        let mut objects = Vec::with_capacity(expected.len());
        let mut receipts = Vec::with_capacity(expected.len());
        for (index, (&name, &path)) in self.0.iter().enumerate() {
            let bytes = read(path).map_err(|e| format!("F006: cannot open adapter {name}: {e}"))?;
            let object = VerifiedAdapterObject::verify(bytes, &expected[name])
                .map_err(|e| format!("{}: adapter {name}: {e}", e.code()))?;
            let hash =
                sha256(object.as_bytes()).map_err(|e| format!("F006: adapter {name}: {e}"))?;
            receipts.push(format!(
                "adapter {name} path={path} staged=adapter-{index:02}.obj sha256={hash}"
            ));
            objects.push(object);
        }
        Ok((objects, receipts))
    }
}

fn object_path(path: &str) -> bool {
    let Some(stems) = path.strip_suffix(".obj") else {
        return false;
    };
    path.len() <= 1024 && stems.split('/').all(|part| {
        let device = part.to_ascii_uppercase();
        let device = device.as_bytes();
        let numbered =
            matches!(device, [b'C', b'O', b'M', n] | [b'L', b'P', b'T', n] if n.is_ascii_digit());
        !part.is_empty()
            && part.len() <= 251
            && part
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
            && !numbered
            && !matches!(device, b"CON" | b"PRN" | b"AUX" | b"NUL")
    })
}

#[cfg(windows)]
pub(super) fn sha256(bytes: &[u8]) -> io::Result<String> {
    use std::{ffi::c_void, fmt::Write, ptr};

    #[link(name = "bcrypt")]
    unsafe extern "system" {
        fn BCryptHash(
            algorithm: *mut c_void,
            secret: *const u8,
            secret_len: u32,
            input: *const u8,
            input_len: u32,
            output: *mut u8,
            output_len: u32,
        ) -> i32;
    }

    const BCRYPT_SHA256_ALG_HANDLE: usize = 0x41;
    let mut digest = [0u8; 32];
    let len = u32::try_from(bytes.len()).map_err(io::Error::other)?;
    // SAFETY: use the documented SHA-256 pseudo-handle with no secret. The
    // synchronous call receives live input and writable output of exact lengths.
    let status = unsafe {
        BCryptHash(
            ptr::without_provenance_mut(BCRYPT_SHA256_ALG_HANDLE),
            ptr::null(),
            0,
            bytes.as_ptr(),
            len,
            digest.as_mut_ptr(),
            digest.len() as u32,
        )
    };
    if status != 0 {
        return Err(io::Error::other(format!(
            "SHA-256 provider status {status:#010x}"
        )));
    }
    let mut result = String::with_capacity(64);
    for byte in digest {
        write!(&mut result, "{byte:02x}").unwrap();
    }
    Ok(result)
}

#[cfg(not(windows))]
fn sha256(_: &[u8]) -> io::Result<String> {
    Err(io::Error::other("native adapter hashing requires Windows"))
}
