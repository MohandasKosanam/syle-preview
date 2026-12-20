//! Stage E differential smoke tests for the source-backed vocabulary transport.
use super::*;
use crate::bootstrap_scanner_wire::decode_text_ops_for_observation;
use crate::bootstrap_successor_reference::advanced::FUEL;

#[path = "bootstrap_integrated_check.rs"]
mod integrated;

fn vocabulary_compile(
    frontend: &Frontend<'_>,
    name: &str,
    units: &[(&str, Vec<u8>)],
    width: u8,
    evidence: &Path,
    fuel: usize,
) -> Result<Vec<u8>, (&'static str, String)> {
    let id = format!("{name}-p{width}");
    let mut parsed = b"SYMP\x05".to_vec();
    parsed.push(u8::try_from(units.len()).unwrap());
    for (index, (_, bytes)) in units.iter().enumerate() {
        let tape = frontend
            .scan
            .run_bounded(&[("entry::source", bytes)], fuel)
            .map_err(|s| ("scan", s))?;
        let ast = frontend
            .parse
            .run_bounded(&[("entry::source", bytes), ("entry::tokens", &tape)], fuel)
            .map_err(|s| ("parse", s))?;
        store_evidence(evidence, &format!("{id}-{index}.syet"), &tape);
        store_evidence(evidence, &format!("{id}-{index}.syep"), &ast);
        parsed.extend(u32::try_from(ast.len()).unwrap().to_le_bytes());
        parsed.extend(&ast);
    }
    let source = pack(units);
    store_evidence(evidence, &format!("{id}.syms"), &source);
    let resolved = frontend
        .analyze
        .run_bounded(
            &[
                ("graph.syl::source", &source),
                ("graph.syl::parsed", &parsed),
                ("entry::target", &[width]),
            ],
            fuel,
        )
        .map_err(|s| ("analyze", s))?;
    store_evidence(evidence, &format!("{id}.sygr"), &resolved);
    frontend
        .lower
        .run_bounded(
            &[("entry::source", &source), ("entry::resolved", &resolved)],
            fuel,
        )
        .map_err(|s| ("lower", s))
}

