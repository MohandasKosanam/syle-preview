//! Captures the Syle-authored Text analyzer using the bounded observer.
use super::*;

#[test]
fn text_analyzer_observations() {
    if env::var_os("SYLE_TEXT_ANALYZER_FIXTURES").is_none() {
        return;
    }
    let syntax = reference_dir("SYLE_TEXT_SYNTAX_RECEIPTS");
    let analyzer = reference_dir("SYLE_TEXT_ANALYZER_RECEIPTS");
    let fixtures = reference_dir("SYLE_TEXT_ANALYZER_FIXTURES");
    let evidence = reference_dir("SYLE_TEXT_ANALYZER_EVIDENCE");
    let mut cases: Vec<_> = fs::read_dir(fixtures)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.is_dir())
        .collect();
    cases.sort();
    assert_eq!(cases.len(), 30);
    let mut ledger = String::from("case\twidth\tdisposition\n");
    let mut failures = Vec::new();

    for (width, profile) in TARGETS {
        let scan = load_compiler(&syntax, "scan", width, profile);
        let parse = load_compiler(&syntax, "parse", width, profile);
        let analyze = load_compiler(&analyzer, "analyze", width, profile);
        let scan = Stage {
            program: &scan,
            output: "entry::tokens",
        };
        let parse = Stage {
            program: &parse,
            output: "entry::parsed",
        };
        let analyze = Stage {
            program: &analyze,
            output: "entry::resolved",
        };
        for folder in &cases {
            let id = folder.file_name().unwrap().to_str().unwrap();
            let case = || {
                let units: Vec<_> = ["main.syl", "text.syl"]
                    .into_iter()
                    .filter_map(|name| fs::read(folder.join(name)).ok().map(|bytes| (name, bytes)))
                    .collect();
                assert!(!units.is_empty());
                let mut parsed = b"SYMP\x05".to_vec();
                parsed.push(u8::try_from(units.len()).unwrap());
                for (_, source) in &units {
                    let tape = scan
                        .run(&[("entry::source", source)])
                        .unwrap_or_else(|error| panic!("{id} P{width} scan: {error}"));
                    let ast = parse
                        .run(&[("entry::tokens", &tape)])
                        .unwrap_or_else(|error| panic!("{id} P{width} parse: {error}"));
                    parsed.extend(u32::try_from(ast.len()).unwrap().to_le_bytes());
                    parsed.extend(ast);
                }
                let snapshot = pack(&units);
                let actual = analyze.run(&[
                    ("graph.syl::source", &snapshot),
                    ("graph.syl::parsed", &parsed),
                    ("entry::target", &[width]),
                ]);
                match actual {
                    Ok(bytes) => {
                        write_evidence(&evidence, id, width, "sygr", &bytes);
                        assert!(
                            reference(&units, profile).is_ok(),
                            "{id} P{width}: unexpected accepted source"
                        );
                        "typed"
                    }
                    Err(report) => {
                        write_evidence(&evidence, id, width, "stdout", report.as_bytes());
                        let expected = reference(&units, profile).expect_err(id);
                        assert!(
                            report.starts_with(&format!("ERROR {} ", expected.diagnostic.code)),
                            "{id} P{width}: {report}"
                        );
                        "diagnostic"
                    }
                }
            };
            if let Ok(status) = catch_unwind(AssertUnwindSafe(case)) {
                writeln!(ledger, "{id}\t{width}\t{status}").unwrap();
            } else {
                failures.push(format!("{id}-p{width}"));
            }
        }
    }
    store_evidence(&evidence, "stage.tsv", ledger.as_bytes());
    assert!(
        failures.is_empty(),
        "Text analysis differences: {failures:?}"
    );
}

fn write_evidence(dir: &Path, id: &str, width: u8, extension: &str, bytes: &[u8]) {
    store_evidence(dir, &format!("{id}-p{width}.{extension}"), bytes);
}
