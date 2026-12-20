//! Source-backed verification for the exact ADR-0042 Stage A replay.
use super::*;

fn corpus_cases() -> Vec<corpus::Case> {
    let mut cases = expanded::cases();
    cases.extend(transfers::cases());
    cases.extend(corpus::cases());
    assert_eq!(cases.len(), 307);
    cases
}

#[test]
fn export_stage_a_native_corpus() {
    if env::var_os("SYLE_TYPES_NATIVE_FIXTURES").is_none() {
        return;
    }
    let root = reference_dir("SYLE_TYPES_NATIVE_FIXTURES");
    let predecessor = reference_dir("SYLE_TYPES_RECEIPTS");
    assert!(fs::read_dir(&root).unwrap().next().is_none());
    let mut ledger = String::new();
    let cases = corpus_cases();
    for (width, profile) in TARGETS {
        let [scan, parse, analyze, lower] =
            SELF_SOURCES.map(|role| load_compiler(&predecessor, role, width, profile));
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
            let expected = case.diagnostic.unwrap_or("OK");
            writeln!(ledger, "{id}\t{width}\t{expected}").unwrap();
            store_evidence(&root, &format!("{id}.syms"), &pack(&case.units));
            if let Some(code) = case.diagnostic {
                let error = reference(&case.units, profile).expect_err(&id);
                assert_eq!(error.diagnostic.code, code, "{id}");
                let (stage, observed) = frontend
                    .compile_with(&id, &case.units, width, false, kind)
                    .expect_err(&id);
                let diagnostic = format!("{stage}\n{observed}1\n");
                compare_native_diagnostic(&id, &diagnostic, &error.diagnostic);
                store_evidence(&root, &format!("{id}.diag"), diagnostic.as_bytes());
            }
        }
    }
    store_evidence(&root, "cases.tsv", ledger.as_bytes());
}
#[test]
fn stage_a_native_matches_production() {
    if env::var_os("SYLE_TYPES_NATIVE_REPLAY").is_none() {
        return;
    }
    let root = reference_dir("SYLE_TYPES_NATIVE_REPLAY");
    let baseline = reference_dir("SYLE_TYPES_RECEIPTS");
    let capacity = reference_dir("SYLE_TYPES_CAPACITY");
    let cases = corpus_cases();
    let mut pending = BTreeMap::new();
    for (width, profile) in TARGETS {
        for case in &cases {
            let id = format!("{}-p{width}", case.id);
            assert!(pending.insert(id, (width, profile, Some(case))).is_none());
        }
        for role in SELF_SOURCES
            .map(|role| format!("self-{role}"))
            .into_iter()
            .chain(CAPACITY_PROJECTS.map(str::to_owned))
        {
            let id = format!("{role}-p{width}");
            assert!(pending.insert(id, (width, profile, None)).is_none());
        }
    }
    let captured = captured_units(&root);
    let mut observed_sources = BTreeSet::new();
    let mut typed = 0;
    let mut diagnostics = 0;
    let mut faults = 0;
    for entry in fs::read_to_string(root.join("cases.tsv")).unwrap().lines() {
        let fields: Vec<_> = entry.split('\t').collect();
        let &[id, target, disposition] = fields.as_slice() else {
            panic!("{entry}")
        };
        let (width, profile, case) = pending.remove(id).unwrap_or_else(|| panic!("{id}"));
        assert_eq!(target.parse::<u8>().unwrap(), width);
        let name = id.strip_suffix(&format!("-p{width}")).unwrap();
        let snapshot = receipt_file(&root, id, "syms");
        let units = unpack(&snapshot);
        let reference = reference(&units, profile);
        if let Some(case) = case {
            assert_eq!(snapshot, pack(&case.units), "{id} snapshot");
            if let Some(code) = case.diagnostic {
                let error = reference.expect_err(id);
                assert_eq!(error.source, Path::new(units[0].0));
                assert_eq!((disposition, error.diagnostic.code), (code, code));
                let report = String::from_utf8(receipt_file(&root, id, "diag")).unwrap();
                compare_native_diagnostic(id, &report, &error.diagnostic);
                assert!(!root.join(format!("{id}.sygi")).exists());
                diagnostics += 1;
                continue;
            }
        }
        assert_eq!(disposition, "OK");
        let image = receipt_file(&root, id, "sygi");
        let candidate = decode_types(&image).unwrap_or_else(|e| panic!("{id}: {e}"));
        let expected = reference.unwrap_or_else(|e| panic!("{id}: {e}"));
        compare(id, &candidate, &expected);
        if let Some(previous) = id.strip_prefix("self-") {
            assert_eq!(snapshot, receipt_file(&baseline, previous, "syms"));
            compare(
                id,
                &candidate,
                &decode(&receipt_file(&baseline, previous, "sygi")).unwrap(),
            );
        } else if CAPACITY_PROJECTS.contains(&name) {
            assert_eq!(snapshot, receipt_file(&capacity, id, "syms"));
            compare(
                id,
                &candidate,
                &decode_types(&receipt_file(&capacity, id, "sygi")).unwrap(),
            );
        } else {
            let observed = inject(&candidate, 0);
            assert_eq!(observed, inject(&expected, 0), "{id} runtime");
            output_oracle(name, &observed.0, &observed.1);
            if name.starts_with("types-") || name.starts_with("app-") {
                for failure in 1..=observed.2.iter().filter(|event| event.0 == 'A').count() {
                    let trial = inject(&candidate, failure);
                    assert_eq!(trial.0, "R006");
                    assert_eq!(
                        trial,
                        inject(&expected, failure),
                        "{id} allocation {failure}"
                    );
                    faults += 1;
                }
            }
        }
        for (i, (unit, source)) in units.iter().enumerate() {
            let path = &captured[source];
            if observed_sources.insert((path, i == 0)) {
                let tape = fs::read(path.with_extension("syet")).unwrap();
                let ast = fs::read(path.with_extension("syep")).unwrap();
                let label = format!("{id}/{unit}");
                let count = compare_unit_bounds(&label, source, &tape, &ast);
                if name == "single" {
                    assert_eq!(count, 65_536);
                }
                compare_artifacts(&label, source, i == 0, &tape, &ast, true, kind);
            }
        }
        typed += 1;
    }
    assert!(pending.is_empty(), "missing {} replay cases", pending.len());
    assert_eq!((typed, diagnostics, faults), (524, 102, 344));
    println!(
        "{typed} typed, {diagnostics} diagnostic, {faults} allocation observations, {} token and AST comparisons",
        observed_sources.len()
    );
}