#[test]
fn vocabulary_pipeline_matches_production() {
    if env::var_os("SYLE_VOCABULARY_EVIDENCE").is_none() {
        return;
    }
    let evidence = reference_dir("SYLE_VOCABULARY_EVIDENCE");
    let directories = ["SCAN", "PARSE", "ANALYZE", "LOWER"]
        .map(|name| reference_dir(&format!("SYLE_VOCABULARY_{name}")));
    let header = "Define expression squared version 1 \"the square of {value}\" using square(value) End expression\nUse expression squared version 1\n";
    let ordinary = "Function square(value: Int) returns Int\nReturn value * value\nEnd function\n";
    let fixtures = [
        ("square", format!("{header}{ordinary}Yield the square of 12\n"), Some("144"), ""),
        ("conventional", format!("{ordinary}Yield square(12)\n"), Some("144"), ""),
        ("unary", format!("{header}{ordinary}Yield the square of 3 + 1\n"), Some("10"), ""),
        ("long-prefix-words", format!("{header}{ordinary}Yield the square of 4\n").replace(
            "the square of ", "the records options results defined repeated borrows of "), Some("16"), ""),
        ("reserved-word", format!("{header}{ordinary}Yield 0\n").replace(
            "the square of ", "the record of "), None, ""),
        ("nested", format!("{header}{ordinary}Yield the square of the square of -3\n"), Some("81"), ""),
        ("inactive", format!("{header}{ordinary}Yield the square of 3").replace("Use expression squared version 1\n", ""), None, ""),
        ("unknown-target", format!("{header}{ordinary}Yield 0\n").replace("using square(value)", "using missing(value)"), None, ""),
        ("arity", format!("{header}Function square(left: Int, right: Int) returns Int\nReturn left * right\nEnd function\nYield 1\n"), None, ""),
        ("unicode", "Define expression countword version 1 \"the scalar count of {word}\" using scalarLength(word) End expression\nUse expression countword version 1\nword = \"é🙂é\"\nYield the scalar count of word\n".to_owned(), Some("3"), ""),
        ("bool-array", "Define expression flags version 1 \"the bool flags of {count} with {fill}\" using newBoolArray(count, fill) End expression\nUse expression flags version 1\nvalues = the bool flags of 2 with false\nDisplay length(values)\nYield 9\n".to_owned(), Some("9"), "2\n"),
        ("generic", "Define expression identity version 1 \"the identity of {value}\" using keep(value) End expression\nUse expression identity version 1\nFunction keep<T>(value: T) returns T\nReturn value\nEnd function\nDisplay the identity of false\nYield the identity of 19\n".to_owned(), Some("19"), "false\n"),
        ("prelude", "Import \"helpers.syl\" as helpers\nDefine expression squared version 4 \"the square of {value}\" using helpers::square(value) End expression\nUse expression squared version 4\nRecord Box(value: Int)\nYield the square of 8\n".to_owned(), Some("64"), ""),
    ];
    let mut failures = Vec::new();
    let mut ledger = String::from("id\twidth\tobserved\n");
    for (width, profile) in TARGETS {
        let [scan, parse, analyze, lower] = load_vocabulary_tools(&directories, width, profile);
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

        for (id, source, output, display) in &fixtures {
            let mut units = vec![("main.syl", source.as_bytes().to_vec())];
            if *id == "prelude" {
                units.push(("helpers.syl", format!("Export {ordinary}").into_bytes()));
            }
            let result = catch_unwind(AssertUnwindSafe(|| {
                let candidate = vocabulary_compile(&frontend, id, &units, width, &evidence, FUEL);
                let expected = reference(&units, profile);
                if let Some(output) = output {
                    let bytes = candidate.unwrap_or_else(|e| panic!("{id}: {e:?}"));
                    let actual = decode_text_ops_for_observation(&bytes).unwrap();
                    let expected = expected.unwrap_or_else(|e| panic!("{id}: {e}"));
                    compare(id, &actual, &expected);
                    let observed = inject(&actual, 0);
                    assert_eq!(observed, inject(&expected, 0), "{id} execution");
                    assert_eq!(
                        (observed.0.as_str(), observed.1.as_slice()),
                        (*output, display.as_bytes())
                    );
                    let count = observed.2.iter().filter(|event| event.0 == 'A').count();
                    for failure in 1..=count {
                        let injected = inject(&actual, failure);
                        assert_eq!(injected.0, "R006");
                        assert_eq!(
                            injected,
                            inject(&expected, failure),
                            "{id} allocation {failure}"
                        );
                    }
                    store_evidence(&evidence, &format!("{id}-p{width}.sygi"), &bytes);
                } else {
                    let (stage, report) = candidate.expect_err(id);
                    let mut expected = expected.expect_err(id);
                    if *id == "arity" {
                        assert_eq!(expected.diagnostic.phase, "grammar extension");
                        expected.diagnostic.phase = "resolution";
                    }
                    if *id == "reserved-word" {
                        assert_eq!(expected.diagnostic.phase, "grammar extension");
                        expected.diagnostic.phase = "parser";
                    }
                    compare_native_diagnostic(
                        id,
                        &format!("{stage}\n{report}1\n"),
                        &expected.diagnostic,
                    );
                    store_evidence(&evidence, &format!("{id}-p{width}.diag"), report.as_bytes());
                }
            }));
            let disposition = if result.is_ok() {
                "match"
            } else {
                failures.push(format!("{id} P{width}"));
                "mismatch"
            };
            writeln!(ledger, "{id}\t{width}\t{disposition}").unwrap();
        }
    }
    store_evidence(&evidence, "observations.tsv", ledger.as_bytes());
    assert!(
        failures.is_empty(),
        "Stage E differences: {}",
        failures.join(", ")
    );
}

fn load_vocabulary_tools(directories: &[PathBuf; 4], width: u8, profile: Profile) -> [Program; 4] {
    std::array::from_fn(|i| {
        let id = format!("{}-p{width}", SELF_SOURCES[i]);
        let root = &directories[i];
        let compiled = decode(&receipt_file(root, &id, "sygi")).unwrap();
        let snapshot = receipt_file(root, &id, "syms");
        let units = unpack(&snapshot);
        let expected = reference(&units, profile).unwrap_or_else(|e| panic!("{id}: {e}"));
        compare(&id, &compiled, &expected);
        compiled
    })
}

