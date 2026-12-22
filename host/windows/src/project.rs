//! Win32 boundary for Evolution imports. The caller selects and reads the entry.
//! Its physical parent and that parent's ancestors must be trusted and stable.
//! Keep checked handles while assembling the graph. These are per-file snapshots,
//! not an atomic filesystem transaction or protection against a hostile host.

use std::{
    collections::BTreeSet,
    ffi::OsString,
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    os::windows::{
        ffi::{OsStrExt, OsStringExt},
        fs::{MetadataExt, OpenOptionsExt},
        io::{AsRawHandle, RawHandle},
    },
    path::{Component, Path, PathBuf, Prefix},
    time::{SystemTime, UNIX_EPOCH},
};

/// Open the explicitly selected formatter source without following its final link.
pub fn formatter_input(path: &Path) -> io::Result<File> {
    let absolute = std::path::absolute(path)?;
    let Some(Component::Prefix(prefix)) = absolute.components().next() else {
        return Err(invalid("expected a Windows disk source"));
    };
    let drive = match prefix.kind() {
        Prefix::Disk(letter) | Prefix::VerbatimDisk(letter) => letter,
        _ => return Err(invalid("expected a Windows disk source")),
    };
    check_drive(drive)?;
    if path
        .file_name()
        .is_none_or(|name| name.as_encoded_bytes().contains(&b':'))
    {
        return Err(invalid("alternate data streams cannot be formatted"));
    }
    let file = open_existing(path, false, true)?;
    identity(&file)?;
    let physical = final_path(&file)?;
    require_local(&physical)?;
    if [path, physical.as_path()].iter().any(|path| {
        path.file_name()
            .is_none_or(|name| name.as_encoded_bytes().contains(&b':'))
    }) {
        return Err(invalid("alternate data streams cannot be formatted"));
    }
    Ok(file)
}

pub fn formatter_unchanged(
    path: &Path,
    entry: &File,
    bytes: &[u8],
    limit: usize,
) -> io::Result<()> {
    let mut current = formatter_input(path)?;
    if identity(&current)? != identity(entry)? || final_path(&current)? != final_path(entry)? {
        return Err(invalid("source identity changed during formatting"));
    }
    let mut observed = Vec::new();
    (&mut current)
        .take(limit as u64 + 1)
        .read_to_end(&mut observed)?;
    if observed != bytes {
        return Err(invalid("source content changed during formatting"));
    }
    Ok(())
}

pub fn project_loader<'a>(
    path: &'a Path,
    entry: &'a File,
    bytes: &'a [u8],
    limit: usize,
    entry_limit: usize,
) -> impl FnMut(&str) -> io::Result<Vec<u8>> + 'a {
    let mut project = None;
    move |relative| {
        if project.is_none() {
            project = Some(Project::open(path, entry, bytes, entry_limit)?);
        }
        project
            .as_mut()
            .expect("initialized above")
            .read(relative, limit)
    }
}

pub struct LaunchProject {
    project: Project,
    pub executable: PathBuf,
}

impl LaunchProject {
    pub fn open(path: &Path) -> io::Result<Self> {
        let absolute = std::path::absolute(path)?;
        let Some(Component::Prefix(prefix)) = absolute.components().next() else {
            return Err(invalid("expected a Windows disk executable"));
        };
        let drive = match prefix.kind() {
            Prefix::Disk(letter) | Prefix::VerbatimDisk(letter) => letter,
            _ => return Err(invalid("expected a Windows disk executable")),
        };
        check_drive(drive)?;
        if absolute
            .file_name()
            .is_none_or(|name| name.as_encoded_bytes().contains(&b':'))
        {
            return Err(invalid("invalid executable filename"));
        }
        let probe = open_existing(&absolute, false, false)?;
        let executable = final_path(&probe)?;
        require_local(&executable)?;
        let id = identity(&probe)?;
        let root = executable
            .parent()
            .ok_or_else(|| invalid("missing executable directory"))?;
        let directory = pin_directory(root, id.volume)?;
        let pinned = checked(&absolute, &executable, false, true, id.volume)?;
        if identity(&pinned)? != id {
            return Err(invalid("executable identity changed"));
        }
        let project = Project {
            root: root.to_owned(),
            volume: id.volume,
            seen: BTreeSet::from([id]),
            held: vec![directory, pinned],
        };
        Ok(Self {
            project,
            executable,
        })
    }

