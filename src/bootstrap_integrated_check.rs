//! Differential tests of the SYL-044 source-backed compiler and typed console operations.
use super::*;
use crate::bootstrap_scanner_wire::decode_integrated_for_observation;
use crate::test_observer::{
    observe_resources, observe_resources_with_input_fault, resources::Resources,
};

#[path = "bootstrap_expression_check.rs"]
mod expressions;

fn component_sources(role: &str) -> Vec<(&'static str, Vec<u8>)> {
    let files: &[&str] = match role {
        "scan" => &["scan", "source-pages"],
        "parse" => &["parse", "phrases", "storage", "code-pages", "source-pages"],
        "analyze" => &[
            "analyze",
            "code-pages",
            "source-pages",
            "graph",
            "catalog",
            "storage",
            "vocabulary",
            "phrases",
        ],
        "lower" => &[
            "lower",
            "code-pages",
            "source-pages",
            "storage",
            "phrases",
            "vocabulary",
        ],
        _ => panic!("unknown compiler component {role}"),
    };
    files
        .iter()
        .map(|&name| {
            let folder = match name {
                "code-pages" | "source-pages" | "storage" => "scanner",
                "scan" | "phrases" | "vocabulary" => "expanded",
                _ => "integrated",
            };
            let basename = match name {
                "scan" => "scan.syl",
                "parse" => "parse.syl",
                "analyze" => "analyze.syl",
                "lower" => "lower.syl",
                "code-pages" => "code-pages.syl",
                "source-pages" => "source-pages.syl",
                "storage" => "storage.syl",
                "catalog" => "catalog.syl",
                "graph" => "graph.syl",
                "phrases" => "phrases.syl",
                "vocabulary" => "vocabulary.syl",
                _ => unreachable!(),
            };
            let bytes = fs::read(format!("examples/evolution/bootstrap/{folder}/{basename}"))
                .unwrap_or_else(|e| panic!("{role}/{basename}: {e}"));
            (basename, bytes)
        })
        .collect()
}

struct Case<'a> {
    id: &'a str,
    source: &'a str,
    input: &'a [u8],
    output: &'a [u8],
    result: &'a str,
}

fn observe_input(
    program: &Program,
    mut input: &[u8],
    allocation_failure: usize,
) -> (String, Vec<u8>, Vec<(char, i128)>, usize) {
    let mut stdout = Vec::new();
    let mut resources = Resources::default();
    resources.fail = allocation_failure;
    let result = observe_resources(program, &mut input, &mut stdout, &mut resources);
    (result, stdout, resources.events, input.len())
}

fn stages([scan, parse, analyze, lower]: &[Program; 4]) -> Frontend<'_> {
    Frontend {
        scan: Stage {
            program: scan,
            output: "entry::tokens",
        },
        parse: Stage {
            program: parse,
            output: "entry::parsed",
        },
        analyze: Stage {
            program: analyze,
            output: "entry::resolved",
        },
        lower: Stage {
            program: lower,
            output: "entry::ir",
        },
    }
}

fn evidence_dir() -> Option<PathBuf> {
    let evidence = PathBuf::from(env::var_os("SYLE_INTEGRATED_EVIDENCE")?);
    assert!(evidence.is_absolute() && evidence.is_dir());
    Some(evidence)
}

fn seed_components(profile: Profile) -> [Program; 4] {
    ["scan", "parse", "analyze", "lower"].map(|role| {
        reference(&component_sources(role), profile)
            .unwrap_or_else(|e| panic!("initial compiler {role}: {e}"))
    })
}

