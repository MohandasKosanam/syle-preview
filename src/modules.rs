//! Portable module discovery. The caller owns physical containment and file identity.
use crate::adaptive::{ParsedSource, Session};
use crate::ir::{FileCapability, Import, MAX_FILE_CAPABILITIES, Module, Profile};
use crate::package::{Plan, Policy};
use crate::source::{Diagnostic, ProjectError, Span};
use crate::{Edition, Timings, lexer, parser, resolve};
use std::borrow::Cow;
use std::path::{Path, PathBuf};

pub(crate) const MAX_IMPORTS: usize = 32;
pub(crate) const MAX_DEPTH: usize = 16;
pub(crate) const MAX_PROJECT_BYTES: usize = 8 * 1024 * 1024;

pub(crate) fn portable_path(name: &str) -> bool {
    let Some(stems) = name.strip_suffix(".syl") else {
        return false;
    };
    name.len() <= 1024
        && name.split('/').all(|part| part.len() <= 255)
        && stems.split('/').all(|part| {
            if part.is_empty()
                || !part
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-'))
            {
                return false;
            }
            let upper = part.to_ascii_uppercase();
            let numbered_device = upper.len() == 4
                && matches!(&upper[..3], "COM" | "LPT")
                && upper.as_bytes()[3].is_ascii_digit();
            !(numbered_device || matches!(upper.as_str(), "CON" | "PRN" | "AUX" | "NUL"))
        })
}

pub struct Source<'a> {
    pub file: PathBuf,
    pub bytes: Cow<'a, [u8]>,
}
impl Source<'_> {
    pub fn error(&self, diagnostic: Diagnostic) -> ProjectError {
        // The lexer rejects oversized inputs at byte zero. Bound even the
        // diagnostic line index when a virtual caller supplies a larger slice.
        let end = self.bytes.len().min(crate::source::MAX_BYTES);
        ProjectError::new(diagnostic, &self.file, &self.bytes[..end])
    }
}

#[derive(Default)]
pub struct Graph<'a> {
    pub sources: Vec<Source<'a>>,
    pub units: Vec<parser::Unit>,
    pub modules: Vec<Module>,
    pub literals: Vec<String>,
    pub file_capabilities: Vec<FileCapability>,
    pub editor: Option<crate::editor::SourceIndex>,
    pub(crate) package: Option<Policy>,
    total_bytes: usize,
    // None marks a source on the active DFS path. Cache the longest remaining
    // path so reaching a completed diamond arm at a greater depth is checked.
    heights: Vec<Option<usize>>,
    active: Vec<usize>,
}

type Loader<'a> = dyn FnMut(&str) -> std::io::Result<Vec<u8>> + 'a;

#[derive(Default)]
pub(crate) struct ReadOptions<'a> {
    pub observe: Option<usize>,
    pub adaptive: Option<(&'a mut Session, Profile)>,
}

impl<'a> Graph<'a> {
    pub fn read(
        entry: &Path,
        bytes: &'a [u8],
        edition: Edition,
        timers: &mut Timings,
        mut load: Option<&mut Loader<'_>>,
        mut options: ReadOptions<'_>,
    ) -> Result<Self, ProjectError> {
        let mut graph = Self {
            editor: options.observe.map(crate::editor::SourceIndex::new),
            ..Self::default()
        };
        let name = entry
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("<entry>");
        graph.add(
            name.to_owned(),
            Source {
                file: entry.to_owned(),
                bytes: Cow::Borrowed(bytes),
            },
            edition,
            timers,
            &mut options.adaptive,
        )?;
        graph.visit(0, timers, &mut load, &mut options.adaptive, None)?;
        Ok(graph)
    }

