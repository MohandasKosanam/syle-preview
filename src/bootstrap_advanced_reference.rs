//! Source-to-IR differential evidence for the SYL-040 profile.
use super::{compare, compare_artifacts, kind_id};
use crate::{
    Edition, Timings,
    bootstrap_scanner_wire::{decode_advanced_for_observation, decode_successor_for_observation},
    compile_project,
    ir::{Profile, Program},
    lexer::{Kind, Token},
    source::{Diagnostic, Span},
};
use std::{
    collections::{BTreeMap, BTreeSet},
    env, fs,
    path::Path,
    time::Instant,
};

use crate::test_observer as observer;
use observer::{ByteFile, ByteFiles, observe_resources_with_files_bounded, resources::Resources};

#[path = "../tests/support/advanced_corpus.rs"]
mod corpus;

#[path = "bootstrap_composition_reference.rs"]
mod composition;

const FUEL: usize = 1_200_000_000;
const TARGETS: [(u8, Profile); 2] = [(32, Profile::P32), (64, Profile::P64)];

fn advanced_kind(token: Token, source: &[u8], following: Option<Kind>) -> u8 {
    match token.kind {
        Kind::MinusWord => 91,
        Kind::Times => 92,
        Kind::Divided => 93,
        Kind::Modulo => 94,
        Kind::Equals => 95,
        kind if kind.identifier() => match &source[token.span.start..token.span.end] {
            b"is" => 96,
            b"equal" => 97,
            b"greater" => 98,
            b"less" => 99,
            b"than" => 100,
            b"least" => 101,
            b"most" => 102,
            b"Compute" => 103,
            b"compute" => 104,
            b"the" => 105,
            b"result" => 106,
            b"current" => 107,
            b"element" => 108,
            b"index" => 109,
            b"Increase" | b"Decrease" if following == Some(Kind::Assign) => 1,
            _ => kind_id(token, source),
        },
        _ => kind_id(token, source),
    }
}

struct Stage<'a> {
    program: &'a Program,
    output: &'static str,
}

impl Stage<'_> {
    fn run(&self, input: &[(&str, &[u8])]) -> Result<Vec<u8>, String> {
        self.run_bounded(input, FUEL)
    }

    fn run_bounded(&self, input: &[(&str, &[u8])], fuel: usize) -> Result<Vec<u8>, String> {
        let mut files = ByteFiles::new();
        for &(port, bytes) in input {
            assert!(
                files
                    .insert(port.to_owned(), ByteFile::Input(bytes.to_vec()))
                    .is_none()
            );
        }
        files.insert(self.output.to_owned(), ByteFile::Output(Vec::new()));
        let mut stdout = Vec::new();
        let mut resources = Resources::default();
        resources.discard_trace = fuel > FUEL;
        let result = observe_resources_with_files_bounded(
            self.program,
            &mut &[][..],
            &mut stdout,
            &mut resources,
            &mut files,
            fuel,
        );
        let Some(ByteFile::Output(bytes)) = files.remove(self.output) else {
            panic!("missing observer output grant");
        };
        if result == "0" {
            assert!(stdout.is_empty());
            assert!(!bytes.is_empty());
            return Ok(bytes);
        }
        assert_eq!(result, "1", "{stdout:?}");
        // Failed stages may leave fragments. Pass only the diagnostic to the caller.
        Err(String::from_utf8(stdout).unwrap())
    }
}

fn observe(program: &Program) -> (String, Vec<u8>, Vec<(char, i128)>) {
    let mut heap = Resources::default();
    let mut stdout = Vec::new();
    let result = observer::observe_resources(program, &mut &[][..], &mut stdout, &mut heap);
    (result, stdout, heap.events)
}

fn pack(units: &[(&str, Vec<u8>)]) -> Vec<u8> {
    let mut result = b"SYMS\x05".to_vec();
    result.push(u8::try_from(units.len()).unwrap());
    for (name, bytes) in units {
        result.extend(u16::try_from(name.len()).unwrap().to_le_bytes());
        result.extend(u32::try_from(bytes.len()).unwrap().to_le_bytes());
        result.extend(name.as_bytes());
        result.extend(bytes);
    }
    result
}