#[test]
fn integrated_owned_text_and_input_pipeline() {
    let Some(evidence) = evidence_dir() else {
        return;
    };
    let case_filter = env::var("SYLE_INTEGRATED_CASE").ok();
    let mut overlong = vec![b'x'; 65_537];
    overlong.extend_from_slice(b"\n4\n");
    let cases = [
        Case {
            id: "required",
            source: "Read number as Int\nRead flag as Bool\nRead label as Text\nDisplay number, flag, label\nYield scalarLength(label)",
            input: " +007\t\r\ntrue\n café🙂\n".as_bytes(),
            output: "7true café🙂\n".as_bytes(),
            result: "6",
        },
        Case {
            id: "optional-transfer",
            source: r#"Function pass(value: Option<Text>) returns Option<Text> Return value End function
text = "é🙂"
a = pass(Some of (text))
chosen = Match option a with Some word then word None then "none" End match
Set a to None of Text
Display chosen
Yield scalarLength(chosen)"#,
            input: b"",
            output: "é🙂\n".as_bytes(),
            result: "2",
        },
        Case {
            id: "recover-and-drain",
            source: r#"Function obtain() returns Result<Text> Return Read line as Text End read End function
first = obtain()
Display Match result first with Ok word then word Error code then "invalid" End match
second = Read line as Bool End read
Display Match result second with Ok flag then flag Error code then false End match
natural = Read line as Int End read
Yield Match result natural with Ok value then value Error code then -code End match"#,
            input: b"\xed\xa0\x80\r\ntrue\n-27",
            output: b"invalid\ntrue\n",
            result: "-27",
        },
        Case {
            id: "required-fault",
            source: "prior = \"live\"\nDisplay prior\nRead typed as Text\nYield 1",
            input: b"\xff\n",
            output: b"live\n",
            result: "R003",
        },
        Case {
            id: "shared-legacy-cursor",
            source: r#"number = 0
Read number as=7
Read label as Text
items = [0, 0]
For each mutable item in items do
    Read item
End for
Display number, " ", as, " ", label
Yield Sum of item for item in items End sum"#,
            input: " +001\ré\n".as_bytes(),
            output: b"",
            result: "R003",
        },
        Case {
            id: "shared-legacy-cursor-success",
            source: r#"number = 0
Read number as=7
Read label as Text
items = [0, 0]
For each mutable item in items do
    Read item
End for
Display number, " ", as, " ", label
Yield Sum of item for item in items End sum"#,
            input: " +001\r\né\n13\n-5".as_bytes(),
            output: "1 7 é\n".as_bytes(),
            result: "8",
        },
        Case {
            id: "legacy-copy-traversal",
            source: r#"items = [2, 3]
For each item at position in items do
    Read item
    Read position
    Display item + position
End for
Yield items[0]"#,
            input: b"4\n6\n7\n9",
            output: b"10\n16\n",
            result: "2",
        },
        Case {
            id: "lazy-stdin",
            source: r#"If false then
    Read ignored as Text
End if
value = if true then 5 else Match result Read line as Int End read with Ok item then item Error code then -code End match
Yield value"#,
            input: b"\xff\n",
            output: b"",
            result: "5",
        },
        Case {
            id: "overlong-text-drains-to-next-record",
            source: r#"first = Read line as Text End read
status = Match result first with Ok text then scalarLength(text) Error code then -code End match
Read following as Int
Display status
Yield following"#,
            input: &overlong,
            output: b"-4\n",
            result: "4",
        },
        Case {
            id: "explicit-owned-failure",
            source: r#"value = Failure of Text(-71)
code = Match result value with Ok word then scalarLength(word) Error reason then reason End match
Set value to Success of ("unused")
Yield code"#,
            input: b"",
            output: b"",
            result: "-71",
        },
    ];
    let mut ledger = String::from("case\twidth\tstatus\tallocation_faults\n");
    for (width, profile) in TARGETS {
        let initial = seed_components(profile);
        let frontend = stages(&initial);
        for case in &cases {
            if case_filter
                .as_deref()
                .is_some_and(|requested| requested != case.id)
            {
                continue;
            }
            let id = format!("{}-p{width}", case.id);
            let units = [("main.syl", case.source.as_bytes().to_vec())];
            let production = reference(&units, profile).unwrap_or_else(|e| panic!("{id}: {e}"));
            let bytes = vocabulary_compile(&frontend, case.id, &units, width, &evidence, FUEL)
                .unwrap_or_else(|e| panic!("{id}: {e:?}"));
            let actual =
                decode_integrated_for_observation(&bytes).unwrap_or_else(|e| panic!("{id}: {e}"));
            compare(&id, &actual, &production);
            let trace = observe_input(&actual, case.input, 0);
            assert_eq!(
                (trace.0.as_str(), trace.1.as_slice()),
                (case.result, case.output),
                "{id}"
            );
            assert_eq!(trace, observe_input(&production, case.input, 0), "{id}");
            let allocations = trace.2.iter().filter(|event| event.0 == 'A').count();
            for fail in 1..=allocations {
                let trace = observe_input(&actual, case.input, fail);
                assert_eq!(trace.0, "R006", "{id} allocation {fail}");
                assert_eq!(trace, observe_input(&production, case.input, fail), "{id}");
            }
            store_evidence(&evidence, &format!("{id}.sygi"), &bytes);
            writeln!(ledger, "{}\t{width}\tmatched\t{allocations}", case.id).unwrap();
        }
    }
    store_evidence(&evidence, "typed-input.tsv", ledger.as_bytes());
}