    pub fn input(&mut self, relative: &str) -> io::Result<File> {
        let path = self.project.location(relative)?;
        self.project.read_file(&path).map(|(_, file)| file)
    }

    pub fn output(&mut self, relative: &str) -> io::Result<File> {
        let path = self.project.location(relative)?;
        let file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .access_mode(GENERIC_WRITE | FILE_READ_ATTRIBUTES)
            .share_mode(FILE_SHARE_READ)
            .custom_flags(OPEN_REPARSE_POINT | OPEN_NO_RECALL)
            .open(&path)?;
        inspect(&file, false)?;
        let id = identity(&file)?;
        if id.volume != self.project.volume
            || final_path(&file)? != path
            || !self.project.seen.insert(id)
        {
            return Err(invalid("output spelling or file identity mismatch"));
        }
        Ok(file)
    }
}

struct Project {
    root: PathBuf,
    volume: u64,
    seen: BTreeSet<Identity>,
    held: Vec<File>,
}

/// Package mode selects one explicit local root, rather than inferring a root
/// from an entry file. Hold its physical name throughout resolution and build.
pub struct PackageProject(Project);

impl PackageProject {
    pub fn open(path: &Path) -> io::Result<Self> {
        let absolute = std::path::absolute(path)?;
        let Some(Component::Prefix(prefix)) = absolute.components().next() else {
            return Err(invalid("expected a Windows disk project directory"));
        };
        let expected: PathBuf = match prefix.kind() {
            Prefix::Disk(letter) => {
                check_drive(letter)?;
                let mut physical = OsString::from(r"\\?\");
                physical.push(absolute.components().collect::<PathBuf>());
                physical.into()
            }
            Prefix::VerbatimDisk(letter) => {
                check_drive(letter)?;
                absolute.components().collect()
            }
            _ => return Err(invalid("expected a Windows disk project directory")),
        };
        if expected.components().any(|part| match part {
            Component::Normal(name) => name.as_encoded_bytes().contains(&b':'),
            Component::ParentDir | Component::CurDir => true,
            _ => false,
        }) {
            return Err(invalid("invalid project directory path"));
        }
        let probe = open_existing(&expected, true, false)?;
        let id = identity(&probe)?;
        // Permit fresh child creation while denying rename/removal of the root.
        let directory =
            open_existing_with_share(&expected, true, true, FILE_SHARE_READ | FILE_SHARE_WRITE)?;
        if final_path(&probe)?.as_os_str() != expected.as_os_str()
            || final_path(&directory)?.as_os_str() != expected.as_os_str()
            || identity(&directory)? != id
        {
            return Err(invalid("project directory spelling or identity mismatch"));
        }
        Ok(Self(Project {
            root: expected,
            volume: id.volume,
            seen: BTreeSet::new(),
            held: vec![directory],
        }))
    }

    pub fn root(&self) -> &Path {
        &self.0.root
    }

    pub fn read(&mut self, relative: &str, limit: usize) -> io::Result<Vec<u8>> {
        let bytes = self.0.read(relative, limit)?;
        if bytes.len() > limit {
            return Err(io::Error::new(
                io::ErrorKind::FileTooLarge,
                "package input exceeds its read bound",
            ));
        }
        Ok(bytes)
    }

    pub fn publish_lock(&self, name: &str, bytes: &[u8]) -> io::Result<()> {
        let root = self.root();
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(io::Error::other)?
            .as_nanos();
        let stage = root.join(format!(".syle-package-{}-{timestamp}", std::process::id()));
        crate::stage::create(&stage)?;
        let file = stage.join("lock");
        let result = (|| {
            {
                let mut output = OpenOptions::new()
                    .create_new(true)
                    .write(true)
                    .open(&file)?;
                output.write_all(bytes)?;
                output.sync_all()?;
            }
            let wide = |path: &Path| -> Vec<u16> {
                path.as_os_str().encode_wide().chain(Some(0)).collect()
            };
            // SAFETY: both paths are live NUL-terminated strings on the same
            // volume. No replace or copy flag is supplied. The completed
            // lock moves from protected staging to a fresh destination.
            let success =
                unsafe { MoveFileExW(wide(&file).as_ptr(), wide(&root.join(name)).as_ptr(), 8) };
            if success == 0 {
                return Err(io::Error::last_os_error());
            }
            Ok(())
        })();
        let _ = fs::remove_file(&file);
        let _ = fs::remove_dir(&stage);
        result
    }
}

impl Project {
    fn open(path: &Path, entry: &File, bytes: &[u8], limit: usize) -> io::Result<Self> {
        let physical = final_path(entry)?;
        require_local(&physical)?;
        let root = physical
            .parent()
            .ok_or_else(|| invalid("missing project directory"))?;
        let name = physical
            .file_name()
            .ok_or_else(|| invalid("missing entry filename"))?;
        if name.as_encoded_bytes().contains(&b':') {
            return Err(invalid("alternate data streams cannot anchor imports"));
        }
        let id = identity(entry)?;
        // Check the caller's final component without following an entry link.
        let original = checked(path, &physical, false, false, id.volume)?;
        if identity(&original)? != id {
            return Err(invalid("entry identity changed before import loading"));
        }
        let directory = pin_directory(root, id.volume)?;
        let mut project = Self {
            root: root.to_owned(),
            volume: id.volume,
            seen: BTreeSet::new(),
            held: vec![original, directory],
        };
        let (current, observed) = project.snapshot(&physical, limit)?;
        if current != id || observed != bytes {
            return Err(invalid("entry changed while loading imports"));
        }
        Ok(project)
    }

