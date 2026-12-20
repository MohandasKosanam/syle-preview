//! Source-backed comparison for the separate Syle composition profile.
use super::super::{compare, compare_artifacts, frames, sources};
use super::{
    Frontend, Stage, TARGETS, advanced_kind, compare_native_diagnostic, observe, pack,
    store_evidence,
};
use crate::{
    Edition, Timings,
    bootstrap_scanner_wire::{
        decode_advanced_for_observation, decode_composition_for_observation,
        decode_successor_for_observation,
    },
    compile_project,
    ir::{Profile, Program},
    lexer::{Kind, Token},
};
use std::{
    collections::{BTreeMap, BTreeSet},
    env,
    fmt::Write,
    fs,
    path::{Path, PathBuf},
    time::Instant,
};

#[path = "../tests/support/composition_corpus.rs"]
mod corpus;

#[path = "bootstrap_ownership_reference.rs"]
mod ownership;

fn composition_kind(token: Token, bytes: &[u8], following: Option<Kind>) -> u8 {
    match &bytes[token.span.start..token.span.end] {
        b"Count" => 110,
        b"count" => 111,
        b"elements" => 112,
        b"where" | b"Sum" | b"sum" if following == Some(Kind::Assign) => 1,
        b"where" => 113,
        b"Sum" => 114,
        b"sum" => 115,
        _ => advanced_kind(token, bytes, following),
    }
}

fn reference(units: &[(&str, Vec<u8>)], profile: Profile) -> Result<Program, crate::ProjectError> {
    let (entry, source) = &units[0];
    compile_project(
        Path::new(entry),
        source,
        profile,
        Edition::Evolution,
        &mut Timings::default(),
        |name| {
            units
                .iter()
                .find(|(path, _)| *path == name)
                .map(|(_, bytes)| bytes.clone())
                .ok_or_else(|| std::io::ErrorKind::NotFound.into())
        },
    )
}

fn profile_boundary(id: &str) -> Option<(&'static str, &'static str)> {
    // General owned assignment and parameter transfer remain outside this
    // profile. The production frontend checks them under its full rules.
    match id {
        "reject-sum-moved-source" => Some(("analyze", "ERROR B108 0 8 9 65535 65535\n")),
        "reject-count-source-consumption" | "reject-count-move-other-owner-on-back-edge" => {
            Some(("parse", "ERROR B108 16 21 65535 65535\n"))
        }
        _ => None,
    }
}

fn native_disposition(case: &corpus::Case) -> &'static str {
    if profile_boundary(&case.id).is_some() {
        "B108"
    } else {
        case.diagnostic.unwrap_or("OK")
    }
}

#[test]
fn export_composition_native_corpus() {
    let Some(root) = env::var_os("SYLE_COMPOSITION_EXPORT_CORPUS") else {
        return;
    };
    let root = Path::new(&root);
    assert!(root.is_absolute());
    assert!(fs::read_dir(root).unwrap().next().is_none());
    let cases = corpus::cases();
    let mut ledger = String::new();
    for (width, _) in TARGETS {
        for case in &cases {
            let id = format!("{}-p{width}", case.id);
            let code = native_disposition(case);
            writeln!(ledger, "{id}\t{width}\t{code}").unwrap();
            store_evidence(root, &format!("{id}.syms"), &pack(&case.units));
        }
    }
    store_evidence(root, "cases.tsv", ledger.as_bytes());
}

fn unpack(input: &[u8]) -> Vec<(&str, Vec<u8>)> {
    let (entry, files) = sources(input);
    std::iter::once((entry, files[entry].to_vec()))
        .chain(
            files
                .into_iter()
                .filter(|(path, _)| *path != entry)
                .map(|(path, bytes)| (path, bytes.to_vec())),
        )
        .collect()
}

fn captured_units(dir: &Path) -> BTreeMap<Vec<u8>, PathBuf> {
    let mut captured = BTreeMap::new();
    for file in fs::read_dir(dir).unwrap() {
        let file = file.unwrap().path();
        if file.extension().is_some_and(|x| x == "syl")
            && file
                .file_stem()
                .unwrap()
                .to_string_lossy()
                .starts_with("unit-")
        {
            assert!(captured.insert(fs::read(&file).unwrap(), file).is_none());
        }
    }
    captured
}