#[test]
fn integrated_lower_rejects_legacy_target_substitution() {
    let Some(evidence) = evidence_dir() else {
        return;
    };
    let source = r#"outer = [0]
inner = [0]
For each mutable first in outer do
    For each mutable second in inner do
        Read second
    End for
End for
Yield inner[0]"#;
    let units = [("main.syl", source.as_bytes().to_vec())];
    for (width, profile) in TARGETS {
        let initial = seed_components(profile);
        let frontend = stages(&initial);
        let role = "legacy-source-identity";
        let id = format!("{role}-p{width}");
        vocabulary_compile(&frontend, role, &units, width, &evidence, FUEL)
            .unwrap_or_else(|e| panic!("{id}: {e:?}"));
        let mut resolved = receipt_file(&evidence, &id, "sygr");
        assert_eq!(&resolved[..8], &[b'S', b'Y', b'G', b'R', 10, width, 1, 1]);
        let path_length = usize::from(u16::from_le_bytes(resolved[8..10].try_into().unwrap()));
        let frame = 8 + 12 + path_length;
        let rows = usize::from(u16::from_le_bytes(
            resolved[frame + 10..frame + 12].try_into().unwrap(),
        ));
        let start = frame + 12;
        let access = resolved[start..start + rows * 18]
            .as_chunks::<18>()
            .0
            .iter()
            .position(|row| row[0] == 99)
            .unwrap();
        let field = start + access * 18 + 10;
        assert_eq!(&resolved[field..field + 2], &3u16.to_le_bytes());
        resolved[field..field + 2].copy_from_slice(&2u16.to_le_bytes());
        let pack = pack(&units);
        let rejected = frontend
            .lower
            .run(&[("entry::source", &pack), ("entry::resolved", &resolved)])
            .expect_err(&id);
        assert!(rejected.starts_with("ERROR B109 "), "{id}: {rejected}");
    }
}

