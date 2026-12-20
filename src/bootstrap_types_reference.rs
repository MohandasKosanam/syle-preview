//! Source-backed differential verification of the SYL-043 compiler profile.
use super::*;
use crate::{
    bootstrap_scanner_wire::decode_types_for_observation as decode_types,
    ir::{Instruction, Parameter, Ty},
};
use std::panic::{AssertUnwindSafe, catch_unwind};

#[path = "../tests/support/types_corpus.rs"]
mod expanded;

fn load_compiler(dir: &Path, role: &str, width: u8, profile: Profile) -> Program {
    let id = format!("{role}-p{width}");
    let prior = decode(&receipt_file(dir, &id, "sygi")).unwrap();
    let input = receipt_file(dir, &id, "syms");
    let units = unpack(&input);
    let expected = reference(&units, profile).unwrap_or_else(|e| panic!("{id}: {e}"));
    compare(&id, &prior, &expected);
    let captured = captured_units(dir);
    for (index, (name, bytes)) in units.iter().enumerate() {
        let base = Path::new("examples/evolution/bootstrap");
        let folder = match *name {
            "graph.syl" => "successor",
            "source-pages.syl" | "storage.syl" | "code-pages.syl" => "scanner",
            _ => "types",
        };
        assert_eq!(
            *bytes,
            fs::read(base.join(folder).join(name)).unwrap(),
            "stale {id}/{name}"
        );
        let unit = &captured[bytes];
        compare_artifacts(
            &format!("{id}/{name}"),
            bytes,
            index == 0,
            &fs::read(unit.with_extension("syet")).unwrap(),
            &fs::read(unit.with_extension("syep")).unwrap(),
            true,
            kind,
        );
    }
    prior
}

fn output_oracle(id: &str, result: &str, stdout: &[u8]) {
    let expected: (&str, &[u8]) = match id {
        "app-student-flags" | "app-student-flags-symbolic" | "app-student-flags-loop" => {
            ("3", b"2\n")
        }
        "app-checked-filter" => ("R002", b""),
        "types-fault-index" => ("R007", b""),
        "types-skipped" => ("1", b"true\n"),
        "types-mutable-same-source" => ("1", b"false\n"),
        "types-empty" => ("0", b""),
        "types-capacity" => ("4096", b""),
        _ => return,
    };
    assert_eq!((result, stdout), expected, "{id} explicit oracle");
}

#[test]
fn types_reference_cases() {
    let cases = expanded::cases();
    let seeded: BTreeSet<_> = cases
        .iter()
        .filter(|case| case.id.starts_with("types-seed-"))
        .map(|case| &case.units[0].1)
        .collect();
    assert_eq!(seeded.len(), 64);
    let mut mismatches = Vec::new();
    for (width, profile) in TARGETS {
        for case in &cases {
            if catch_unwind(AssertUnwindSafe(|| match reference(&case.units, profile) {
                Ok(p) => {
                    assert!(case.diagnostic.is_none(), "missing diagnostic");
                    let (result, out, _) = observe(&p);
                    output_oracle(&case.id, &result, &out);
                }
                Err(e) => assert_eq!(case.diagnostic, Some(e.diagnostic.code), "{e}"),
            }))
            .is_err()
            {
                mismatches.push(format!("{} P{width}", case.id));
            }
        }
    }
    assert!(mismatches.is_empty(), "{mismatches:?}");
}

type Canonical = (
    Vec<Instruction>,
    Vec<(Vec<Parameter>, Ty)>,
    Vec<Vec<Instruction>>,
);

fn canonical(p: &Program) -> Canonical {
    (
        p.instructions().to_vec(),
        p.signatures()
            .iter()
            .map(|s| (s.parameters.clone(), s.result))
            .collect(),
        p.functions().iter().map(|f| f.code.clone()).collect(),
    )
}