fn load_compiler(dir: &Path, role: &str, width: u8, profile: Profile) -> Program {
    let id = format!("{role}-p{width}");
    let frame = fs::read(dir.join(format!("{id}.sygi"))).unwrap();
    let actual = decode_advanced_for_observation(&frame).unwrap_or_else(|e| panic!("{id}: {e}"));
    let input = fs::read(dir.join(format!("{id}.syms"))).unwrap();
    let units = unpack(&input);
    let expected = reference(&units, profile).unwrap_or_else(|e| panic!("{id}: {e}"));
    compare(&id, &actual, &expected);
    let captured = captured_units(dir);
    for (i, (name, bytes)) in units.iter().enumerate() {
        let file = &captured[bytes];
        let tape = fs::read(file.with_extension("syet")).unwrap();
        let ast = fs::read(file.with_extension("syep")).unwrap();
        compare_artifacts(
            &format!("{id}/{name}"),
            bytes,
            i == 0,
            &tape,
            &ast,
            true,
            advanced_kind,
        );
    }
    actual
}

const SELF_SOURCES: [&str; 4] = ["scan", "parse", "analyze", "lower"];
const CAPACITY_PROJECTS: [&str; 2] = ["single", "aggregate"];
const APPLICATIONS: [&str; 3] = [
    "example-student-results",
    "example-student-results-conventional",
    "example-inventory-report",
];

fn reference_dir(variable: &str) -> PathBuf {
    let path = PathBuf::from(env::var_os(variable).unwrap_or_else(|| panic!("set {variable}")));
    assert!(path.is_absolute(), "{variable} needs an absolute path");
    path
}