struct Frontend<'a> {
    scan: Stage<'a>,
    parse: Stage<'a>,
    analyze: Stage<'a>,
    lower: Stage<'a>,
}

impl Frontend<'_> {
    fn compile(
        &self,
        id: &str,
        units: &[(&str, Vec<u8>)],
        width: u8,
        valid: bool,
    ) -> Result<Vec<u8>, (bool, String)> {
        self.compile_with(id, units, width, valid, advanced_kind)
            .map_err(|(stage, report)| (stage == "analyze", report))
    }

    fn compile_with(
        &self,
        id: &str,
        units: &[(&str, Vec<u8>)],
        width: u8,
        valid: bool,
        map_kind: fn(Token, &[u8], Option<Kind>) -> u8,
    ) -> Result<Vec<u8>, (&'static str, String)> {
        let mut parsed = b"SYMP\x05".to_vec();
        parsed.push(u8::try_from(units.len()).unwrap());
        for (i, (_, bytes)) in units.iter().enumerate() {
            let tape = self
                .scan
                .run(&[("entry::source", bytes)])
                .map_err(|s| ("scan", s))?;
            let ast = self
                .parse
                .run(&[("entry::tokens", &tape)])
                .map_err(|s| ("parse", s))?;
            if valid {
                compare_artifacts(id, bytes, i == 0, &tape, &ast, true, map_kind);
            }
            parsed.extend(u32::try_from(ast.len()).unwrap().to_le_bytes());
            parsed.extend(&ast);
        }
        let source = pack(units);
        let resolved = self
            .analyze
            .run(&[
                ("graph.syl::source", &source),
                ("graph.syl::parsed", &parsed),
                ("entry::target", &[width]),
            ])
            .map_err(|s| ("analyze", s))?;
        Ok(self
            .lower
            .run(&[("entry::source", &source), ("entry::resolved", &resolved)])
            .unwrap_or_else(|e| panic!("{id} lower rejected: {e}")))
    }
}

fn store_evidence(root: &Path, filename: &str, bytes: &[u8]) {
    use std::io::Write;
    assert!(root.is_absolute());
    fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(root.join(filename))
        .unwrap()
        .write_all(bytes)
        .unwrap();
}

#[test]
fn export_advanced_native_corpus() {
    let Some(root) = env::var_os("SYLE_ADVANCED_EXPORT_CORPUS") else {
        return;
    };
    let root = Path::new(&root);
    assert!(root.is_absolute());
    assert!(fs::read_dir(root).unwrap().next().is_none());
    let cases = corpus::cases();
    assert_eq!(cases.len(), 105);
    let mut ledger = String::new();
    for (width, _) in TARGETS {
        for case in &cases {
            use std::fmt::Write;
            let id = format!("{}-p{width}", case.id);
            let code = case.diagnostic.unwrap_or("OK");
            writeln!(ledger, "{id}\t{width}\t{code}").unwrap();
            store_evidence(root, &format!("{id}.syms"), &pack(&case.units));
        }
    }
    store_evidence(root, "cases.tsv", ledger.as_bytes());
}

fn compare_native_diagnostic(id: &str, report: &str, diagnostic: &Diagnostic) {
    let mut lines = report.split_inclusive('\n');
    let stage = match diagnostic.phase {
        "lexer" => "scan\n",
        "parser" => "parse\n",
        "resolution" | "typing" | "borrowing" | "ownership" => "analyze\n",
        phase => panic!("{id} unexpected production diagnostic phase {phase}"),
    };
    assert_eq!(lines.next(), Some(stage), "{id} stage: {report:?}");
    let line = lines.next().unwrap().strip_suffix('\n').unwrap();
    assert_eq!(lines.next(), Some("1\n"), "{id} stage result");
    assert!(lines.next().is_none(), "{id} extra stage output");
    let mut words = line.split(' ');
    assert_eq!(words.next(), Some("ERROR"), "{id}: {line}");
    assert_eq!(words.next(), Some(diagnostic.code), "{id}: {line}");
    let mut numbers = words.map(|word| word.parse::<usize>().unwrap());
    if stage == "analyze\n" {
        // The fixed diagnostic corpus has only entry-unit failures.
        assert_eq!(numbers.next(), Some(0), "{id} diagnostic unit");
    }
    let mut span = || Span::new(numbers.next().unwrap(), numbers.next().unwrap());
    assert_eq!(span(), diagnostic.span, "{id} primary span");
    let related = span();
    if let Some((expected, _)) = diagnostic.related {
        assert_eq!(related, expected, "{id} related span");
    }
    if stage == "analyze\n" {
        assert!(
            matches!(numbers.next(), None | Some(0)),
            "{id} related unit"
        );
    }
    assert!(numbers.next().is_none(), "{id} extra diagnostic fields");
}