    fn read(&mut self, relative: &str, limit: usize) -> io::Result<Vec<u8>> {
        let path = self.location(relative)?;
        self.snapshot(&path, limit).map(|(_, bytes)| bytes)
    }

    fn location(&mut self, relative: &str) -> io::Result<PathBuf> {
        // The frontend already enforces the portable grammar, including DOS
        // reserved names. Independently require each join to append one name.
        let mut path = self.root.clone();
        let mut parts = relative.split('/').peekable();
        while let Some(part) = parts.next() {
            let mut components = Path::new(part).components();
            if !matches!(components.next(), Some(Component::Normal(n)) if n == part)
                || components.next().is_some()
                || part.contains(':')
            {
                return Err(invalid("invalid local import path"));
            }
            path.push(part);
            if parts.peek().is_some() {
                self.held.push(pin_directory(&path, self.volume)?);
            }
        }
        Ok(path)
    }

    fn read_file(&mut self, path: &Path) -> io::Result<(Identity, File)> {
        // Reject reparse points and recall-on-access placeholders before
        // requesting data access. Pin this name until the data handle is checked.
        let probe = checked(path, path, false, false, self.volume)?;
        let file = checked(path, path, false, true, self.volume)?;
        let id = identity(&file)?;
        if id != identity(&probe)? || !self.seen.insert(id) {
            return Err(invalid("changed or duplicate source identity"));
        }
        Ok((id, file))
    }