fn project(
    case: &corpus::Case,
    frontend: &Frontend<'_>,
    width: u8,
    profile: Profile,
    ledger: &mut String,
    apps: &mut BTreeMap<String, Canonical>,
    tagged: bool,
) {
    let id = case.id.as_str();
    let start = Instant::now();
    let expected = reference(&case.units, profile);
    let mapper = if tagged { tagged_kind } else { kind };
    let actual = frontend.compile_with(id, &case.units, width, case.diagnostic.is_none(), mapper);
    if let Some(code) = case.diagnostic {
        let error = expected.expect_err(id);
        assert_eq!(error.source, Path::new(case.units[0].0));
        assert_eq!(error.diagnostic.code, code);
        let (stage, report) = actual.expect_err(id);
        compare_native_diagnostic(id, &format!("{stage}\n{report}1\n"), &error.diagnostic);
        if error.diagnostic.related.is_none() {
            assert!(
                report.trim_end().ends_with(" 65535 65535"),
                "{id} related span"
            );
        }
        writeln!(
            ledger,
            "{id}\t{width}\tdiagnostic\t0\t{code}\t\t0\t0\t{}",
            start.elapsed().as_micros()
        )
        .unwrap();
        return;
    }
    let bytes = actual.unwrap_or_else(|e| panic!("{id}: {e:?}"));
    let p = decode_profile(&bytes, tagged).unwrap_or_else(|e| panic!("{id}: {e}"));
    let control = expected.unwrap_or_else(|e| panic!("{id}: {e}"));
    compare(id, &p, &control);
    let observed = inject(&p, 0);
    assert_eq!(observed, inject(&control, 0), "{id} behavior");
    output_oracle(id, &observed.0, &observed.1);
    let mut faults = 0;
    if id.starts_with("types-") || id.starts_with("app-") {
        for fail in 1..=observed.2.iter().filter(|e| e.0 == 'A').count() {
            let trial = inject(&p, fail);
            assert_eq!(trial, inject(&control, fail), "{id} allocation {fail}");
            assert_eq!(trial.0, "R006");
            faults += 1;
        }
    }
    if id.starts_with("app-") {
        assert!(p.file_capabilities().is_empty());
        assert!(p.functions().iter().all(|f| f.external.is_none()));
        apps.insert(id.to_owned(), canonical(&p));
        if let Some(path) = env::var_os("SYLE_TYPES_EVIDENCE") {
            let dir = Path::new(&path);
            store_evidence(dir, &format!("{id}-p{width}.sygi"), &bytes);
            store_evidence(dir, &format!("{id}-p{width}.syms"), &pack(&case.units));
        }
    }
    let mut stdout = String::new();
    for byte in &observed.1 {
        write!(stdout, "{byte:02x}").unwrap();
    }
    writeln!(
        ledger,
        "{id}\t{width}\tmatched\t{}\t{}\t{stdout}\t{}\t{faults}\t{}",
        bytes.len(),
        observed.0,
        observed.2.len(),
        start.elapsed().as_micros()
    )
    .unwrap();
}

fn verify_types_boundary(frontend: &Frontend<'_>, width: u8, tagged: bool) -> usize {
    let source = b"a=[true,false] For each mutable x in a do Set x to not x End for b=Collect of v for v in a End collect Yield Count elements for v in b where v End count";
    let tape = verify_stage_boundary(&frontend.scan, &[("entry::source", source)]);
    let parsed = verify_stage_boundary(&frontend.parse, &[("entry::tokens", &tape)]);
    let units = pack(&[("main.syl", source.to_vec())]);
    let mut trees = b"SYMP\x05\x01".to_vec();
    trees.extend(u32::try_from(parsed.len()).unwrap().to_le_bytes());
    trees.extend_from_slice(&parsed);
    let resolved = verify_stage_boundary(
        &frontend.analyze,
        &[
            ("graph.syl::source", &units),
            ("graph.syl::parsed", &trees),
            ("entry::target", &[width]),
        ],
    );
    let image = verify_stage_boundary(
        &frontend.lower,
        &[("entry::source", &units), ("entry::resolved", &resolved)],
    );
    assert_eq!(observe(&decode_profile(&image, tagged).unwrap()).0, "1");
    for bad in [resolved[..resolved.len() - 1].to_vec(), {
        let mut bad = resolved.clone();
        bad[4] = 4;
        bad
    }] {
        assert!(
            frontend
                .lower
                .run(&[("entry::source", &units), ("entry::resolved", &bad)])
                .is_err()
        );
    }
    tape.len() + parsed.len() + resolved.len() + image.len()
}

