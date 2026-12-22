//! Wire checked Windows host services into the native CLI.
use std::{fs::File, io, path::Path};
use syle::source::MAX_BYTES;

pub(super) use syle_windows_host::{LaunchProject, formatter_input};

pub(super) fn formatter_unchanged(path: &Path, entry: &File, bytes: &[u8]) -> io::Result<()> {
    syle_windows_host::formatter_unchanged(path, entry, bytes, MAX_BYTES)
}

pub(super) fn loader<'a>(
    path: &'a Path,
    entry: &'a File,
    bytes: &'a [u8],
) -> impl FnMut(&str) -> io::Result<Vec<u8>> + 'a {
    syle_windows_host::project_loader(path, entry, bytes, MAX_BYTES, MAX_BYTES)
}

pub(super) fn adapter_loader<'a>(
    path: &'a Path,
    entry: &'a File,
    bytes: &'a [u8],
) -> impl FnMut(&str) -> io::Result<Vec<u8>> + 'a {
    syle_windows_host::project_loader(path, entry, bytes, syle::link::MAX_ADAPTER_BYTES, MAX_BYTES)
}
