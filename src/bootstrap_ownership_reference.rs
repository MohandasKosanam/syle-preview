//! SYL-042 source-backed oracle. Only the captured predecessor programs and
//! their Syle-authored stages produce candidate bytes. Rust is a comparator.
use super::*;
use crate::bootstrap_scanner_wire::decode_ownership_for_observation as decode;
use crate::test_observer::{observe_resources, resources::Resources};

#[path = "../tests/support/transfer_corpus.rs"]
mod transfers;

fn kind(token: Token, bytes: &[u8], following: Option<Kind>) -> u8 {
    match &bytes[token.span.start..token.span.end] {
        b"Collect" | b"collect" if following == Some(Kind::Assign) => 1,
        b"Collect" => 116,
        b"collect" => 117,
        _ => composition_kind(token, bytes, following),
    }
}

fn load(dir: &Path, role: &str, width: u8, profile: Profile) -> Program {
    let id = format!("{role}-p{width}");
    let prior = decode_composition_for_observation(&receipt_file(dir, &id, "sygi")).unwrap();
    let input = receipt_file(dir, &id, "syms");
    let units = unpack(&input);
    let expected = reference(&units, profile).unwrap_or_else(|e| panic!("{id}: {e}"));
    compare(&id, &prior, &expected);
    let captured = captured_units(dir);
    for (i, (name, bytes)) in units.iter().enumerate() {
        let subdir = match *name {
            "graph.syl" | "catalog.syl" => "successor",
            "source-pages.syl" | "code-pages.syl" | "storage.syl" => "scanner",
            _ => "ownership",
        };
        assert_eq!(
            *bytes,
            fs::read(
                Path::new("examples/evolution/bootstrap")
                    .join(subdir)
                    .join(name)
            )
            .unwrap(),
            "{id} stale source {name}"
        );
        let path = &captured[bytes];
        compare_artifacts(
            &format!("{id}/{name}"),
            bytes,
            i == 0,
            &fs::read(path.with_extension("syet")).unwrap(),
            &fs::read(path.with_extension("syep")).unwrap(),
            true,
            composition_kind,
        );
    }
    prior
}

fn oracle(id: &str, result: &str, stdout: &[u8]) {
    let expected: (&str, &[u8]) = match id {
        "app-passing-marks" | "app-passing-marks-symbolic" | "app-passing-marks-conventional" => {
            ("84", b"3\n")
        }
        "app-transform" => ("3", b"8\n16\n9\n"),
        "app-checked-projection" | "transfer-fault-check" | "transfer-fault-argument" => {
            ("R002", b"")
        }
        "transfer-fault-capacity" => ("R008", b""),
        "transfer-capacity" => ("4096", b""),
        "transfer-sequence" => ("5", b"0\n1\n5\n"),
        "transfer-empty" | "transfer-skipped" => ("0", b""),
        _ => return,
    };
    assert_eq!((result, stdout), expected, "{id}");
}

#[test]
fn transfer_reference_cases() {
    let cases = transfers::cases();
    let mut seeded = BTreeSet::new();
    let mut errors = Vec::new();
    for (_, profile) in TARGETS {
        let pair = ["app-passing-marks", "app-passing-marks-symbolic"].map(|id| {
            let case = cases.iter().find(|case| case.id == id).unwrap();
            reference(&case.units, profile).unwrap()
        });
        assert_eq!(pair[0].instructions(), pair[1].instructions());
        assert_eq!(pair[0].signatures(), pair[1].signatures());
        assert_eq!(pair[0].functions().len(), pair[1].functions().len());
        for (a, b) in pair[0].functions().iter().zip(pair[1].functions()) {
            assert_eq!(a.code, b.code);
        }
    }
    for case in &cases {
        if case.id.starts_with("transfer-seed-") {
            assert!(seeded.insert(&case.units[0].1));
        }
        for (_, profile) in TARGETS {
            match reference(&case.units, profile) {
                Ok(p) if case.diagnostic.is_none() => {
                    let (result, out, _) = observe(&p);
                    oracle(&case.id, &result, &out);
                    assert_eq!(
                        result.starts_with('R'),
                        case.id.contains("fault-") || case.id == "app-checked-projection",
                        "{}",
                        case.id
                    );
                }
                Err(e) if case.diagnostic == Some(e.diagnostic.code) => (),
                result => errors.push(format!("{} {profile:?}: {:?}", case.id, result.map(|_| ()))),
            }
        }
    }
    assert!(errors.is_empty(), "{errors:#?}");
    assert!(seeded.len() >= 64);
}