#[test]
fn types_matches_production() {
    if env::var_os("SYLE_TYPES_RECEIPTS").is_none() {
        return;
    }
    let tagged = env::var_os("SYLE_TAGGED_COMPAT").is_some();
    let dir = reference_dir("SYLE_TYPES_RECEIPTS");
    let mode = env::var("SYLE_TYPES_MODE").unwrap_or_else(|_| "cases".to_owned());
    let mut cases = expanded::cases();
    if env::var_os("SYLE_TYPES_ONLY_NEW").is_none() {
        cases.extend(transfers::cases());
        cases.extend(corpus::cases());
    }
    assert_eq!(
        cases.len(),
        cases
            .iter()
            .map(|case| &case.id)
            .collect::<BTreeSet<_>>()
            .len()
    );
    let mut ledger = String::from(
        "id\twidth\tdisposition\tbytes\tresult\tstdout_hex\tresource_events\tallocation_failures\tmicros\n",
    );
    for (width, profile) in TARGETS {
        if env::var("SYLE_TYPES_WIDTH").is_ok_and(|requested| requested != width.to_string()) {
            continue;
        }
        let [scan, parse, analyze, lower] =
            SELF_SOURCES.map(|role| load_compiler(&dir, role, width, profile));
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
        if mode == "cases" {
            let bytes = verify_types_boundary(&frontend, width, tagged);
            writeln!(
                ledger,
                "stage-boundaries	{width}	grants-and-resources	{bytes}	R006,R009		0	4	0"
            )
            .unwrap();
            let mut apps = BTreeMap::new();
            let mut failures = Vec::new();
            for case in &cases {
                if catch_unwind(AssertUnwindSafe(|| {
                    project(
                        case,
                        &frontend,
                        width,
                        profile,
                        &mut ledger,
                        &mut apps,
                        tagged,
                    )
                }))
                .is_err()
                {
                    failures.push(&case.id);
                }
            }
            assert!(failures.is_empty(), "P{width} failures: {failures:?}");
            assert_eq!(
                apps["app-student-flags"],
                apps["app-student-flags-symbolic"]
            );
        } else {
            let evidence = reference_dir("SYLE_TYPES_EVIDENCE");
            let (source, names) = match mode.as_str() {
                "self" => (dir.clone(), SELF_SOURCES.as_slice()),
                "capacity" => (
                    reference_dir("SYLE_TYPES_CAPACITY"),
                    CAPACITY_PROJECTS.as_slice(),
                ),
                _ => panic!("unexpected mode {mode}"),
            };
            for &role in names {
                let id = format!("{role}-p{width}");
                let start = Instant::now();
                let snapshot = receipt_file(&source, &id, "syms");
                let units = unpack(&snapshot);
                eprintln!("Replaying {id}");
                let bytes = if mode == "capacity" {
                    assert_eq!(units.len(), if role == "single" { 1 } else { 4 });
                    assert!(
                        units
                            .iter()
                            .all(|(_, bytes)| bytes.len() == 2 * 1024 * 1024)
                    );
                    capacity(&frontend, &source, &id, &units, width)
                } else {
                    frontend
                        .compile_with(&id, &units, width, true, kind)
                        .unwrap_or_else(|e| panic!("{id}: {e:?}"))
                };
                let candidate = decode_types(&bytes).unwrap_or_else(|e| panic!("{id}: {e}"));
                let previous = decode(&receipt_file(&source, &id, "sygi")).unwrap();
                compare(&id, &candidate, &previous);
                compare(&id, &candidate, &reference(&units, profile).unwrap());
                store_evidence(&evidence, &format!("{id}.sygi"), &bytes);
                writeln!(
                    ledger,
                    "{role}\t{width}\tmatched-{mode}\t{}\t-\t\t0\t0\t{}",
                    bytes.len(),
                    start.elapsed().as_micros()
                )
                .unwrap();
            }
        }
    }
    if let Some(path) = env::var_os("SYLE_TYPES_RESULTS") {
        fs::write(path, ledger).unwrap();
    }
}

