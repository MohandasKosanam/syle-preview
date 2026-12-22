//! Process-owned adaptive compilation. A cache hit reuses only verified
//! lexing and parsing of an exact source, never its project-level decisions.
use crate::{
    Edition, Timings,
    ir::{Profile, Program},
    modules::{Graph, ReadOptions},
    parser,
    source::{ProjectError, Result},
};
use std::{
    collections::{VecDeque, hash_map::DefaultHasher},
    hash::{Hash, Hasher},
    io,
    path::{Path, PathBuf},
};

pub(crate) mod functions;

const CACHE_SCHEMA: u16 = 1;
const CACHE_ENTRIES: usize = 64;
const CACHE_BYTES: usize = 48 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Full,
    Incremental,
    Cached,
    Parallel,
}

/// Counts for the latest request. Parsed includes failed lex/parse attempts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    pub parsed: usize,
    pub reused: usize,
    pub invalidated: usize,
    pub rejected: usize,
    pub workers: usize,
}

#[derive(Clone)]
pub(crate) struct ParsedSource {
    pub unit: parser::Unit,
    pub literals: Vec<String>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Key {
    schema: u16,
    compiler_version: &'static str,
    edition: Edition,
    profile: Profile,
    root: bool,
    hint: u64,
    len: usize,
}

impl Key {
    fn new(bytes: &[u8], edition: Edition, profile: Profile, root: bool) -> Self {
        let mut hasher = DefaultHasher::new();
        bytes.hash(&mut hasher);
        Self {
            schema: CACHE_SCHEMA,
            compiler_version: env!("CARGO_PKG_VERSION"),
            edition,
            profile,
            root,
            hint: hasher.finish(),
            len: bytes.len(),
        }
    }
}

struct Entry {
    key: Key,
    source: Vec<u8>,
    parsed: ParsedSource,
    path: Option<PathBuf>,
    used: bool,
    bytes: usize,
}

pub struct Session {
    mode: Mode,
    entries: VecDeque<Entry>,
    bytes: usize,
    stats: Stats,
}

impl Session {
    pub fn new(mode: Mode) -> Self {
        Self {
            mode,
            entries: VecDeque::new(),
            bytes: 0,
            stats: Stats::default(),
        }
    }

    pub fn reset_stats(&mut self) {
        self.stats = Stats::default();
    }

    pub fn stats(&self) -> Stats {
        self.stats
    }

    /// The loader is re-exercised on every request. Its caller retains the
    /// same containment, identity and immutable snapshot obligations as check.
    pub fn compile_project(
        &mut self,
        entry: &Path,
        bytes: &[u8],
        profile: Profile,
        edition: Edition,
        times: &mut Timings,
        mut load: impl FnMut(&str) -> io::Result<Vec<u8>>,
    ) -> std::result::Result<Program, ProjectError> {
        self.stats = Stats::default();
        let graph = Graph::read(
            entry,
            bytes,
            edition,
            times,
            Some(&mut load),
            ReadOptions {
                adaptive: Some((self, profile)),
                observe: None,
            },
        );
        self.finish_sources();
        crate::build_adaptive(graph?, profile, edition, times, self)
    }

    /// Reuse parsing only after a caller has freshly verified the selected lock
    /// and every declared dependency snapshot for this request.
    #[cfg(windows)]
    pub(crate) fn compile_locked_package(
        &mut self,
        root: &Path,
        locked: &crate::package::Locked<'_>,
        bytes: &[u8],
        profile: Profile,
        times: &mut Timings,
        mut load: impl FnMut(&str) -> io::Result<Vec<u8>>,
    ) -> std::result::Result<Program, ProjectError> {
        let graph = Graph::read_locked(
            root,
            locked.plan(),
            bytes,
            times,
            &mut load,
            Some((self, profile)),
        );
        self.finish_sources();
        crate::build_adaptive(graph?, profile, Edition::Evolution, times, self)
    }

    fn finish_sources(&mut self) {
        if self.mode == Mode::Incremental {
            let mut removed = 0;
            let mut reclaimed = 0;
            self.entries.retain_mut(|entry| {
                if entry.used {
                    entry.used = false;
                    true
                } else {
                    removed += 1;
                    reclaimed += entry.bytes;
                    false
                }
            });
            self.stats.invalidated += removed;
            self.bytes -= reclaimed;
        }
    }

    pub(crate) fn worker_count(&mut self, workers: usize) {
        self.stats.workers = workers;
    }

    pub(crate) fn parallel(&self) -> bool {
        self.mode == Mode::Parallel
    }