#[test]
fn integrated_typed_stream_fault_cleanup() {
    let Some(evidence) = evidence_dir() else {
        return;
    };
    let source = r#"Function readReport(stopEarly: Bool) returns Text
    Read prefix as Text
    Display prefix
    If stopEarly then Return prefix End if
    response = Read line as Text End read
    Return Match result response with Ok body then "selected" Error code then "rejected" End match
End function
Read early as Bool
result = readReport(early)
Display result
Yield 0"#;
    let units = [("main.syl", source.as_bytes().to_vec())];
    let initial_input = b"false\nvisible\n";
    let mut input = initial_input.to_vec();
    input.extend(std::iter::repeat_n(b'x', 65_540));
    input.extend_from_slice(b"\nlast\n");
    let mut ledger = String::from("case\twidth\tstatus\n");
    for (width, profile) in TARGETS {
        let initial = seed_components(profile);
        let frontend = stages(&initial);
        let id = format!("stdin-fault-p{width}");
        let production = reference(&units, profile).unwrap();
        let bytes = vocabulary_compile(&frontend, "stdin-fault", &units, width, &evidence, FUEL)
            .unwrap_or_else(|e| panic!("{id}: {e:?}"));
        let candidate = decode_integrated_for_observation(&bytes).unwrap();
        compare(&id, &candidate, &production);
        for offset in [initial_input.len() + 5, initial_input.len() + 65_538] {
            let outcomes = [&candidate, &production].map(|program| {
                let mut stdout = Vec::new();
                let mut heap = Resources::default();
                let state = observe_resources_with_input_fault(
                    program,
                    &input,
                    offset,
                    &mut stdout,
                    &mut heap,
                );
                (state, stdout, heap.events)
            });
            assert_eq!(outcomes[0], outcomes[1], "{id} at byte {offset}");
            assert_eq!(outcomes[0].0, "R004");
            assert_eq!(outcomes[0].1, b"visible\n");
            assert!(
                outcomes[0].2.iter().any(|event| event.0 == 'F'),
                "{id} prefix owner cleanup"
            );
        }
        let start = initial_input.len();
        let exact = [
            &initial_input[..],
            &input[start..start + 65_536],
            &b"\r\nlast\n"[..],
        ]
        .concat();
        let trace = observe_input(&candidate, &exact, 0);
        assert_eq!(trace, observe_input(&production, &exact, 0));
        assert_eq!(
            (trace.0.as_str(), trace.1.as_slice()),
            ("0", b"visible\nselected\n".as_slice())
        );
        assert_eq!(trace.3, 5);
        assert_eq!(trace.2.iter().filter(|event| event.0 == 'F').count(), 3);
        let early_input = b"true\nvisible\n\xff\n";
        let trace = observe_input(&candidate, early_input, 0);
        assert_eq!(trace, observe_input(&production, early_input, 0));
        assert_eq!(
            (trace.0.as_str(), trace.1.as_slice(), trace.3),
            ("0", b"visible\nvisible\n".as_slice(), 2)
        );
        writeln!(ledger, "R004-during-record-and-drain\t{width}\tmatched").unwrap();
        writeln!(
            ledger,
            "exact-text-record-and-Match-cleanup\t{width}\tmatched"
        )
        .unwrap();
    }
    store_evidence(&evidence, "stream-faults.tsv", ledger.as_bytes());
}

#[test]
fn integrated_ownership_and_input_diagnostics() {
    let Some(evidence) = evidence_dir() else {
        return;
    };
    let cases = [
        (
            "owned-after-match",
            r#"value = Some of ("live")
displayed = Match option value with Some word then scalarLength(word) None then 0 End match
other = value
Yield displayed"#,
            "G015",
        ),
        (
            "transferred-in-arm",
            r#"word = "live"
selector = None of Int
chosen = Match option selector with Some item then word None then "fallback" End match
Display word
Yield 0"#,
            "G015",
        ),
        (
            "missing-read-close",
            "result = Read line as Text End Read Yield 0",
            "G006",
        ),
        (
            "duplicate-read-binding",
            "prior = 2 Read prior as Int Yield 0",
            "G009",
        ),
        ("unexpected-read-kind", "Read name as Array Yield 0", "G006"),
        (
            "legacy-bool-target",
            "flag = true Read flag Yield 0",
            "G005",
        ),
        (
            "nested-owned-type",
            "Function f(v: Option<Option<Text>>) returns Int Return 0 End function Yield 0",
            "G006",
        ),
    ];
    let mut ledger = String::from("case\twidth\tdiagnostic\n");
    for (width, profile) in TARGETS {
        let initial = seed_components(profile);
        let frontend = stages(&initial);
        for (case, source, code) in cases {
            let id = format!("{case}-p{width}");
            let units = [("main.syl", source.as_bytes().to_vec())];
            let expected = reference(&units, profile).expect_err(&id);
            assert_eq!(expected.diagnostic.code, code, "{id}");
            let (stage, report) =
                vocabulary_compile(&frontend, case, &units, width, &evidence, FUEL).expect_err(&id);
            compare_native_diagnostic(&id, &format!("{stage}\n{report}1\n"), &expected.diagnostic);
            store_evidence(&evidence, &format!("{id}.diag"), report.as_bytes());
            writeln!(ledger, "{case}\t{width}\t{code}").unwrap();
        }
    }
    store_evidence(&evidence, "typed-diagnostics.tsv", ledger.as_bytes());
}