fn inject(program: &Program, fail: usize) -> (String, Vec<u8>, Vec<(char, i128)>) {
    let mut heap = Resources::default();
    heap.detailed = true;
    heap.fail = fail;
    let mut out = Vec::new();
    let result = observe_resources(program, &mut &[][..], &mut out, &mut heap);
    (result, out, heap.events)
}

fn verify_case(
    frontend: &Frontend<'_>,
    case: &corpus::Case,
    width: u8,
    profile: Profile,
    ledger: &mut String,
) {
    let id = &case.id;
    let start = Instant::now();
    let actual = frontend.compile_with(id, &case.units, width, case.diagnostic.is_none(), kind);
    let expected = reference(&case.units, profile);
    if let Some(code) = case.diagnostic {
        let error = expected.expect_err(id);
        assert_eq!(error.source, Path::new(case.units[0].0), "{id}");
        assert_eq!(error.diagnostic.code, code, "{id}");
        let (stage, report) = actual.expect_err(id);
        compare_native_diagnostic(id, &format!("{stage}\n{report}1\n"), &error.diagnostic);
        if error.diagnostic.related.is_none() {
            assert!(
                report.trim_end().ends_with(" 65535 65535"),
                "{id} spurious related span {report}"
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
    let image = actual.unwrap_or_else(|e| panic!("{id} {e:?}"));
    let program = decode(&image).unwrap_or_else(|e| panic!("{id} {e}"));
    let expected = expected.unwrap_or_else(|e| panic!("{id} {e}"));
    compare(id, &program, &expected);
    let (result, out, events) = inject(&program, 0);
    let o = inject(&expected, 0);
    assert_eq!((&result, &out, &events), (&o.0, &o.1, &o.2), "{id}");
    oracle(id, &result, &out);
    let mut faults = 0;
    if id.starts_with("app-") || id.starts_with("transfer-") {
        for fail in 1..=events.iter().filter(|e| e.0 == 'A').count() {
            let trial = inject(&program, fail);
            assert_eq!(trial, inject(&expected, fail), "{id} allocation {fail}");
            assert_eq!(trial.0, "R006", "{id} allocation {fail}");
            faults += 1;
        }
    }
    if id.starts_with("app-") {
        assert!(program.file_capabilities().is_empty());
        assert!(program.functions().iter().all(|f| f.external.is_none()));
        if let Some(root) = env::var_os("SYLE_TRANSFER_EVIDENCE") {
            for (ext, bytes) in [("sygi", image.as_slice()), ("syms", &pack(&case.units))] {
                store_evidence(Path::new(&root), &format!("{id}-p{width}.{ext}"), bytes);
            }
        }
    }
    let mut hex = String::new();
    for byte in out {
        write!(hex, "{byte:02x}").unwrap();
    }
    writeln!(
        ledger,
        "{id}\t{width}\tmatched\t{}\t{result}\t{hex}\t{}\t{faults}\t{}",
        image.len(),
        events.len(),
        start.elapsed().as_micros()
    )
    .unwrap();
}

#[test]
fn transfer_matches_production() {
    let Some(dir) = env::var_os("SYLE_TRANSFER_RECEIPTS") else {
        return;
    };
    let dir = Path::new(&dir);
    assert!(dir.is_absolute());
    let mut ledger = String::from(
        "test\twidth\tdisposition\tbytes\tresult\tstdout_hex\tresource_events\tallocation_failures\tmicros\n",
    );
    let mut cases = transfers::cases();
    cases.extend(corpus::cases());
    assert_eq!(
        cases.len(),
        cases.iter().map(|c| &c.id).collect::<BTreeSet<_>>().len()
    );
    let mode = env::var("SYLE_TRANSFER_MODE").unwrap_or_else(|_| "cases".into());
    for (width, profile) in TARGETS {
        if let Ok(selected) = env::var("SYLE_TRANSFER_WIDTH") {
            assert!(matches!(selected.as_str(), "32" | "64"));
            if selected != width.to_string() {
                continue;
            }
        }
        let [scan, parse, analyze, lower] =
            SELF_SOURCES.map(|role| load(dir, role, width, profile));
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
            let sizes = boundary(&frontend, width);
            writeln!(
                ledger,
                "stage-boundaries\t{width}\tgrants-and-resources\t{}\tR006,R009\t\t0\t4\t0",
                sizes.iter().sum::<usize>()
            )
            .unwrap();
            let mut failures = Vec::new();
            for case in &cases {
                if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    verify_case(&frontend, case, width, profile, &mut ledger)
                }))
                .is_err()
                {
                    eprintln!("Mismatch in {} at P{width}", case.id);
                    failures.push(&case.id);
                }
            }
            assert!(failures.is_empty(), "P{width} failures {failures:?}");
        } else {
            let dest = reference_dir("SYLE_TRANSFER_EVIDENCE");
            let (source, names) = match mode.as_str() {
                "self" => (dir.to_path_buf(), SELF_SOURCES.as_slice()),
                "capacity" => (
                    reference_dir("SYLE_TRANSFER_CAPACITY"),
                    CAPACITY_PROJECTS.as_slice(),
                ),
                _ => panic!("unknown mode"),
            };
            for &role in names {
                let id = format!("{role}-p{width}");
                let start = Instant::now();
                let input = receipt_file(&source, &id, "syms");
                let units = unpack(&input);
                if mode == "capacity" {
                    assert_eq!(units.len(), if role == "single" { 1 } else { 4 });
                    assert!(
                        units
                            .iter()
                            .all(|(_, bytes)| bytes.len() == 2 * 1024 * 1024)
                    );
                }
                eprintln!("Replaying {id}");
                let bytes = if mode == "capacity" {
                    capacity(&frontend, &source, &id, &units, width)
                } else {
                    frontend
                        .compile_with(&id, &units, width, true, kind)
                        .unwrap_or_else(|e| panic!("{id} {e:?}"))
                };
                let actual = decode(&bytes).unwrap_or_else(|e| panic!("{id} {e}"));
                let prior = decode_composition_for_observation(&receipt_file(&source, &id, "sygi"))
                    .unwrap();
                compare(&id, &actual, &prior);
                compare(&id, &actual, &reference(&units, profile).unwrap());
                store_evidence(&dest, &format!("{id}.sygi"), &bytes);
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
    if let Some(path) = env::var_os("SYLE_TRANSFER_RESULTS") {
        fs::write(path, ledger).unwrap();
    }
}

fn boundary(frontend: &Frontend<'_>, width: u8) -> [usize; 4] {
    let source =
        b"a=[2,3] b=a c=Collect of the current element for v in b where v>2 End collect Yield c[0]";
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
    let actual = decode(&image).unwrap();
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

// Keep the ordinary observer budget unchanged. This larger bound is confined
// to the fixed 2 MiB and 8 MiB compiler stress projects.
fn capacity(
    frontend: &Frontend<'_>,
    root: &Path,
    id: &str,
    units: &[(&str, Vec<u8>)],
    width: u8,
) -> Vec<u8> {
    const LIMIT: usize = 12_000_000_000;
    if width == 64 && units.len() == 1 {
        for (name, reason) in [
            ("over-byte", "ERROR B108 2097152 2097153"),
            ("over-token", "ERROR B108"),
        ] {
            let bytes = receipt_file(root, name, "syl");
            let report = frontend
                .scan
                .run_bounded(&[("entry::source", &bytes)], LIMIT)
                .unwrap_err();
            assert!(report.starts_with(reason), "{name} {report}");
            eprintln!("Rejected {name} {report}");
        }
    }
    let mut syntax = b"SYMP\x05".to_vec();
    syntax.push(units.len() as u8);
    let mut cache = BTreeMap::new();
    for (i, (_, bytes)) in units.iter().enumerate() {
        let (tape, ast) = cache.entry(bytes).or_insert_with(|| {
            let tape = frontend
                .scan
                .run_bounded(&[("entry::source", bytes)], LIMIT)
                .unwrap();
            let ast = frontend
                .parse
                .run_bounded(&[("entry::tokens", &tape)], LIMIT)
                .unwrap();
            (tape, ast)
        });
        let count = compare_unit_bounds(id, bytes, tape, ast);
        if units.len() == 1 {
            assert_eq!(count, 65536);
        }
        compare_artifacts(id, bytes, i == 0, tape, ast, true, kind);
        syntax.extend(u32::try_from(ast.len()).unwrap().to_le_bytes());
        syntax.extend_from_slice(ast);
    }
    assert!(syntax == receipt_file(root, id, "symp"), "{id} syntax");
    let input = receipt_file(root, id, "syms");
    let resolved = frontend
        .analyze
        .run_bounded(
            &[
                ("graph.syl::source", &input),
                ("graph.syl::parsed", &syntax),
                ("entry::target", &[width]),
            ],
            LIMIT,
        )
        .unwrap();
    assert!(
        resolved == receipt_file(root, id, "sygr"),
        "{id} resolution"
    );
    frontend
        .lower
        .run_bounded(
            &[("entry::source", &input), ("entry::resolved", &resolved)],
            LIMIT,
        )
        .unwrap()
}

#[test]
fn export_transfer_native_corpus() {
    let Some(root) = env::var_os("SYLE_TRANSFER_EXPORT_CORPUS") else {
        return;
    };
    let root = Path::new(&root);
    let dir = reference_dir("SYLE_TRANSFER_RECEIPTS");
    assert!(root.is_absolute() && fs::read_dir(root).unwrap().next().is_none());
    let mut cases = transfers::cases();
    cases.extend(corpus::cases());
    let mut ledger = String::new();
    for (width, profile) in TARGETS {
        let [scan, parse, analyze, lower] =
            SELF_SOURCES.map(|role| load(&dir, role, width, profile));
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
            let id = format!("{}-p{width}", case.id);
            writeln!(ledger, "{id}\t{width}\t{}", case.diagnostic.unwrap_or("OK")).unwrap();
            store_evidence(root, &format!("{id}.syms"), &pack(&case.units));
            if let Some(code) = case.diagnostic {
                let expected = reference(&case.units, profile).expect_err(&id);
                assert_eq!(expected.diagnostic.code, code, "{id}");
                let (stage, text) = frontend
                    .compile_with(&id, &case.units, width, false, kind)
                    .expect_err(&id);
                let diagnostic = format!("{stage}\n{text}1\n");
                compare_native_diagnostic(&id, &diagnostic, &expected.diagnostic);
                store_evidence(root, &format!("{id}.diag"), diagnostic.as_bytes());
            }
        }
    }
    store_evidence(root, "cases.tsv", ledger.as_bytes());
}

#[test]
fn transfer_native_matches_production() {
    let Some(root) = env::var_os("SYLE_TRANSFER_NATIVE_RECEIPTS") else {
        return;
    };
    let root = Path::new(&root);
    let prior = reference_dir("SYLE_TRANSFER_RECEIPTS");
    let expected_apps = reference_dir("SYLE_TRANSFER_APP_REFERENCE");
    let capacity = reference_dir("SYLE_TRANSFER_CAPACITY");
    let mut cases = transfers::cases();
    cases.extend(corpus::cases());
    let mut pending = BTreeMap::new();
    for (width, profile) in TARGETS {
        for case in &cases {
            assert!(
                pending
                    .insert(
                        format!("{}-p{width}", case.id),
                        (width, profile, Some(case))
                    )
                    .is_none()
            );
        }
        for name in SELF_SOURCES
            .map(|name| format!("self-{name}"))
            .into_iter()
            .chain(CAPACITY_PROJECTS.map(str::to_owned))
        {
            assert!(
                pending
                    .insert(format!("{name}-p{width}"), (width, profile, None))
                    .is_none()
            );
        }
    }
    let captured = captured_units(root);
    let mut compared_units = BTreeSet::new();
    let mut success = 0;
    let mut denied = 0;
    let ledger = fs::read_to_string(root.join("cases.tsv")).unwrap();
    assert!(ledger.ends_with('\n'));
    for line in ledger.lines() {
        let fields: Vec<_> = line.split('\t').collect();
        let &[id, target, disposition] = fields.as_slice() else {
            panic!("invalid replay row: {line}");
        };
        let (width, profile, case) = pending
            .remove(id)
            .unwrap_or_else(|| panic!("unknown or duplicate {id}"));
        assert_eq!(target.parse::<u8>().unwrap(), width);
        let name = id.strip_suffix(&format!("-p{width}")).unwrap();
        let snapshot = receipt_file(root, id, "syms");
        let units = unpack(&snapshot);
        let expected = reference(&units, profile);
        if let Some(case) = case {
            assert_eq!(snapshot, pack(&case.units), "{id} source");
            if let Some(code) = case.diagnostic {
                let error = expected.expect_err(id);
                assert_eq!(error.source, Path::new(units[0].0));
                assert_eq!((disposition, error.diagnostic.code), (code, code));
                let report = String::from_utf8(receipt_file(root, id, "diag")).unwrap();
                compare_native_diagnostic(id, &report, &error.diagnostic);
                assert!(!root.join(format!("{id}.sygi")).exists());
                denied += 1;
                continue;
            }
        }
        assert_eq!(disposition, "OK", "{id}");
        assert!(!root.join(format!("{id}.diag")).exists());
        let image = receipt_file(root, id, "sygi");
        let candidate = decode(&image).unwrap_or_else(|e| panic!("{id} {e}"));
        let expected = expected.unwrap_or_else(|e| panic!("{id} {e}"));
        compare(id, &candidate, &expected);
        if let Some(original) = id.strip_prefix("self-") {
            assert_eq!(snapshot, receipt_file(&prior, original, "syms"));
            let previous =
                decode_composition_for_observation(&receipt_file(&prior, original, "sygi"))
                    .unwrap();
            compare(id, &candidate, &previous);
        } else if CAPACITY_PROJECTS.contains(&name) {
            assert!(snapshot == receipt_file(&capacity, id, "syms"));
            let previous =
                decode_composition_for_observation(&receipt_file(&capacity, id, "sygi")).unwrap();
            compare(id, &candidate, &previous);
        } else {
            let observation = observe(&candidate);
            assert_eq!(observation, observe(&expected), "{id} behavior");
            oracle(name, &observation.0, &observation.1);
            if name.starts_with("app-") {
                assert_eq!(snapshot, receipt_file(&expected_apps, id, "syms"));
                assert_eq!(image, receipt_file(&expected_apps, id, "sygi"));
            }
        }
        for (index, (unit, bytes)) in units.iter().enumerate() {
            let path = &captured[bytes];
            if compared_units.insert((path, index == 0)) {
                let tape = fs::read(path.with_extension("syet")).unwrap();
                let ast = fs::read(path.with_extension("syep")).unwrap();
                let label = format!("{id}/{unit}");
                let count = compare_unit_bounds(&label, bytes, &tape, &ast);
                if name == "single" {
                    assert_eq!(count, 65_536);
                }
                compare_artifacts(&label, bytes, index == 0, &tape, &ast, true, kind);
            }
        }
        success += 1;
    }
    assert!(
        pending.is_empty(),
        "missing replay projects: {:?}",
        pending.keys()
    );
    println!(
        "Windows P64 tools, both semantic widths: {success} typed, {denied} diagnostics, {} token/AST comparisons",
        compared_units.len()
    );
}

#[path = "bootstrap_types_reference.rs"]
mod types;