    pub(crate) fn parse(
        &mut self,
        file: &Path,
        bytes: &[u8],
        edition: Edition,
        profile: Profile,
        root: bool,
        lex_parse: impl FnOnce() -> Result<ParsedSource>,
    ) -> Result<ParsedSource> {
        if bytes.len() > crate::source::MAX_BYTES {
            self.stats.parsed += 1;
            return lex_parse();
        }
        let path = match self.mode {
            Mode::Full | Mode::Parallel => {
                self.stats.parsed += 1;
                return lex_parse();
            }
            Mode::Incremental => Some(file),
            Mode::Cached => None,
        };
        let key = Key::new(bytes, edition, profile, root);
        let candidate = self.entries.iter().position(|entry| {
            if let Some(path) = path {
                entry.path.as_deref() == Some(path)
            } else {
                // Versions are checked below, so an outdated matching record
                // is removed rather than silently retained in this bucket.
                entry.key.hint == key.hint
                    && entry.key.len == key.len
                    && entry.key.edition == key.edition
                    && entry.key.profile == key.profile
                    && entry.key.root == key.root
            }
        });
        if let Some(at) = candidate {
            let mut entry = self.entries.remove(at).expect("located cache entry");
            if entry.key == key && entry.source == bytes {
                self.stats.reused += 1;
                entry.used = true;
                let parsed = entry.parsed.clone();
                self.entries.push_back(entry);
                return Ok(parsed);
            }
            self.bytes -= entry.bytes;
            if entry.key.schema != CACHE_SCHEMA
                || entry.key.compiler_version != env!("CARGO_PKG_VERSION")
                || entry.key == key
            {
                self.stats.rejected += 1;
            } else {
                self.stats.invalidated += 1;
            }
        }
        self.stats.parsed += 1;
        let parsed = lex_parse()?;
        let cost = parsed.unit.cache_bytes()
            + bytes.len()
            + parsed.literals.capacity() * size_of::<String>()
            + parsed.literals.iter().map(String::capacity).sum::<usize>()
            + path.map_or(0, |p| p.as_os_str().len())
            + size_of::<Entry>();
        if cost <= CACHE_BYTES {
            while self.entries.len() == CACHE_ENTRIES || cost > CACHE_BYTES - self.bytes {
                let oldest = self.entries.pop_front().expect("occupied cache");
                self.bytes -= oldest.bytes;
            }
            self.entries.push_back(Entry {
                key,
                source: bytes.to_vec(),
                parsed: parsed.clone(),
                path: path.map(Path::to_path_buf),
                used: true,
                bytes: cost,
            });
            self.bytes += cost;
        }
        Ok(parsed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn incompatible_and_inconsistent_records_reparse() {
        for mode in [Mode::Incremental, Mode::Cached] {
            let mut session = Session::new(mode);
            let source = b"Let x be 4 Yield x";
            let compile = |s: &mut Session| {
                s.compile_project(
                    Path::new("main.syl"),
                    source,
                    Profile::P64,
                    Edition::Genesis,
                    &mut Timings::default(),
                    |_| unreachable!("has no imports"),
                )
                .unwrap()
            };
            let expected = format!("{:?}", compile(&mut session));
            assert_eq!(session.stats().parsed, 1);
            assert_eq!(format!("{:?}", compile(&mut session)), expected);
            assert_eq!(session.stats().reused, 1);
            session.entries[0].key.schema += 1;
            assert_eq!(format!("{:?}", compile(&mut session)), expected);
            assert_eq!((session.stats().rejected, session.stats().parsed), (1, 1));
            session.entries[0].key.compiler_version = "outdated compiler";
            assert_eq!(format!("{:?}", compile(&mut session)), expected);
            assert_eq!((session.stats().rejected, session.stats().parsed), (1, 1));
            session.entries[0].source[0] = b'B';
            assert_eq!(format!("{:?}", compile(&mut session)), expected);
            assert_eq!((session.stats().rejected, session.stats().parsed), (1, 1));
            assert_eq!(format!("{:?}", compile(&mut session)), expected);
            assert_eq!(session.stats().reused, 1);
        }
    }

    #[test]
    fn all_modes_reproduce_ir_origins_loader_order_and_first_diagnostic() {
        use std::collections::BTreeMap;
        let main = Path::new("project/main.syl");
        let baseline =
            b"Import \"math.syl\" as m\nImport \"other.syl\" as o\nYield m::twice(3) + o::value()";
        let math = "Export Function twice(x: Int) returns Int Return helper(x) End function\n\
                    Function helper(x: Int) returns Int Return x * 2 End function";
        let other = "Export Function value() returns Int Return nested() End function\n\
                     Function nested() returns Int Return 4 End function";
        let broken = "Export Function twice(x: Int) returns Int Return false End function\n\
                      Function helper(x: Int) returns Int Return x End function";
        let also_broken = "Export Function value() returns Int Return true End function";
        type Case<'a> = (&'a [u8], Edition, Profile, Option<&'a str>, &'a str);
        let cases: &[Case<'_>] = &[
            (
                baseline,
                Edition::Evolution,
                Profile::P64,
                Some(math),
                other,
            ),
            (
                baseline,
                Edition::Evolution,
                Profile::P64,
                Some(math),
                other,
            ),
            (
                baseline,
                Edition::Evolution,
                Profile::P64,
                Some(broken),
                also_broken,
            ),
            (baseline, Edition::Evolution, Profile::P64, None, other),
            (
                baseline,
                Edition::Evolution,
                Profile::P32,
                Some(math),
                other,
            ),
            (
                b"Yield 2147483648",
                Edition::Genesis,
                Profile::P32,
                Some(math),
                other,
            ),
            (
                b"Yield 2147483648",
                Edition::Genesis,
                Profile::P64,
                Some(math),
                other,
            ),
            (baseline, Edition::Genesis, Profile::P64, Some(math), other),
            (
                baseline,
                Edition::Evolution,
                Profile::P64,
                Some(math),
                other,
            ),
        ];
        let mut sessions =
            [Mode::Full, Mode::Incremental, Mode::Cached, Mode::Parallel].map(Session::new);
        let observe = |result: std::result::Result<Program, ProjectError>| match result {
            Ok(program) => (0, format!("{program:?}")),
            Err(error) => (1, error.render().to_owned()),
        };
        for (n, &(bytes, edition, profile, math, other)) in cases.iter().enumerate() {
            let mut sources = BTreeMap::from([("other.syl", other)]);
            if let Some(math) = math {
                sources.insert("math.syl", math);
            }
            let load = |name: &str| {
                sources
                    .get(name)
                    .map(|s| s.as_bytes().to_vec())
                    .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "removed dependency"))
            };
            let mut visits = Vec::new();
            let expected = observe(crate::compile_project(
                main,
                bytes,
                profile,
                edition,
                &mut Timings::default(),
                |name| {
                    visits.push(name.to_owned());
                    load(name)
                },
            ));
            for session in &mut sessions {
                let mut adaptive_visits = Vec::new();
                let actual = observe(session.compile_project(
                    main,
                    bytes,
                    profile,
                    edition,
                    &mut Timings::default(),
                    |name| {
                        adaptive_visits.push(name.to_owned());
                        load(name)
                    },
                ));
                assert_eq!(actual, expected, "case {n}, mode {:?}", session.mode);
                assert_eq!(adaptive_visits, visits);
                #[cfg(not(target_arch = "wasm32"))]
                if n == 0 && session.parallel() {
                    assert!(session.stats().workers >= 2);
                }
                if n == 1 && matches!(session.mode, Mode::Incremental | Mode::Cached) {
                    assert_eq!((session.stats().parsed, session.stats().reused), (0, 3));
                }
            }
        }
    }