#[test]
fn vocabulary_self_and_capacity_replay() {
    let Ok(mode) = env::var("SYLE_VOCABULARY_REPLAY") else {
        return;
    };
    let evidence = reference_dir("SYLE_VOCABULARY_EVIDENCE");
    let directories = ["SCAN", "PARSE", "ANALYZE", "LOWER"]
        .map(|name| reference_dir(&format!("SYLE_VOCABULARY_{name}")));
    let width: u8 = env::var("SYLE_VOCABULARY_WIDTH").unwrap().parse().unwrap();
    let (_, profile) = TARGETS
        .into_iter()
        .find(|&(target, _)| target == width)
        .unwrap();
    let [scan, parse, analyze, lower] = load_vocabulary_tools(&directories, width, profile);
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
    let capacity = (mode == "capacity").then(|| reference_dir("SYLE_VOCABULARY_CAPACITY"));
    let projects = if capacity.is_some() {
        &CAPACITY_PROJECTS[..]
    } else {
        assert_eq!(mode, "self");
        &SELF_SOURCES[..]
    };
    let mut ledger = String::from("role\twidth\tsource_bytes\tartifact_bytes\tstatus\n");
    for (i, name) in projects.iter().enumerate() {
        let id = format!("{name}-p{width}");
        let baseline = capacity.as_ref().unwrap_or(&directories[i]);
        let snapshot = receipt_file(baseline, &id, "syms");
        let units: Vec<_> = tagged_replay::ordered_units(&snapshot)
            .into_iter()
            .map(|(name, source)| (name, source.to_vec()))
            .collect();
        let size: usize = units.iter().map(|(_, bytes)| bytes.len()).sum();
        if capacity.is_some() {
            let count = if *name == "single" { 1 } else { 4 };
            assert_eq!((units.len(), size), (count, count * 2 * 1024 * 1024));
        }
        eprintln!("Replaying {id}");
        let bytes = vocabulary_compile(&frontend, name, &units, width, &evidence, 24_000_000_000)
            .unwrap_or_else(|e| panic!("{id}: {e:?}"));
        assert!(bytes.len() <= 16 * 1024 * 1024);
        assert_eq!(
            snapshot,
            receipt_file(&evidence, &id, "syms"),
            "{id} source"
        );
        let actual = decode_text_ops_for_observation(&bytes).unwrap();
        let expected = reference(&units, profile).unwrap_or_else(|e| panic!("{id}: {e}"));
        compare(&id, &actual, &expected);
        let before = receipt_file(baseline, &id, "sygi");
        if capacity.is_some() {
            assert_eq!(bytes, before, "{id} canonical bytes");
        } else {
            compare(&id, &actual, &decode(&before).unwrap());
        }
        for (idx, (unit, source)) in units.iter().enumerate() {
            let path = format!("{id}-{idx}");
            let tape = receipt_file(&evidence, &path, "syet");
            let mut ast = receipt_file(&evidence, &path, "syep");
            let mut cursor = 0;
            while cursor < ast.len() {
                assert_eq!(&ast[cursor..cursor + 8], b"SYEP\x07\x02\x00\x01");
                ast[cursor + 4] = 5;
                cursor += 16
                    + 18 * usize::from(u16::from_le_bytes(
                        ast[cursor + 10..cursor + 12].try_into().unwrap(),
                    ));
            }
            assert_eq!(cursor, ast.len());
            let label = format!("{id}/{unit}");
            let tokens = compare_unit_bounds(&label, source, &tape, &ast);
            if *name == "single" {
                assert_eq!(tokens, 65_536);
            }
            compare_artifacts(&label, source, idx == 0, &tape, &ast, true, tagged_kind);
        }
        store_evidence(&evidence, &format!("{id}.sygi"), &bytes);
        writeln!(ledger, "{name}\t{width}\t{size}\t{}\tmatched", bytes.len()).unwrap();
        println!(
            "{id} {size} source bytes, {} canonical bytes matched",
            bytes.len()
        );
    }
    store_evidence(&evidence, "replay.tsv", ledger.as_bytes());
}