#[test]
fn integrated_student_intake() {
    let Some(evidence) = evidence_dir() else {
        return;
    };
    let sources = [
        (
            "main.syl",
            include_bytes!(
                "../examples/evolution/bootstrap/integrated/acceptance/student-intake.syl"
            )
            .to_vec(),
        ),
        (
            "selection.syl",
            include_bytes!("../examples/evolution/bootstrap/integrated/acceptance/selection.syl")
                .to_vec(),
        ),
    ];
    for (width, profile) in TARGETS {
        let initial = seed_components(profile);
        let frontend = stages(&initial);
        let bytes = vocabulary_compile(&frontend, "intake", &sources, width, &evidence, FUEL)
            .unwrap_or_else(|e| panic!("intake P{width}: {e:?}"));
        let actual = decode_integrated_for_observation(&bytes).unwrap();
        let production = reference(&sources, profile).unwrap();
        compare("student intake", &actual, &production);
        for (input, output, exit) in [
            (
                "été🙂été\r\n60\nfalse\n".as_bytes(),
                "Report été🙂été\nLabel scalars 7\nPassing marks 151\n".as_bytes(),
                "151",
            ),
            (
                b"\xff\n60\ntrue",
                b"Report unavailable\nLabel scalars 11\nPassing marks 247\n".as_slice(),
                "247",
            ),
        ] {
            let trace = observe_input(&actual, input, 0);
            assert_eq!((trace.0.as_str(), trace.1.as_slice()), (exit, output));
            assert_eq!(trace, observe_input(&production, input, 0));
        }
        store_evidence(&evidence, &format!("intake-p{width}.sygi"), &bytes);
    }
}

#[test]
fn integrated_seeded_composition() {
    let Some(evidence) = evidence_dir() else {
        return;
    };
    let mut sequence = 0x44fa_e915_u32;
    let generated: Vec<_> = (0..64)
        .map(|ordinal| {
            sequence = sequence.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (ordinal, sequence)
        })
        .collect();
    let mut ledger = String::from("case\twidth\tstatus\tallocation_faults\n");
    for (width, profile) in TARGETS {
        let initial = seed_components(profile);
        let frontend = stages(&initial);
        for &(ordinal, seed) in &generated {
            let case = format!("seed-{ordinal:02}");
            let id = format!("{case}-p{width}");
            let first = seed % 79;
            let second = (seed >> 8) % 79;
            let label = ["café", "été🙂été", "漢字", "e\u{301}"][ordinal % 4];
            let valid = ordinal % 3 != 0;
            let input = if valid {
                format!("{label}\r\n").into_bytes()
            } else {
                vec![0xff, b'\n']
            };
            let source = format!(
                r#"Function select<T>(first: T, second: T, useFirst: Bool) returns T
Return if useFirst then first else second
End function
Function wrap(value: Result<Text>) returns Option<Text>
text = Match result value with Ok word then word Error code then "invalid" End match
Return Some of (text)
End function
choice = wrap(Read line as Text End read)
label = Match option choice with Some word then word None then "missing" End match
marks = [{first}, {second}]
flags = [true, false]
selected = Collect of marks[position] for flag at position in flags where select(flag, false, true) End collect
Display label
Yield Sum of score for score in selected End sum"#
            );
            let units = [("main.syl", source.into_bytes())];
            let production = reference(&units, profile).unwrap_or_else(|e| panic!("{id}: {e}"));
            let bytes = vocabulary_compile(&frontend, &case, &units, width, &evidence, FUEL)
                .unwrap_or_else(|e| panic!("{id}: {e:?}"));
            let candidate =
                decode_integrated_for_observation(&bytes).unwrap_or_else(|e| panic!("{id}: {e}"));
            compare(&id, &candidate, &production);
            let trace = observe_input(&candidate, &input, 0);
            let expected_label = if valid { label } else { "invalid" };
            assert_eq!(trace.0, first.to_string(), "{id}");
            assert_eq!(trace.1, format!("{expected_label}\n").into_bytes(), "{id}");
            assert_eq!(trace, observe_input(&production, &input, 0), "{id}");
            let faults = trace.2.iter().filter(|event| event.0 == 'A').count();
            for failure in 1..=faults {
                let trace = observe_input(&candidate, &input, failure);
                assert_eq!(trace.0, "R006", "{id} allocation {failure}");
                assert_eq!(trace, observe_input(&production, &input, failure), "{id}");
            }
            writeln!(ledger, "{case}\t{width}\tmatched\t{faults}").unwrap();
        }
    }
    store_evidence(&evidence, "typed-seeds.tsv", ledger.as_bytes());
}