    #[test]
    fn content_cache_limits_and_reuses_across_entry_names() {
        let mut session = Session::new(Mode::Cached);
        let path = Path::new("main.syl");
        let check = |session: &mut Session, name: &Path, bytes: &[u8]| {
            session
                .compile_project(
                    name,
                    bytes,
                    Profile::P64,
                    Edition::Genesis,
                    &mut Timings::default(),
                    |_| unreachable!("has no imports"),
                )
                .unwrap()
        };
        for i in 0..=CACHE_ENTRIES {
            check(&mut session, path, format!("Yield {i}").as_bytes());
        }
        assert_eq!(session.entries.len(), CACHE_ENTRIES);
        assert!(session.bytes <= CACHE_BYTES);
        check(
            &mut session,
            Path::new("relocated.syl"),
            format!("Yield {CACHE_ENTRIES}").as_bytes(),
        );
        assert_eq!(session.stats().reused, 1);
        check(&mut session, path, b"Yield 0");
        assert_eq!(session.stats().parsed, 1);
    }

    #[test]
    fn oversized_inputs_retain_ordinary_limit_diagnostics() {
        let source = vec![b' '; crate::source::MAX_BYTES + 1];
        let file = Path::new("large.syl");
        let check = |mode| {
            let mut session = Session::new(mode);
            let error = session
                .compile_project(
                    file,
                    &source,
                    Profile::P64,
                    Edition::Genesis,
                    &mut Timings::default(),
                    |_| unreachable!("no imports"),
                )
                .unwrap_err();
            assert_eq!(session.stats().parsed, 1);
            assert_eq!(session.stats().reused, 0);
            assert!(session.entries.is_empty());
            assert_eq!(error.diagnostic.code, "C001");
            error.render().to_owned()
        };
        let expected = check(Mode::Full);
        for mode in [Mode::Incremental, Mode::Cached, Mode::Parallel] {
            assert_eq!(check(mode), expected);
        }
    }
}