#[test]
fn advanced_native_matches_production() {
    let Some(root) = env::var_os("SYLE_ADVANCED_NATIVE_RECEIPTS") else {
        return;
    };
    let root = Path::new(&root);
    assert!(root.is_absolute());
    let cases = corpus::cases();
    assert_eq!(cases.len(), 105);
    let mut expected = BTreeMap::new();
    for (width, _) in TARGETS {
        for case in &cases {
            let id = format!("{}-p{width}", case.id);
            assert!(expected.insert(id, (width, Some(case))).is_none());
        }
        for case in ["scan", "parse", "analyze", "lower", "single", "aggregate"] {
            assert!(
                expected
                    .insert(format!("{case}-p{width}"), (width, None))
                    .is_none()
            );
        }
    }

    let mut cached_units = BTreeMap::new();
    for file in fs::read_dir(root).unwrap() {
        let path = file.unwrap().path();
        if path.extension().is_some_and(|ext| ext == "syl")
            && path
                .file_stem()
                .unwrap()
                .to_string_lossy()
                .starts_with("unit-")
        {
            assert!(
                cached_units
                    .insert(fs::read(&path).unwrap(), path)
                    .is_none()
            );
        }
    }
    let mut compared_units = BTreeSet::new();
    let ledger = fs::read_to_string(root.join("cases.tsv")).unwrap();
    let mut successes = 0;
    let mut rejections = 0;
    for row in ledger.lines() {
        let fields: Vec<_> = row.split('\t').collect();
        let &[id, width, disposition] = fields.as_slice() else {
            panic!("invalid native replay case: {row:?}");
        };
        let (size, fixture) = expected
            .remove(id)
            .unwrap_or_else(|| panic!("unexpected case {id}"));
        assert_eq!(width.parse::<u8>().unwrap(), size, "{id} target width");
        let source_pack = fs::read(root.join(format!("{id}.syms"))).unwrap();
        let expected_code = fixture.and_then(|case| case.diagnostic);
        assert_eq!(
            disposition,
            expected_code.unwrap_or("OK"),
            "{id} disposition"
        );
        if let Some(case) = fixture {
            assert_eq!(source_pack, pack(&case.units), "{id} source snapshot");
        }

        let (entry, units) = super::sources(&source_pack);
        let profile = TARGETS.into_iter().find(|&(w, _)| w == size).unwrap().1;
        let reference = compile_project(
            Path::new(entry),
            units[entry],
            profile,
            Edition::Evolution,
            &mut Timings::default(),
            |name| {
                units
                    .get(name)
                    .map(|bytes| bytes.to_vec())
                    .ok_or_else(|| std::io::ErrorKind::NotFound.into())
            },
        );
        let ir = root.join(format!("{id}.sygi"));
        let diagnostic = root.join(format!("{id}.diag"));
        if let Some(code) = expected_code {
            let reference = reference.expect_err(id);
            assert_eq!(reference.diagnostic.code, code, "{id} production code");
            assert_eq!(reference.source, Path::new(entry), "{id} production unit");
            compare_native_diagnostic(
                id,
                &fs::read_to_string(diagnostic).unwrap(),
                &reference.diagnostic,
            );
            assert!(
                !ir.try_exists().unwrap(),
                "{id} produced IR after rejection"
            );
            rejections += 1;
            continue;
        }

        assert!(
            !diagnostic.try_exists().unwrap(),
            "{id} unexpected diagnostic"
        );
        let frame = fs::read(ir).unwrap();
        let native =
            decode_advanced_for_observation(&frame).unwrap_or_else(|e| panic!("{id}: {e}"));
        compare(
            id,
            &native,
            &reference.unwrap_or_else(|e| panic!("{id}: {e}")),
        );
        for (name, source) in units {
            let path = cached_units
                .get(source)
                .unwrap_or_else(|| panic!("{id} missing cache for {name}"));
            let is_entry = name == entry;
            if compared_units.insert((path, is_entry)) {
                let tape = fs::read(path.with_extension("syet")).unwrap();
                let ast = fs::read(path.with_extension("syep")).unwrap();
                compare_artifacts(
                    &format!("{id}/{name}"),
                    source,
                    is_entry,
                    &tape,
                    &ast,
                    true,
                    advanced_kind,
                );
            }
        }
        successes += 1;
    }
    assert!(
        expected.is_empty(),
        "missing native replay cases: {:?}",
        expected.keys()
    );
    println!(
        "Native replay matched production: {successes} typed projects, {rejections} diagnostics, {} token/parse comparisons",
        compared_units.len()
    );
}