    pub(crate) fn read_locked(
        root: &Path,
        plan: &'a Plan,
        bytes: &'a [u8],
        timers: &mut Timings,
        load: &mut Loader<'_>,
        mut adaptive: Option<(&mut Session, Profile)>,
    ) -> Result<Self, ProjectError> {
        let mut graph = Self {
            package: Some(plan.policy().clone()),
            ..Self::default()
        };
        let name = plan.entry();
        let source = Source {
            file: root.join(plan.physical(name)),
            bytes: Cow::Borrowed(bytes),
        };
        if !plan.policy().valid_source(name) || plan.policy().owner(name).is_some() {
            return Err(source.error(Diagnostic::new(
                "K006",
                "packages",
                Span::default(),
                "invalid project entry identity",
            )));
        }
        graph.add(
            name.to_owned(),
            source,
            Edition::Evolution,
            timers,
            &mut adaptive,
        )?;
        graph.visit(
            0,
            timers,
            &mut Some(load),
            &mut adaptive,
            Some((root, plan)),
        )?;
        Ok(graph)
    }

    fn add(
        &mut self,
        name: String,
        source: Source<'a>,
        edition: Edition,
        timers: &mut Timings,
        adaptive: &mut Option<(&mut Session, Profile)>,
    ) -> Result<usize, ProjectError> {
        let id = self.modules.len();
        let mut run = || {
            let start = Timings::start();
            let (tokens, literals) = lexer::lex(&source.bytes, edition)?;
            timers.record("lex", start);
            let start = Timings::start();
            let unit = if let Some(index) = self.editor.as_mut().filter(|index| index.observes(id))
            {
                let unit = parser::parse_with_observations(
                    &source.bytes,
                    &tokens,
                    edition,
                    id == 0,
                    None,
                    Some(index),
                )?;
                index.unit(&unit);
                unit
            } else {
                parser::parse(&source.bytes, &tokens, edition, id == 0)?
            };
            timers.record("parse", start);
            Ok(ParsedSource { unit, literals })
        };
        let ParsedSource { unit, mut literals } =
            if let Some((session, profile)) = adaptive.as_mut() {
                session.parse(&source.file, &source.bytes, edition, *profile, id == 0, run)
            } else {
                run()
            }
            .map_err(|error| source.error(error))?;
        if let Some(policy) = &self.package {
            let owner = policy.owner(&name).unwrap_or("project");
            if let Some(claim) = unit.file_claims.first() {
                return Err(source.error(Diagnostic::new(
                    "K007",
                    "packages",
                    claim.name,
                    format!("{owner} cannot declare file capabilities in package mode"),
                )));
            }
            if let Some(function) = unit.functions.iter().find(|f| f.external.is_some()) {
                return Err(source.error(Diagnostic::new(
                    "K007",
                    "packages",
                    function.name,
                    format!("{owner} cannot declare foreign functions in package mode"),
                )));
            }
        }
        resolve::declare(&source.bytes, unit.imports.iter().map(|i| i.alias))
            .map_err(|e| source.error(e))?;
        let first_capability = self.file_capabilities.len();
        if let Some(claim) = unit
            .file_claims
            .get(MAX_FILE_CAPABILITIES - first_capability)
        {
            return Err(source.error(Diagnostic::new(
                "C001",
                "resources",
                claim.name,
                "a project supports at most 16 file capability declarations",
            )));
        }
        self.file_capabilities
            .extend(unit.file_claims.iter().map(|claim| {
                let span = claim.name;
                let name = std::str::from_utf8(&source.bytes[span.start..span.end])
                    .expect("parser validated capability name");
                FileCapability {
                    module: id,
                    name: name.to_owned(),
                    declaration: span,
                    mode: claim.mode,
                }
            }));
        let functions = self.modules.last().map_or(0, |m| m.functions.end);
        let records = self.modules.last().map_or(0, |m| m.records.end);
        let first_literal = self.literals.len();
        self.literals
            .extend(literals.drain(unit.metadata_literals..));
        self.modules.push(Module {
            source: name,
            source_len: source.bytes.len(),
            imports: Vec::new(),
            functions: functions
                ..functions
                    + unit.functions.len()
                    + unit
                        .functions
                        .iter()
                        .filter(|f| f.generic.is_some())
                        .count(),
            records: records..records + unit.records.len(),
            literals: first_literal..self.literals.len(),
            file_capabilities: first_capability..self.file_capabilities.len(),
        });
        self.total_bytes += source.bytes.len();
        self.sources.push(source);
        self.units.push(unit);
        self.heights.push(None);
        Ok(id)
    }