#[test]
fn tagged_checkpoint() {
    if env::var_os("SYLE_TAGGED_FIXTURES").is_none() {
        return;
    }
    let dir = reference_dir("SYLE_TYPES_RECEIPTS");
    let fixture = reference_dir("SYLE_TAGGED_FIXTURES");
    let mut folders: Vec<_> = fs::read_dir(fixture)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| {
            path.extension().is_some_and(|x| x == "syl")
                && path.file_name().is_some_and(|x| x != "tagged-api.syl")
        })
        .collect();
    folders.sort();
    let mut fails = 0;
    for (width, profile) in TARGETS {
        let [scan, parse, analyze, lower] =
            SELF_SOURCES.map(|role| load_compiler(&dir, role, width, profile));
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
        for file in &folders {
            let id = file.file_stem().unwrap().to_str().unwrap();
            let mut units = vec![("main.syl", fs::read(file).unwrap())];
            if id == "imported-signature" {
                units.push((
                    "tagged-api.syl",
                    fs::read(file.with_file_name("tagged-api.syl")).unwrap(),
                ));
            }
            let check = || {
                let expected = reference(&units, profile);
                let actual = frontend.compile_with(id, &units, width, false, kind);
                match (expected, actual) {
                    (Ok(expected), Ok(image)) => {
                        let candidate =
                            crate::bootstrap_scanner_wire::decode_tagged_for_observation(&image)
                                .unwrap();
                        compare(id, &candidate, &expected);
                        assert_eq!(inject(&candidate, 0), inject(&expected, 0));
                        println!("typed {width} {id}");
                    }
                    (Err(expected), Err((stage, report))) => {
                        compare_native_diagnostic(
                            id,
                            &format!("{stage}\n{report}1\n"),
                            &expected.diagnostic,
                        );
                        println!("diagnostic {width} {id} {}", expected.diagnostic.code);
                    }
                    (expected, actual) => {
                        panic!("{id} P{width}: production {expected:?} and candidate {actual:?}")
                    }
                }
            };
            if catch_unwind(AssertUnwindSafe(check)).is_err() {
                fails += 1;
            }
        }
    }
    assert_eq!(fails, 0, "prototype comparison failures");
}

fn decode_profile(image: &[u8], tagged: bool) -> Result<Program, String> {
    if tagged {
        crate::bootstrap_scanner_wire::decode_tagged_for_observation(image)
    } else {
        decode_types(image)
    }
}

fn tagged_kind(token: Token, source: &[u8], following: Option<Kind>) -> u8 {
    let tagged = match &source[token.span.start..token.span.end] {
        b"result" => 106,
        b"Option" => 118,
        b"Result" => 119,
        b"Match" => 120,
        b"option" => 121,
        b"with" => 122,
        b"match" => 123,
        b"Some" => 124,
        b"None" => 125,
        b"Success" => 126,
        b"Failure" => 127,
        b"Ok" => 128,
        b"Error" => 129,
        _ => return kind(token, source, following),
    };
    if following == Some(Kind::Assign) {
        1
    } else {
        tagged
    }
}

#[path = "bootstrap_tagged_cases.rs"]
mod tagged_cases;

#[path = "bootstrap_tagged_replay.rs"]
mod tagged_replay;

#[path = "bootstrap_generic_parser_check.rs"]
mod generic_parser_check;

#[path = "bootstrap_generic_pipeline.rs"]
mod generic_pipeline;

#[path = "bootstrap_generic_analyzer_check.rs"]
mod generic_analyzer_check;

#[path = "bootstrap_text_pipeline.rs"]
mod text_pipeline;

#[path = "bootstrap_text_syntax_check.rs"]
mod text_syntax_check;

#[path = "bootstrap_text_analyzer_cases.rs"]
mod text_analyzer_cases;

#[path = "bootstrap_text_intrinsics_check.rs"]
mod text_intrinsics_check;

#[path = "bootstrap_vocabulary_pattern_check.rs"]
mod vocabulary_pattern_check;

#[path = "bootstrap_vocabulary_smoke.rs"]
mod vocabulary_smoke;

#[path = "bootstrap_types_native_reference.rs"]
mod native_types;