const STUDENT_DISPLAY: &str = "Report été🙂été\nLabel scalars 7\nLabel palindrome true\n";

#[test]
fn vocabulary_composition_seeded() {
    if env::var_os("SYLE_VOCABULARY_EVIDENCE").is_none() {
        return;
    }
    let evidence = reference_dir("SYLE_VOCABULARY_EVIDENCE");
    let directories = ["SCAN", "PARSE", "ANALYZE", "LOWER"]
        .map(|name| reference_dir(&format!("SYLE_VOCABULARY_{name}")));
    let phrase =
        include_str!("../examples/evolution/bootstrap/expanded/acceptance/student-report.syl");
    let conventional = include_str!(
        "../examples/evolution/bootstrap/expanded/acceptance/student-report-conventional.syl"
    );
    let selector =
        include_bytes!("../examples/evolution/bootstrap/expanded/acceptance/selection.syl");
    let mut ledger = String::from("id\twidth\tallocated\texit_value\tstatus\n");
    for (width, profile) in TARGETS {
        let [scan, parse, analyze, lower] = load_vocabulary_tools(&directories, width, profile);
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
        let validate = |id: &str, source: &str, count: usize, total: i32, ledger: &mut String| {
            let units = vec![
                ("main.syl", source.as_bytes().to_vec()),
                ("selection.syl", selector.to_vec()),
            ];
            let bytes = vocabulary_compile(&frontend, id, &units, width, &evidence, FUEL)
                .unwrap_or_else(|e| panic!("{id} P{width}: {e:?}"));
            let actual = decode_text_ops_for_observation(&bytes).unwrap();
            let expected =
                reference(&units, profile).unwrap_or_else(|e| panic!("{id} P{width}: {e}"));
            compare(id, &actual, &expected);
            let observed = inject(&actual, 0);
            assert_eq!(observed, inject(&expected, 0), "{id} execution");
            assert_eq!(observed.0, total.to_string());
            assert_eq!(
                observed.1,
                format!(
                    "{STUDENT_DISPLAY}Passing students {count}\nCombined passing marks {total}\n"
                )
                .as_bytes()
            );
            let allocations = observed.2.iter().filter(|event| event.0 == 'A').count();
            for failure in 1..=allocations {
                let injected = inject(&actual, failure);
                assert_eq!(injected.0, "R006");
                assert_eq!(
                    injected,
                    inject(&expected, failure),
                    "{id} allocation {failure}"
                );
            }
            store_evidence(&evidence, &format!("{id}-p{width}.sygi"), &bytes);
            writeln!(ledger, "{id}\t{width}\t{allocations}\t{total}\tmatched").unwrap();
            canonical(&actual)
        };
        assert_eq!(
            validate("report-english", phrase, 2, 151, &mut ledger),
            validate("report-conventional", conventional, 2, 151, &mut ledger),
        );
        let mut state = 0x4345_2026_u32;
        let mut next = || {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            state
        };
        for seed in 0..64 {
            let marks: [i32; 5] = std::array::from_fn(|_| (next() % 121) as i32 - 10);
            let submitted: [bool; 5] = std::array::from_fn(|_| next() % 7 >= 2);
            let eligible: Vec<i32> = marks
                .into_iter()
                .zip(submitted)
                .filter_map(|(mark, ready)| (mark >= 60 && ready).then_some(mark))
                .collect();
            let source = phrase
                .replace("[82, 51, 96, -5, 69]", &format!("{marks:?}"))
                .replace("[true, true, false, true, true]", &format!("{submitted:?}"));
            validate(
                &format!("report-seed-{seed}"),
                &source,
                eligible.len(),
                eligible.iter().sum(),
                &mut ledger,
            );
        }
    }
    store_evidence(&evidence, "seeded-results.tsv", ledger.as_bytes());
}