    fn failure(
        &self,
        id: usize,
        span: Span,
        code: &'static str,
        message: impl Into<String>,
    ) -> ProjectError {
        self.sources[id].error(Diagnostic::new(code, "imports", span, message))
    }

    fn path(&self, id: usize, span: Span) -> Result<String, ProjectError> {
        // Inspect original bytes. Text escapes cannot spell path separators.
        let raw = &self.sources[id].bytes[span.start + 1..span.end - 1];
        let path = std::str::from_utf8(raw).expect("lexer validated text");
        if let Some(policy) = &self.package {
            let target = policy
                .resolve_import(&self.modules[id].source, path)
                .map_err(|e| self.failure(id, span, e.code, e.message))?;
            if !policy.allows_edge(&self.modules[id].source, &target) {
                return Err(self.failure(id, span, "K006", "invalid package import identity"));
            }
            return Ok(target);
        }
        let name = match self.modules[id].source.rsplit_once('/') {
            Some((directory, _)) => format!("{directory}/{path}"),
            None => path.to_owned(),
        };
        if !portable_path(&name) {
            return Err(self.failure(
                id,
                span,
                "M001",
                "expected a portable downward relative .syl path",
            ));
        }
        Ok(name)
    }

    fn visit(
        &mut self,
        id: usize,
        timers: &mut Timings,
        load: &mut Option<&mut Loader<'_>>,
        adaptive: &mut Option<(&mut Session, Profile)>,
        package: Option<(&Path, &'a Plan)>,
    ) -> Result<(), ProjectError> {
        self.active.push(id);
        let mut height = 0;
        for import in std::mem::take(&mut self.units[id].imports) {
            let path = import.path;
            let Some(read) = load.as_mut() else {
                return Err(self.failure(
                    id,
                    path,
                    "M002",
                    "imports require a project source loader",
                ));
            };
            let name = self.path(id, path)?;
            let target = if let Some(target) = self.modules.iter().position(|m| m.source == name) {
                if let Some(first) = self.modules[id].imports.iter().find(|i| i.target == target) {
                    return Err(self.sources[id].error(
                        Diagnostic::new("G009", "imports", path, "duplicate direct import")
                            .related(first.path, "first import"),
                    ));
                }
                if self.heights[target].is_none() {
                    let chain = self
                        .active
                        .iter()
                        .chain(std::iter::once(&target))
                        .map(|&n| self.modules[n].source.as_str())
                        .collect::<Vec<_>>()
                        .join(" -> ");
                    return Err(self.failure(id, path, "M003", format!("import cycle: {chain}")));
                }
                target
            } else {
                if self.modules.len() > MAX_IMPORTS {
                    return Err(self.failure(id, path, "C001", "more than 32 imported sources"));
                }
                if self.active.len() > MAX_DEPTH {
                    return Err(self.failure(id, path, "C001", "dependency path exceeds 16 edges"));
                }
                let read_local = |read: &mut &mut Loader<'_>| {
                    read(&name).map(Cow::Owned).map_err(|e| {
                        self.failure(id, path, "M002", format!("cannot load {name}: {e}"))
                    })
                };
                let (file, bytes) = if let Some((root, plan)) = package {
                    let bytes = if plan.policy().owner(&name).is_some() {
                        Cow::Borrowed(plan.member(&name).ok_or_else(|| {
                            self.failure(id, path, "K006", format!("unlisted member {name}"))
                        })?)
                    } else {
                        read_local(read)?
                    };
                    (root.join(plan.physical(&name)), bytes)
                } else {
                    let file = self.sources[0]
                        .file
                        .parent()
                        .unwrap_or(Path::new(""))
                        .join(&name);
                    (file, read_local(read)?)
                };
                if bytes.len() > MAX_PROJECT_BYTES - self.total_bytes {
                    return Err(self.failure(id, path, "C001", "project exceeds 8 MiB of source"));
                }
                let target = self.add(
                    name,
                    Source { file, bytes },
                    Edition::Evolution,
                    timers,
                    adaptive,
                )?;
                self.visit(target, timers, load, adaptive, package)
                    .map_err(|e| {
                        if e.diagnostic.code == "M003" {
                            let parent = &self.sources[id];
                            e.with_location(&parent.file, &parent.bytes, path, "imported here")
                        } else {
                            e
                        }
                    })?;
                target
            };
            let tail = self.heights[target].expect("completed dependency");
            if self.active.len() + tail > MAX_DEPTH {
                return Err(self.failure(id, path, "C001", "dependency path exceeds 16 edges"));
            }
            height = height.max(1 + tail);
            let alias =
                std::str::from_utf8(&self.sources[id].bytes[import.alias.start..import.alias.end])
                    .expect("ASCII alias")
                    .to_owned();
            if let Some(index) = self.editor.as_mut().filter(|index| index.observes(id)) {
                index.reference(
                    path,
                    target,
                    Span::default(),
                    crate::editor::TokenKind::String,
                );
            }
            self.modules[id].imports.push(Import {
                alias,
                target,
                path,
                alias_span: import.alias,
            });
        }
        self.active.pop();
        self.heights[id] = Some(height);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{compile_edition, compile_project, ir::Profile};

    #[test]
    fn path_component_and_total_limits() {
        let last = format!("{}.syl", "x".repeat(251));
        let path = format!(
            "a/{}/{}/{}/{}",
            "a".repeat(255),
            "b".repeat(255),
            "c".repeat(254),
            last
        );
        assert_eq!(path.len(), 1024);
        assert!(portable_path(&path));
        assert!(!portable_path(&format!("a{path}")));
        assert!(!portable_path(&format!("x{last}")));
        assert!(portable_path("dir-1/com10/_x.syl"));
        for path in [
            "",
            ".syl",
            "a//x.syl",
            "AUX/x.syl",
            "lPt0.syl",
            "file.SYL",
            "a.b.syl",
            "é.syl",
        ] {
            assert!(!portable_path(path), "{path}");
        }
    }

    #[test]
    fn virtual_diamond_reads_once_and_discards_path_literals() {
        let entry = br#"Import "a.syl" as Import Import "dir/b.syl" as as
            Yield Import::Export() + as :: Export()"#;
        let mut reads = Vec::new();
        let program = compile_project(Path::new("main.syl"), entry, Profile::P32, Edition::Evolution,
            &mut Timings::default(), |name| {
                reads.push(name.to_owned());
                Ok(match name {
                    "a.syl" => br#"Import "dir/common.syl" as c Export Function Export() returns Int Return c::f() End function"#.to_vec(),
                    "dir/b.syl" => br#"Import "common.syl" as c Export Function Export() returns Int Return c::f() End function"#.to_vec(),
                    "dir/common.syl" => br#"Export Function f() returns Int Display "only" Return 1 End function"#.to_vec(),
                    _ => panic!("unexpected load"),
                })
            }).unwrap();
        assert_eq!(reads, ["a.syl", "dir/common.syl", "dir/b.syl"]);
        assert_eq!(program.literals(), ["only"]);
        assert_eq!(
            compile_edition(
                entry,
                Profile::P32,
                Edition::Evolution,
                &mut Timings::default()
            )
            .unwrap_err()
            .code,
            "M002"
        );
    }

    #[test]
    fn depth_counts_the_tail_of_a_cached_dependency() {
        for (last, expected) in [(14, None), (15, Some("C001"))] {
            let result = compile_project(
                Path::new("main.syl"),
                br#"Import "tail.syl" as t Import "1.syl" as chain Yield 0"#,
                Profile::P64,
                Edition::Evolution,
                &mut Timings::default(),
                |name| {
                    let next = match name {
                        "end.syl" => return Ok(Vec::new()),
                        "tail.syl" => "end.syl".to_owned(),
                        other => {
                            let n = other
                                .strip_suffix(".syl")
                                .unwrap()
                                .parse::<usize>()
                                .unwrap();
                            if n == last {
                                "tail.syl".to_owned()
                            } else {
                                format!("{}.syl", n + 1)
                            }
                        }
                    };
                    Ok(format!("Import \"{next}\" as next").into_bytes())
                },
            );
            assert_eq!(result.err().map(|e| e.diagnostic.code), expected);
        }
    }
}