    fn snapshot(&mut self, path: &Path, limit: usize) -> io::Result<(Identity, Vec<u8>)> {
        let (id, file) = self.read_file(path)?;
        let before = file.metadata()?;
        let mut bytes = Vec::new();
        (&file).take(limit as u64 + 1).read_to_end(&mut bytes)?;
        let after = file.metadata()?;
        if before.len() != after.len()
            || before.last_write_time() != after.last_write_time()
            || bytes.len() as u64 != after.len().min(limit as u64 + 1)
            || identity(&file)? != id
        {
            return Err(invalid("source changed during read"));
        }
        self.held.push(file);
        Ok((id, bytes))
    }
}

fn invalid(message: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

fn pin_directory(path: &Path, volume: u64) -> io::Result<File> {
    // Attribute-only opens need not participate in normal sharing checks.
    // Hold a read handle as well to deny ordinary delete/rename operations.
    let probe = checked(path, path, true, false, volume)?;
    let held = checked(path, path, true, true, volume)?;
    if identity(&probe)? != identity(&held)? {
        return Err(invalid("directory changed while loading imports"));
    }
    Ok(held)
}

#[cfg(test)]
fn pin_bootstrap_directory(path: &Path, id: Identity) -> io::Result<File> {
    // CreateHardLink needs write sharing on the destination directory. Keep
    // delete sharing disabled so the directory cannot be renamed or removed.
    let held = open_existing_with_share(path, true, true, FILE_SHARE_READ | FILE_SHARE_WRITE)?;
    if final_path(&held)?.as_os_str() != path.as_os_str() || identity(&held)? != id {
        return Err(invalid("bootstrap scratch identity changed"));
    }
    Ok(held)
}

const FILE_READ_ATTRIBUTES: u32 = 0x80;
const GENERIC_READ: u32 = 0x8000_0000;
const FILE_SHARE_READ: u32 = 1;
const FILE_SHARE_WRITE: u32 = 2;
const BACKUP_SEMANTICS: u32 = 0x0200_0000;
const OPEN_REPARSE_POINT: u32 = 0x0020_0000;
const OPEN_NO_RECALL: u32 = 0x0010_0000;
const REPARSE: u32 = 0x400;
const OFFLINE: u32 = 0x1000;
const RECALL_ON_OPEN: u32 = 0x0004_0000;
const RECALL_ON_DATA_ACCESS: u32 = 0x0040_0000;
const GENERIC_WRITE: u32 = 0x4000_0000;

fn checked(
    path: &Path,
    expected: &Path,
    directory: bool,
    data: bool,
    volume: u64,
) -> io::Result<File> {
    let file = open_existing(path, directory, data)?;
    // Compare the normalized handle name exactly, including case and the whole
    // component boundary. Do not authorize a path by string prefix alone.
    if final_path(&file)?.as_os_str() != expected.as_os_str() || identity(&file)?.volume != volume {
        return Err(invalid(
            "source spelling, volume or project boundary mismatch",
        ));
    }
    Ok(file)
}

fn open_existing(path: &Path, directory: bool, data: bool) -> io::Result<File> {
    open_existing_with_share(path, directory, data, FILE_SHARE_READ)
}

fn open_existing_with_share(
    path: &Path,
    directory: bool,
    data: bool,
    share: u32,
) -> io::Result<File> {
    let mut flags = OPEN_REPARSE_POINT | OPEN_NO_RECALL;
    if directory {
        flags |= BACKUP_SEMANTICS;
    }
    let file = OpenOptions::new()
        .access_mode(if data {
            GENERIC_READ
        } else {
            FILE_READ_ATTRIBUTES
        })
        .share_mode(share)
        .custom_flags(flags)
        .open(path)?;
    inspect(&file, directory)?;
    Ok(file)
}

fn inspect(file: &File, directory: bool) -> io::Result<()> {
    let meta = file.metadata()?;
    if meta.file_attributes() & (REPARSE | OFFLINE | RECALL_ON_OPEN | RECALL_ON_DATA_ACCESS) != 0 {
        return Err(invalid(
            "reparse points and offline sources are unsupported",
        ));
    }
    if (directory && !meta.is_dir()) || (!directory && !meta.is_file()) {
        return Err(invalid("wrong import filesystem object type"));
    }
    Ok(())
}

// Win32 FILE_ID_INFO, including the full 128-bit identifier for ReFS.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Eq, Ord, PartialEq, PartialOrd)]
struct Identity {
    volume: u64,
    id: [u8; 16],
}

// Win32 FILE_STANDARD_INFO. The last fields are BOOLEAN (one byte).
#[repr(C)]
#[derive(Default)]
struct Standard {
    allocation_size: i64,
    end_of_file: i64,
    links: u32,
    delete_pending: u8,
    directory: u8,
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetFileInformationByHandleEx(
        file: RawHandle,
        class: i32,
        buffer: *mut std::ffi::c_void,
        size: u32,
    ) -> i32;
    fn GetFinalPathNameByHandleW(file: RawHandle, buffer: *mut u16, size: u32, flags: u32) -> u32;
    fn GetDriveTypeW(root: *const u16) -> u32;
    fn GetFileType(file: RawHandle) -> u32;
    fn MoveFileExW(existing: *const u16, new: *const u16, flags: u32) -> i32;
}

fn identity(file: &File) -> io::Result<Identity> {
    let mut id = Identity::default();
    let mut info = Standard::default();
    let handle = file.as_raw_handle();
    // SAFETY: file owns the live handle for all synchronous calls. Each
    // information class receives its writable repr(C) structure and exact size.
    unsafe {
        if GetFileType(handle) != 1 {
            return Err(invalid("imports require disk files"));
        }
        if GetFileInformationByHandleEx(
            handle,
            1, // FileStandardInfo
            std::ptr::from_mut(&mut info).cast(),
            size_of::<Standard>() as u32,
        ) == 0
            || GetFileInformationByHandleEx(
                handle,
                18, // FileIdInfo
                std::ptr::from_mut(&mut id).cast(),
                size_of::<Identity>() as u32,
            ) == 0
        {
            return Err(io::Error::last_os_error());
        }
    }
    if info.delete_pending != 0 || id.id == [0; 16] {
        return Err(invalid("unavailable or unstable source identity"));
    }
    if info.directory == 0 && info.links != 1 {
        return Err(invalid("hard-linked sources are unsupported"));
    }
    Ok(id)
}

fn final_path(file: &File) -> io::Result<PathBuf> {
    let mut buffer = vec![0u16; 32_768];
    // SAFETY: the borrowed handle remains open, and the writable slice has
    // exactly the supplied UTF-16 capacity. Zero flags select normalized DOS paths.
    let n = unsafe {
        GetFinalPathNameByHandleW(
            file.as_raw_handle(),
            buffer.as_mut_ptr(),
            buffer.len() as u32,
            0,
        )
    } as usize;
    if n == 0 {
        return Err(io::Error::last_os_error());
    }
    if n >= buffer.len() {
        return Err(invalid("physical path too long"));
    }
    Ok(OsString::from_wide(&buffer[..n]).into())
}

fn require_local(path: &Path) -> io::Result<()> {
    let drive = match path.components().next() {
        Some(Component::Prefix(prefix)) => match prefix.kind() {
            Prefix::VerbatimDisk(letter) if path.is_absolute() => letter,
            _ => return Err(invalid("imports require a local drive")),
        },
        _ => return Err(invalid("missing physical drive")),
    };
    check_drive(drive)
}

fn check_drive(drive: u8) -> io::Result<()> {
    let root = [u16::from(drive), 58, 92, 0];
    // SAFETY: root is a live NUL-terminated UTF-16 drive root.
    if unsafe { GetDriveTypeW(root.as_ptr()) } != 3 {
        return Err(invalid("imports require a fixed local drive"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn bootstrap_pin_allows_new_publication_and_blocks_rename() -> io::Result<()> {
        let base = std::env::temp_dir().join(format!("syle-bootstrap-fs-{}", std::process::id()));
        fs::create_dir(&base)?;
        let base = fs::canonicalize(base)?;
        let scratch = base.join("scratch");
        fs::create_dir(&scratch)?;
        let stage = scratch.join("stage.obj");
        let output = scratch.join("program.exe");
        fs::write(&stage, b"completed image")?;
        {
            let probe = open_existing(&scratch, true, false)?;
            let _pinned = pin_bootstrap_directory(&scratch, identity(&probe)?)?;
            fs::hard_link(&stage, &output)?;
            assert_eq!(
                fs::hard_link(&stage, &output).unwrap_err().kind(),
                io::ErrorKind::AlreadyExists
            );
            assert!(fs::rename(&scratch, base.join("moved")).is_err());
            assert_eq!(fs::read(&output)?, b"completed image");
        }
        fs::remove_file(output)?;
        fs::remove_file(stage)?;
        fs::remove_dir(scratch)?;
        fs::remove_dir(base)
    }

    #[test]
    fn project_checks_physical_sources_and_retains_read_handles() -> io::Result<()> {
        let dir = std::env::temp_dir().join(format!("syle-project-fs-{}", std::process::id()));
        fs::create_dir(&dir)?;
        let main = dir.join("main.syl");
        let lib = dir.join("Library.syl");
        fs::write(&main, b"initial")?;
        fs::write(&lib, b"library")?;
        let entry = File::open(&main)?;
        assert!(
            project_loader(&main, &entry, b"stale", 2 * 1024 * 1024, 2 * 1024 * 1024)(
                "Library.syl"
            )
            .is_err()
        );
        {
            let mut load =
                project_loader(&main, &entry, b"initial", 2 * 1024 * 1024, 2 * 1024 * 1024);
            assert!(load("library.syl").is_err());
            assert_eq!(load("Library.syl")?, b"library");
            assert!(OpenOptions::new().write(true).open(&lib).is_err());
        }
        fs::write(&lib, b"changed")?;
        let alias = dir.join("alias.syl");
        fs::hard_link(&lib, &alias)?;
        assert!(
            project_loader(&main, &entry, b"initial", 2 * 1024 * 1024, 2 * 1024 * 1024)(
                "alias.syl"
            )
            .is_err()
        );
        drop(entry);
        fs::remove_file(alias)?;
        fs::remove_file(lib)?;
        fs::remove_file(main)?;
        fs::remove_dir(dir)
    }
}