fn receipt_file(root: &Path, id: &str, extension: &str) -> Vec<u8> {
    let path = root.join(format!("{id}.{extension}"));
    fs::read(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

fn compare_unit_bounds(id: &str, bytes: &[u8], tape: &[u8], ast: &[u8]) -> usize {
    let tokens = frames(tape, b"SYET", 5, bytes.len());
    let syntax = frames(ast, b"SYEP", 18, bytes.len());
    assert!((1..=256).contains(&tokens.len()), "{id} frame count");
    assert_eq!(tokens.len(), syntax.len(), "{id} stage partitions");
    let mut count = 0;
    for (index, (&(base, token_rows), &(syntax_base, syntax_rows))) in
        tokens.iter().zip(&syntax).enumerate()
    {
        let end = tokens.get(index + 1).map_or(bytes.len(), |frame| frame.0);
        assert_eq!(base, syntax_base, "{id} frame base");
        assert!(end - base <= 36_855, "{id} frame source bytes");
        let token_rows = token_rows.len() / 5;
        assert!((1..=4096).contains(&token_rows), "{id} token rows");
        assert!(syntax_rows.len() / 18 <= 4000, "{id} syntax rows");
        count += token_rows - 1; // Each frame has one EOF sentinel.
    }
    assert!(count <= 65_536, "{id} unit tokens");
    count
}

#[test]
fn composition_native_matches_production() {
    let Some(root) = env::var_os("SYLE_COMPOSITION_NATIVE_RECEIPTS") else {
        return;
    };
    let root = Path::new(&root);
    assert!(root.is_absolute());
    let predecessor = reference_dir("SYLE_COMPOSITION_NATIVE_PREDECESSOR");
    let semantic_self = reference_dir("SYLE_COMPOSITION_NATIVE_SELF_REFERENCE");
    let semantic_apps = reference_dir("SYLE_COMPOSITION_NATIVE_APP_REFERENCE");
    let capacity = reference_dir("SYLE_COMPOSITION_NATIVE_CAPACITY_REFERENCE");
    let cases = corpus::cases();
    let mut pending = BTreeMap::new();
    for (width, profile) in TARGETS {
        for case in &cases {
            let id = format!("{}-p{width}", case.id);
            assert!(pending.insert(id, (width, profile, Some(case))).is_none());
        }
        for case in SELF_SOURCES.into_iter().chain(CAPACITY_PROJECTS) {
            let id = format!("{case}-p{width}");
            assert!(pending.insert(id, (width, profile, None)).is_none());
        }
    }
    let captured = captured_units(root);
    let mut compared_units = BTreeMap::new();
    let mut outcomes = BTreeMap::new();
    let mut rejections = 0;
    let mut successes = 0;
    let ledger = fs::read_to_string(root.join("cases.tsv")).unwrap();
    assert!(ledger.ends_with('\n'));
    for row in ledger.lines() {
        let fields: Vec<_> = row.split('\t').collect();
        let &[id, width, disposition] = fields.as_slice() else {
            panic!("invalid native replay row: {row:?}");
        };
        let (size, profile, case) = pending
            .remove(id)
            .unwrap_or_else(|| panic!("unexpected or duplicate case {id}"));
        assert_eq!(width.parse::<u8>().unwrap(), size, "{id} width");
        let name = id.strip_suffix(&format!("-p{size}")).unwrap();
        let source_pack = receipt_file(root, id, "syms");
        let units = unpack(&source_pack);
        let expected = reference(&units, profile);
        let diagnostic_path = root.join(format!("{id}.diag"));
        let image_path = root.join(format!("{id}.sygi"));
        assert_eq!(disposition, case.map_or("OK", native_disposition), "{id}");
        if let Some(case) = case {
            assert_eq!(source_pack, pack(&case.units), "{id} source snapshot");
            if let Some(code) = case.diagnostic {
                let error = expected.expect_err(id);
                assert_eq!(error.source, Path::new(units[0].0), "{id} diagnostic unit");
                assert_eq!(error.diagnostic.code, code, "{id} production diagnostic");
                let report = fs::read_to_string(diagnostic_path).unwrap();
                if let Some((stage, body)) = profile_boundary(name) {
                    assert_eq!(report, format!("{stage}\n{body}1\n"), "{id}");
                } else {
                    compare_native_diagnostic(id, &report, &error.diagnostic);
                    if error.diagnostic.related.is_none() {
                        assert!(
                            report.lines().nth(1).unwrap().ends_with(" 65535 65535"),
                            "{id} unexpected related span"
                        );
                    }
                }
                assert!(!image_path.try_exists().unwrap(), "{id} rejected image");
                rejections += 1;
                continue;
            }
        }

        assert!(
            !diagnostic_path.try_exists().unwrap(),
            "{id} unexpected diagnostic"
        );
        let image = receipt_file(root, id, "sygi");
        let actual =
            decode_composition_for_observation(&image).unwrap_or_else(|e| panic!("{id}: {e}"));
        let expected = expected.unwrap_or_else(|e| panic!("{id}: {e}"));
        compare(id, &actual, &expected);
        successes += 1;

        if SELF_SOURCES.contains(&name) {
            assert_eq!(
                source_pack,
                receipt_file(&predecessor, id, "syms"),
                "{id} pinned compiler source"
            );
            let prior_bytes = receipt_file(&predecessor, id, "sygi");
            let prior = decode_advanced_for_observation(&prior_bytes).unwrap();
            compare(id, &actual, &prior);
            assert_eq!(
                image,
                receipt_file(&semantic_self, id, "sygi"),
                "{id} exact earlier compiler self-replay"
            );
        } else {
            let observation = observe(&actual);
            assert_eq!(
                observation,
                observe(&expected),
                "{id} resources and behavior"
            );
            if let Some(&(_, result, stdout)) = corpus::expected_observations()
                .iter()
                .find(|(case, _, _)| *case == name)
            {
                assert_eq!(
                    (observation.0.as_str(), observation.1.as_slice()),
                    (result, stdout),
                    "{id} explicit oracle"
                );
            }
            if corpus::equivalence_pairs()
                .iter()
                .any(|&(a, b)| a == name || b == name)
            {
                outcomes.insert((name, size), (actual.instructions().to_vec(), observation));
            }
            if APPLICATIONS.contains(&name) {
                assert_eq!(
                    source_pack,
                    receipt_file(&semantic_apps, id, "syms"),
                    "{id} pinned application source"
                );
                assert_eq!(
                    image,
                    receipt_file(&semantic_apps, id, "sygi"),
                    "{id} pinned application image"
                );
                assert!(actual.file_capabilities().is_empty(), "{id} file grants");
                assert!(
                    actual.functions().iter().all(|f| f.external.is_none()),
                    "{id} external functions"
                );
            }
            if CAPACITY_PROJECTS.contains(&name) {
                assert_eq!(
                    source_pack,
                    receipt_file(&capacity, id, "syms"),
                    "{id} pinned capacity source"
                );
                let prior_bytes = receipt_file(&capacity, id, "sygi");
                let prior = decode_successor_for_observation(&prior_bytes).unwrap();
                compare(id, &actual, &prior);
                assert_eq!(image.len(), prior_bytes.len(), "{id} capacity image size");
                assert_eq!(
                    units.len(),
                    if name == "single" { 1 } else { 4 },
                    "{id} source units"
                );
                assert!(
                    units
                        .iter()
                        .all(|(_, bytes)| bytes.len() == 2 * 1024 * 1024),
                    "{id} source limit"
                );
            }
        }

        assert!(image.len() <= 16 * 1024 * 1024, "{id} image limit");
        assert!(units.len() <= 33, "{id} source units");
        assert!(
            units.iter().map(|(_, bytes)| bytes.len()).sum::<usize>() <= 8 * 1024 * 1024,
            "{id} project limit"
        );
        for (index, (unit, bytes)) in units.iter().enumerate() {
            assert!(bytes.len() <= 2 * 1024 * 1024, "{id}/{unit} unit limit");
            let path = captured
                .get(bytes)
                .unwrap_or_else(|| panic!("{id} missing cache for {unit}"));
            let entry = index == 0;
            let count = *compared_units.entry((path, entry)).or_insert_with(|| {
                let tape = fs::read(path.with_extension("syet")).unwrap();
                let ast = fs::read(path.with_extension("syep")).unwrap();
                let label = format!("{id}/{unit}");
                let count = compare_unit_bounds(&label, bytes, &tape, &ast);
                compare_artifacts(&label, bytes, entry, &tape, &ast, true, composition_kind);
                count
            });
            if name == "single" {
                assert_eq!(count, 65_536, "{id} exact token limit");
            }
        }
    }
    assert!(
        pending.is_empty(),
        "missing native replay cases: {:?}",
        pending.keys()
    );
    for (width, _) in TARGETS {
        for &(left, right) in corpus::equivalence_pairs() {
            assert_eq!(
                outcomes[&(left, width)],
                outcomes[&(right, width)],
                "P{width} {left} and {right}"
            );
        }
    }
    println!(
        "Fresh Windows x64 P64 compiler replay matched production at both semantic widths: {successes} typed projects, {rejections} diagnostics, {} token/parse comparisons",
        compared_units.len()
    );
}

fn verify_stage_boundary(stage: &Stage<'_>, input: &[(&str, &[u8])]) -> Vec<u8> {
    use crate::test_observer::{
        ByteFile, ByteFiles, observe_resources_with_files_bounded, resources::Resources,
    };
    for (grant, fail, expected) in [
        (None, 0, "R009"),
        (Some(false), 0, "R009"),
        (Some(true), 2, "R006"),
    ] {
        let mut files: ByteFiles = input
            .iter()
            .map(|&(port, bytes)| (port.to_owned(), ByteFile::Input(bytes.to_vec())))
            .collect();
        match grant {
            Some(true) => {
                files.insert(stage.output.to_owned(), ByteFile::Output(Vec::new()));
            }
            Some(false) => {
                files.insert(stage.output.to_owned(), ByteFile::Input(Vec::new()));
            }
            None => {}
        }
        let mut resources = Resources::default();
        resources.fail = fail;
        let mut stdout = Vec::new();
        let result = observe_resources_with_files_bounded(
            stage.program,
            &mut &[][..],
            &mut stdout,
            &mut resources,
            &mut files,
            super::FUEL,
        );
        assert_eq!(
            result, expected,
            "{} grant or allocator outcome",
            stage.output
        );
        assert!(stdout.is_empty());
        assert!(
            !matches!(files.get(stage.output), Some(ByteFile::Output(bytes)) if !bytes.is_empty())
        );
    }
    stage.run(input).unwrap()
}

fn verify_pipeline_boundary(frontend: &Frontend<'_>, width: u8) -> [usize; 4] {
    let source = b"a=[2,3] Yield Sum of the current element for v in a where v>2 End sum";
    let tape = verify_stage_boundary(&frontend.scan, &[("entry::source", source)]);
    let parsed = verify_stage_boundary(&frontend.parse, &[("entry::tokens", &tape)]);
    let sources = pack(&[("main.syl", source.to_vec())]);
    let mut parsed_modules = b"SYMP\x05\x01".to_vec();
    parsed_modules.extend(u32::try_from(parsed.len()).unwrap().to_le_bytes());
    parsed_modules.extend(&parsed);
    let resolved = verify_stage_boundary(
        &frontend.analyze,
        &[
            ("graph.syl::source", &sources),
            ("graph.syl::parsed", &parsed_modules),
            ("entry::target", &[width]),
        ],
    );
    let image = verify_stage_boundary(
        &frontend.lower,
        &[("entry::source", &sources), ("entry::resolved", &resolved)],
    );
    let actual = decode_composition_for_observation(&image).unwrap();
    assert_eq!(observe(&actual).0, "3");
    for mut corrupted in [resolved.clone(), resolved[..resolved.len() - 1].to_vec()] {
        if corrupted.len() == resolved.len() {
            corrupted[4] = 7;
        }
        assert!(
            frontend
                .lower
                .run(&[("entry::source", &sources), ("entry::resolved", &corrupted)])
                .is_err()
        );
    }
    [tape.len(), parsed.len(), resolved.len(), image.len()]
}

#[test]
fn composition_matches_production() {
    let Some(dir) = env::var_os("SYLE_COMPOSITION_RECEIPTS") else {
        return;
    };
    let dir = Path::new(&dir);
    let evidence = env::var_os("SYLE_COMPOSITION_EVIDENCE");
    let cases = corpus::cases();
    assert!(cases.len() >= 64);
    let ids: BTreeSet<_> = cases.iter().map(|case| case.id.as_str()).collect();
    assert_eq!(ids.len(), cases.len());
    assert!(
        corpus::expected_observations()
            .iter()
            .all(|(id, _, _)| ids.contains(id))
    );
    let mut ledger = String::from(
        "test\twidth\tdisposition\tbytes\tresult\tstdout_hex\tresource_events\tmicros\n",
    );
    for (width, profile) in TARGETS {
        let load = |role| load_compiler(dir, role, width, profile);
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
        if env::var_os("SYLE_COMPOSITION_ONLY_SELF").is_none() {
            let sizes = verify_pipeline_boundary(&frontend, width);
            writeln!(
                ledger,
                "stage-boundaries\t{width}\tgrants-and-resources\t{}\tR006,R009\t\t0\t0",
                sizes.iter().sum::<usize>()
            )
            .unwrap();
            let mut equivalents = BTreeMap::new();
            for case in &cases {
                let start = Instant::now();
                let id = case.id.as_str();
                let units = &case.units;
                let expected = reference(units, profile);
                let actual = frontend.compile_with(
                    id,
                    units,
                    width,
                    case.diagnostic.is_none(),
                    composition_kind,
                );
                if let Some(code) = case.diagnostic {
                    let error = expected.expect_err(id);
                    assert_eq!(error.source, Path::new(units[0].0), "{id} diagnostic unit");
                    let d = error.diagnostic;
                    assert_eq!(d.code, code, "{id} production");
                    let (candidate_stage, report) = actual.expect_err(id);
                    let stage = match d.phase {
                        "lexer" => "scan",
                        "parser" => "parse",
                        "resolution" | "typing" | "borrowing" | "ownership" => "analyze",
                        phase => panic!("{id}: unknown phase {phase}"),
                    };
                    if let Some((expected_stage, expected_report)) = profile_boundary(id) {
                        assert_eq!(
                            (candidate_stage, report.as_str()),
                            (expected_stage, expected_report),
                            "{id}"
                        );
                        writeln!(
                            ledger,
                            "{id}\t{width}\tprofile-boundary\t0\tB108/production-{code}\t\t0\t{}",
                            start.elapsed().as_micros()
                        )
                        .unwrap();
                        continue;
                    }
                    assert_eq!(candidate_stage, stage, "{id} phase");
                    compare_native_diagnostic(id, &format!("{stage}\n{report}1\n"), &d);
                    writeln!(
                        ledger,
                        "{id}\t{width}\tdiagnostic\t0\t{code}\t\t0\t{}",
                        start.elapsed().as_micros()
                    )
                    .unwrap();
                    continue;
                }
                let bytes = actual.unwrap_or_else(|e| panic!("{id}: {e:?}"));
                let actual = decode_composition_for_observation(&bytes)
                    .unwrap_or_else(|e| panic!("{id}: {e}"));
                let expected = expected.unwrap_or_else(|e| panic!("{id}: {e}"));
                compare(id, &actual, &expected);
                let observation = observe(&actual);
                assert_eq!(
                    observation,
                    observe(&expected),
                    "{id} resources and behavior"
                );
                if let Some(&(_, result, stdout)) = corpus::expected_observations()
                    .iter()
                    .find(|(case, _, _)| *case == id)
                {
                    assert_eq!(
                        (observation.0.as_str(), observation.1.as_slice()),
                        (result, stdout),
                        "{id} explicit oracle"
                    );
                }
                if corpus::equivalence_pairs()
                    .iter()
                    .any(|&(a, b)| a == id || b == id)
                {
                    equivalents.insert(id, (actual.instructions().to_vec(), observation.clone()));
                }
                if let Some(root) = evidence.as_ref().filter(|_| id.starts_with("example-")) {
                    store_evidence(Path::new(root), &format!("{id}-p{width}.sygi"), &bytes);
                    store_evidence(
                        Path::new(root),
                        &format!("{id}-p{width}.syms"),
                        &pack(units),
                    );
                }
                let mut hex = String::new();
                for byte in &observation.1 {
                    write!(hex, "{byte:02x}").unwrap();
                }
                writeln!(
                    ledger,
                    "{id}\t{width}\tmatched\t{}\t{}\t{hex}\t{}\t{}",
                    bytes.len(),
                    observation.0,
                    observation.2.len(),
                    start.elapsed().as_micros()
                )
                .unwrap();
            }
            for &(left, right) in corpus::equivalence_pairs() {
                assert_eq!(equivalents[left], equivalents[right], "{left} and {right}");
                writeln!(
                    ledger,
                    "{left}={right}\t{width}\tcanonical-equivalence\t0\t-\t\t0\t0"
                )
                .unwrap();
            }
        }
        if env::var_os("SYLE_COMPOSITION_SELF_REPLAY").is_some() {
            for (role, prior) in [
                ("scan", &scan),
                ("parse", &parse),
                ("analyze", &analyze),
                ("lower", &lower),
            ] {
                let start = Instant::now();
                let id = format!("{role}-p{width}");
                eprintln!("Observing complete compiler project {id}");
                let input = fs::read(dir.join(format!("{id}.syms"))).unwrap();
                let bytes = frontend
                    .compile_with(&id, &unpack(&input), width, true, composition_kind)
                    .unwrap_or_else(|e| panic!("{id}: {e:?}"));
                let actual = decode_composition_for_observation(&bytes)
                    .unwrap_or_else(|e| panic!("{id}: {e}"));
                compare(&id, &actual, prior);
                if let Some(root) = &evidence {
                    store_evidence(Path::new(root), &format!("{id}.sygi"), &bytes);
                }
                writeln!(
                    ledger,
                    "{role}\t{width}\tmatched-self\t{}\t-\t\t0\t{}",
                    bytes.len(),
                    start.elapsed().as_micros()
                )
                .unwrap();
            }
        }
    }
    if let Some(path) = env::var_os("SYLE_COMPOSITION_RESULTS") {
        fs::write(path, ledger).unwrap();
    }
}