#[test]
fn advanced_evolution_matches_production() {
    let Some(dir) = env::var_os("SYLE_ADVANCED_RECEIPTS") else {
        eprintln!("External observation needs SYLE_ADVANCED_RECEIPTS");
        return;
    };
    let dir = Path::new(&dir);
    let evidence = env::var_os("SYLE_ADVANCED_EVIDENCE");
    let cases = corpus::cases();
    assert!(cases.len() >= 64);
    let mut ledger = String::from(
        "test\twidth\tdisposition\tbytes\tresult\tstdout_hex\tresource_events\tmicros\n",
    );
    for (width, profile) in TARGETS {
        let load = |role: &str| {
            let file = dir.join(format!("{role}-p{width}.sygi"));
            let p = decode_successor_for_observation(&fs::read(file).unwrap()).unwrap();
            assert_eq!(p.profile(), profile);
            p
        };
        let (scan, parse, analyze, lower) =
            (load("scan"), load("parse"), load("analyze"), load("lower"));
        let frontend = Frontend {
            scan: Stage {
                program: &scan,
                output: "entry::tokens",
            },
            parse: Stage {
                program: &parse,
                output: "entry::parsed",
            },
            analyze: Stage {
                program: &analyze,
                output: "entry::resolved",
            },
            lower: Stage {
                program: &lower,
                output: "entry::ir",
            },
        };
        for case in &cases {
            let start = Instant::now();
            let id = case.id.as_str();
            let units = &case.units;
            let (entry, source) = &units[0];
            let reference = compile_project(
                Path::new(entry),
                source,
                profile,
                Edition::Evolution,
                &mut Timings::default(),
                |name| {
                    units
                        .iter()
                        .find(|(key, _)| *key == name)
                        .map(|(_, data)| data.clone())
                        .ok_or_else(|| std::io::ErrorKind::NotFound.into())
                },
            );
            let actual = frontend.compile(id, units, width, case.diagnostic.is_none());
            if let Some(expected) = case.diagnostic {
                let d = reference.unwrap_err().diagnostic;
                assert_eq!(d.code, expected, "{id} production");
                let (semantic, report) = actual.expect_err(id);
                let words: Vec<_> = report.split_whitespace().collect();
                assert_eq!(words[0], "ERROR", "{id}: {report}");
                assert_eq!(words[1], d.code, "{id}: {report}");
                let offset = if semantic { 3 } else { 2 };
                let number = |i: usize| words[i].parse::<usize>().unwrap();
                assert_eq!(
                    (number(offset), number(offset + 1)),
                    (d.span.start, d.span.end),
                    "{id}"
                );
                if let Some((related, _)) = d.related {
                    assert_eq!(
                        (number(offset + 2), number(offset + 3)),
                        (related.start, related.end),
                        "{id}"
                    );
                }
                ledger.push_str(&format!(
                    "{id}\t{width}\tdiagnostic\t0\t{expected}\t\t0\t{}\n",
                    start.elapsed().as_micros()
                ));
            } else {
                let bytes = actual.unwrap_or_else(|e| panic!("{id}: {e:?}"));
                if let Some(root) = evidence.as_ref().filter(|_| id.starts_with("example-")) {
                    store_evidence(Path::new(root), &format!("{id}-p{width}.sygi"), &bytes);
                    store_evidence(
                        Path::new(root),
                        &format!("{id}-p{width}.syms"),
                        &pack(units),
                    );
                }
                let actual =
                    decode_advanced_for_observation(&bytes).unwrap_or_else(|e| panic!("{id}: {e}"));
                let expected = reference.unwrap_or_else(|e| panic!("{id}: {e}"));
                compare(id, &actual, &expected);
                let observation = observe(&actual);
                assert_eq!(observation, observe(&expected), "{id} observation");
                let stdout_hex: String = observation
                    .1
                    .iter()
                    .map(|byte| format!("{byte:02x}"))
                    .collect();
                ledger.push_str(&format!(
                    "{id}\t{width}\tmatched\t{}\t{}\t{}\t{}\t{}\n",
                    bytes.len(),
                    observation.0,
                    stdout_hex,
                    observation.2.len(),
                    start.elapsed().as_micros()
                ));
            }
        }
        for (operator, symbol) in [
            ("is equal to", "=="),
            ("is not equal to", "!="),
            ("is less than", "<"),
            ("is at most", "<="),
            ("is greater than", ">"),
            ("is at least", ">="),
        ] {
            let compile = |op, formula| {
                let source = format!(
                    "Compute {formula} End compute Yield if the result {op} 9 then 1 else 0"
                );
                let units = [("main.syl", source.into_bytes())];
                let bytes = frontend
                    .compile("alias-equivalence", &units, width, true)
                    .unwrap();
                decode_advanced_for_observation(&bytes).unwrap()
            };
            let words = compile(operator, "50 divided by 5 plus 3 times 2 minus 7 modulo 4");
            let symbols = compile(symbol, "50 / 5 + 3 * 2 - 7 % 4");
            assert_eq!(words.instructions(), symbols.instructions(), "{operator}");
            assert_eq!(observe(&words), observe(&symbols), "{operator}");
            ledger.push_str(&format!(
                "alias-{symbol}\t{width}\tcanonical-equivalence\t0\t-\t\t0\t0\n"
            ));
        }
        if env::var_os("SYLE_ADVANCED_SELF_REPLAY").is_some() {
            for role in ["scan", "parse", "analyze", "lower"] {
                let start = Instant::now();
                let id = format!("{role}-p{width}");
                eprintln!("Observing complete compiler project {id}");
                let input = fs::read(dir.join(format!("{id}.syms"))).unwrap();
                let (entry, files) = super::sources(&input);
                let units: Vec<_> = std::iter::once((entry, files[entry].to_vec()))
                    .chain(
                        files
                            .iter()
                            .filter(|(key, _)| **key != entry)
                            .map(|(&key, &bytes)| (key, bytes.to_vec())),
                    )
                    .collect();
                let bytes = frontend
                    .compile(&id, &units, width, true)
                    .unwrap_or_else(|e| panic!("{id} self replay: {e:?}"));
                let next = decode_advanced_for_observation(&bytes).unwrap();
                let prior = load(role);
                compare(&id, &next, &prior);
                if let Some(root) = &evidence {
                    store_evidence(Path::new(root), &format!("{id}.sygi"), &bytes);
                }
                ledger.push_str(&format!(
                    "{id}\t{width}\tmatched-self\t{}\t-\t\t0\t{}\n",
                    bytes.len(),
                    start.elapsed().as_micros()
                ));
            }
        }
    }
    if let Some(path) = env::var_os("SYLE_ADVANCED_RESULTS") {
        fs::write(path, ledger).unwrap();
    }
}