#[test]
fn vocabulary_lower_rejects_invalid_markers() {
    if env::var_os("SYLE_VOCABULARY_EVIDENCE").is_none() {
        return;
    }
    let source_root = reference_dir("SYLE_VOCABULARY_MUTATION_INPUTS");
    let evidence = reference_dir("SYLE_VOCABULARY_EVIDENCE");
    let lower_root = reference_dir("SYLE_VOCABULARY_LOWER");
    let mut ledger = String::from("case\twidth\tdiagnostic\tpublished_bytes\n");
    for (width, _) in TARGETS {
        let lower = decode(&receipt_file(
            &lower_root,
            &format!("lower-p{width}"),
            "sygi",
        ))
        .unwrap();
        for (id, opcode, substitute) in [("square", 20u8, 1u16), ("unicode", 95u8, 0u16)] {
            let test = format!("{id}-p{width}");
            let source = receipt_file(&source_root, &test, "syms");
            let parsed = receipt_file(&source_root, &test, "sygr");
            let canonical = receipt_file(&source_root, &test, "sygi");
            let frames = parsed.windows(4).filter(|&magic| magic == b"SYER").count();
            assert!((1..=2).contains(&frames));
            let mut markers = Vec::new();
            for (at, _) in parsed
                .windows(4)
                .enumerate()
                .filter(|(_, marker)| *marker == b"SYER")
            {
                let count = usize::from(u16::from_le_bytes(
                    parsed[at + 10..at + 12].try_into().unwrap(),
                ));
                for row in (at + 12..at + 12 + 18 * count).step_by(18) {
                    if parsed[row] == opcode && parsed[row + 16..row + 18] == [1, 0] {
                        markers.push(row);
                    }
                }
            }
            let [row] = markers[..] else {
                panic!("one marked row expected in {test}");
            };
            let mut cases = vec![(String::from("baseline"), parsed.clone())];
            for (name, field, value) in [
                ("marker-cleared", 16, 0u16),
                ("inactive-ordinal", 16, 2),
                ("out-of-range-ordinal", 16, 65),
                ("wrong-callable", 10, substitute),
                ("wrong-arity", 12, 0),
            ] {
                let mut changed = parsed.clone();
                changed[row + field..row + field + 2].copy_from_slice(&value.to_le_bytes());
                cases.push((name.to_owned(), changed));
            }
            cases.push(("truncated".to_owned(), parsed[..parsed.len() - 1].to_vec()));
            cases.push(("version-suffix".to_owned(), parsed.clone()));
            for (name, tape) in cases {
                let mut snapshot = source.clone();
                if name == "version-suffix" {
                    let activation = b" version 1\n";
                    let index = snapshot
                        .windows(activation.len())
                        .position(|bytes| bytes == activation)
                        .unwrap();
                    snapshot[index + activation.len() - 1] = b'x';
                }
                let mut files = crate::test_observer::ByteFiles::from([
                    (
                        "entry::source".into(),
                        crate::test_observer::ByteFile::Input(snapshot),
                    ),
                    (
                        "entry::resolved".into(),
                        crate::test_observer::ByteFile::Input(tape),
                    ),
                    (
                        "entry::ir".into(),
                        crate::test_observer::ByteFile::Output(Vec::new()),
                    ),
                ]);
                let mut diagnostic = Vec::new();
                let observed = crate::test_observer::observe_resources_with_files_bounded(
                    &lower,
                    &mut &[][..],
                    &mut diagnostic,
                    &mut crate::test_observer::resources::Resources::default(),
                    &mut files,
                    FUEL,
                );
                let crate::test_observer::ByteFile::Output(bytes) =
                    files.remove("entry::ir").unwrap()
                else {
                    panic!("missing lower observation");
                };
                if name == "baseline" {
                    assert_eq!((observed.as_str(), diagnostic.len()), ("0", 0));
                    assert!(bytes == canonical, "{test} canonical baseline");
                } else {
                    assert_eq!(observed, "1", "{test}/{name}");
                    assert_eq!(diagnostic, b"ERROR B109 0 0 65535 65535\n", "{test}/{name}");
                    assert!(bytes.is_empty(), "{test}/{name} unpublished");
                    writeln!(ledger, "{id}-{name}\t{width}\tB109\t0").unwrap();
                }
            }
        }
    }
    store_evidence(&evidence, "lower-rejections.tsv", ledger.as_bytes());
}