#[test]
fn integrated_compiler_source_replay() {
    let Some(evidence) = evidence_dir() else {
        return;
    };
    let Ok(width) = env::var("SYLE_INTEGRATED_SELF_WIDTH") else {
        return;
    };
    let (width, profile) = TARGETS
        .into_iter()
        .find(|(n, _)| n.to_string() == width)
        .unwrap();
    let roles = ["scan", "parse", "analyze", "lower"];
    let projects = roles.map(component_sources);
    let initial = std::array::from_fn(|i| {
        reference(&projects[i], profile)
            .unwrap_or_else(|e| panic!("initial compiler {}: {e}", roles[i]))
    });
    let frontend = stages(&initial);
    let mut ledger = String::from("role\twidth\tsource_bytes\timage_bytes\tstatus\n");
    for (i, name) in roles.into_iter().enumerate() {
        let units = &projects[i];
        let id = format!("{name}-p{width}");
        let image = vocabulary_compile(&frontend, name, units, width, &evidence, 24_000_000_000)
            .unwrap_or_else(|e| panic!("{id}: {e:?}"));
        let actual =
            decode_integrated_for_observation(&image).unwrap_or_else(|e| panic!("{id}: {e}"));
        compare(&id, &actual, &initial[i]);
        store_evidence(&evidence, &format!("{id}.sygi"), &image);
        let source_size: usize = units.iter().map(|(_, bytes)| bytes.len()).sum();
        writeln!(
            ledger,
            "{name}\t{width}\t{source_size}\t{}\tmatched",
            image.len()
        )
        .unwrap();
        eprintln!("{id} complete source matched ({} image bytes)", image.len());
    }
    store_evidence(&evidence, "compiler-sources.tsv", ledger.as_bytes());
}

#[test]
fn integrated_capacity_replay() {
    let Some(evidence) = evidence_dir() else {
        return;
    };
    let Ok(requested) = env::var("SYLE_INTEGRATED_CAPACITY_WIDTH") else {
        return;
    };
    let (width, profile) = TARGETS
        .into_iter()
        .find(|(n, _)| n.to_string() == requested)
        .unwrap();
    let fixture = reference_dir("SYLE_INTEGRATED_CAPACITY_FIXTURES");
    let before = reference_dir("SYLE_INTEGRATED_CAPACITY_BASELINE");
    let initial = seed_components(profile);
    let frontend = stages(&initial);
    let mut ledger = String::from("case\twidth\tunits\tsource_bytes\timage_bytes\tstatus\n");
    for (case, count) in [("single", 1), ("aggregate", 4)] {
        let id = format!("{case}-p{width}");
        let snapshot = receipt_file(&fixture, &id, "syms");
        let units: Vec<_> = tagged_replay::ordered_units(&snapshot)
            .into_iter()
            .map(|(name, bytes)| (name, bytes.to_vec()))
            .collect();
        assert_eq!(units.len(), count);
        assert!(
            units
                .iter()
                .all(|(_, bytes)| bytes.len() == 2 * 1024 * 1024)
        );
        let image = vocabulary_compile(&frontend, case, &units, width, &evidence, 24_000_000_000)
            .unwrap_or_else(|e| panic!("{id}: {e:?}"));
        assert!(image.len() <= 16 * 1024 * 1024);
        let previous =
            decode_text_ops_for_observation(&receipt_file(&before, &id, "sygi")).unwrap();
        let actual =
            decode_integrated_for_observation(&image).unwrap_or_else(|e| panic!("{id}: {e}"));
        let production = reference(&units, profile).unwrap_or_else(|e| panic!("{id}: {e}"));
        compare(&id, &actual, &previous);
        compare(&id, &actual, &production);
        assert_eq!(snapshot, receipt_file(&evidence, &id, "syms"));
        store_evidence(&evidence, &format!("{id}.sygi"), &image);
        writeln!(
            ledger,
            "{case}\t{width}\t{count}\t{}\t{}\tmatched",
            count * 2 * 1024 * 1024,
            image.len(),
        )
        .unwrap();
        eprintln!("{id} exact source capacity matched at {count} units");
    }
    store_evidence(&evidence, "capacity.tsv", ledger.as_bytes());
}
