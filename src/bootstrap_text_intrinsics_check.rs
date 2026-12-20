//! Differential observation of ordinary Text calls in the SYL-043 v13 profile.
use super::*;
use crate::bootstrap_scanner_wire::decode_text_ops_for_observation;

type Units = Vec<(&'static str, Vec<u8>)>;

struct ExecutionCase {
    id: &'static str,
    units: Units,
    result: &'static str,
    stdout: &'static str,
    allocations: usize,
}

fn entry(source: &str) -> Units {
    vec![("main.syl", source.as_bytes().to_vec())]
}

fn executions() -> Vec<ExecutionCase> {
    let mut cases: Vec<_> = [
        (
            "all-intrinsics",
            r#"original = "é🙂é"
decomposed = "é🙂é"
needle = "🙂"
copied = clone(original)
joined = concat(copied, needle)
mirrored = reverseText(decomposed)
Display byteLength(original), " ", scalarLength(original), " ", scalarLength(decomposed)
Display textEquals(original, decomposed), " ", textEquals(original, copied)
Display isPalindrome(original), " ", isPalindrome(decomposed)
Display mirrored
Display joined
position = Match option textIndexOf(original, needle) with Some found then found None then -1 End match
point = Match option codePointAt(original, position) with Some scalar then scalar None then -1 End match
Display position, " ", point
Yield scalarLength(joined)"#,
            "4",
            "8 3 5\nfalse true\ntrue false\n\u{301}e🙂\u{301}e\né🙂é🙂\n1 128578\n",
            6,
        ),
        (
            "scalar-edges",
            r#"empty = ""
supplementary = "😀"
haystack = "a🙂🙂🙂"
overlap = "🙂🙂"
missing = "é"
Display byteLength(empty), " ", scalarLength(empty), " ", isPalindrome(empty)
Display Match option textIndexOf(empty, empty) with Some found then found None then -1 End match
Display Match option textIndexOf(haystack, empty) with Some found then found None then -1 End match
Display Match option textIndexOf(haystack, overlap) with Some found then found None then -1 End match
Display Match option textIndexOf(haystack, missing) with Some found then found None then -1 End match
Display Match option codePointAt(empty, 0) with Some scalar then scalar None then -1 End match
Display Match option codePointAt(supplementary, -1) with Some scalar then scalar None then -1 End match
Display Match option codePointAt(supplementary, 1) with Some scalar then scalar None then -1 End match
Display "empty owners ", clone(empty), concat(empty, empty), reverseText(empty)
Yield Match option codePointAt(supplementary, 0) with Some scalar then scalar None then -1 End match"#,
            "128512",
            "0 0 true\n0\n0\n1\n-1\n-1\n-1\n-1\nempty owners \n",
            8,
        ),
        (
            "forwarded-loans-and-skipped-branch",
            r#"Function duplicate(value: borrow Text) returns Text
    If textEquals(value, value) then Return concat(value, value) End if
    Return reverseText(value)
End function
Function relay(value: borrow Text) returns Text
    Return duplicate(value)
End function
source = "é🙂"
If false then
    Display clone(source)
    Display reverseText(source)
End if
owned = relay(source)
Set source to reverseText(source)
Display owned, " ", source
Yield byteLength((source))"#,
            "6",
            "é🙂é🙂 🙂é\n",
            3,
        ),
        (
            "local-callable-and-value-shadowing",
            r#"Function scalarLength(value: Int) returns Int
    Return value + 2
End function
scalarLength = 7
byteLength = 3
source = "é"
Display scalarLength(scalarLength)
Display byteLength, " ", byteLength(source)
Yield scalarLength(5)"#,
            "7",
            "9\n3 2\n",
            1,
        ),
        (
            "streamed-allocations",
            r#"word = "é🙂"
Display "clone ", clone(word), " reverse ", reverseText(word), " concat ", concat(word, word)
Yield 4"#,
            "4",
            "clone é🙂 reverse 🙂é concat é🙂é🙂\n",
            4,
        ),
        (
            "index-argument-fault",
            r#"Function show(value: borrow Text) returns Int
    Display value
    Return 1
End function
word = "é"
Display "before ", Match option codePointAt(word, show(word) / 0) with Some scalar then scalar None then -1 End match
Yield 0"#,
            "R002",
            "before é\n",
            1,
        ),
    ]
    .into_iter()
    .map(|(id, source, result, stdout, allocations)| ExecutionCase {
        id,
        units: entry(source),
        result,
        stdout,
        allocations,
    })
    .collect();

    let capacity = format!(
        "word = \"🙂\"\n{}Display byteLength(word)\nDisplay \"overflow \", concat(word, word)\nYield 0",
        "Set word to concat(word, word)\n".repeat(14)
    );
    cases.push(ExecutionCase {
        id: "concat-capacity-fault",
        units: entry(&capacity),
        result: "R008",
        stdout: "65536\noverflow ",
        allocations: 15,
    });

    let mut units = entry(
        r#"Import "words.syl" as words
needle = "🙂"
first = words::findAndCopy(9, needle, "a🙂")
second = words::findAndCopy(false, needle, "🙂é")
Display reverseText(first), " ", second
Yield words::reverseText(5)"#,
    );
    units.push((
        "words.syl",
        r#"Export Function findAndCopy<T>(key: T, needle: borrow Text, input: Text) returns Text
    position = Match option textIndexOf(input, needle) with Some found then found None then -1 End match
    Display key, " ", position
    Return clone(input)
End function
Export Function reverseText(value: Int) returns Int
    Return value + 4
End function"#
            .as_bytes()
            .to_vec(),
    ));
    cases.push(ExecutionCase {
        id: "imported-generic-intrinsics-and-qualified-shadow",
        units,
        result: "9",
        stdout: "9 1\nfalse 0\n🙂a 🙂é\n",
        allocations: 6,
    });

    cases.push(ExecutionCase {
        id: "unicode-search",
        units: vec![(
            "unicode-search.syl",
            include_bytes!(
                "../examples/evolution/bootstrap/expanded/acceptance/unicode-search.syl"
            )
            .to_vec(),
        )],
        result: "7",
        stdout: "First match 3\nCode point 128578\nPalindrome true\nUTF-8 bytes 14\nété🙂été\n",
        allocations: 3,
    });
    cases
}

fn diagnostics() -> Vec<(&'static str, Units, &'static str)> {
    let mut cases: Vec<_> = [
        ("wrong-arity-zero", "Yield byteLength()", "G005"),
        (
            "wrong-arity-extra",
            "word = \"é\"\nDisplay concat(word, word, word)\nYield 0",
            "G005",
        ),
        ("wrong-first-type", "Display clone(true)\nYield 0", "G005"),
        (
            "wrong-index-type",
            "word = \"é\"\npoint = codePointAt(word, false)\nYield 0",
            "G005",
        ),
        (
            "wrong-second-text-type",
            "word = \"é\"\nposition = textIndexOf(word, 1)\nYield 0",
            "G005",
        ),
        (
            "type-failure-before-temporary-loan",
            "point = codePointAt(\"é\", false)\nYield 0",
            "G005",
        ),
        (
            "literal-borrow",
            "Display reverseText(\"é\")\nYield 0",
            "G017",
        ),
        (
            "call-result-borrow",
            r#"Function make() returns Text
    Return "é"
End function
Display clone(make())
Yield 0"#,
            "G017",
        ),
        (
            "moved-owner-borrow",
            "word = \"é\"\nmoved = word\nYield scalarLength(word)",
            "G017",
        ),
        (
            "index-invalidates-earlier-loan",
            r#"Function consume(value: Text) returns Int
    Return 0
End function
word = "é"
point = codePointAt(word, consume(word))
Yield 0"#,
            "G017",
        ),
        (
            "lazy-index-invalidates-earlier-loan",
            r#"Function consume(value: Text) returns Int
    Return 0
End function
word = "é"
point = codePointAt(word, if false then consume(word) else 0)
Yield 0"#,
            "G017",
        ),
        (
            "shadowed-builtin-wrong-arity",
            r#"Function concat(value: Int) returns Int
    Return value
End function
word = "é"
Display concat(word, word)
Yield 0"#,
            "G005",
        ),
        (
            "shadowed-builtin-wrong-type",
            r#"Function scalarLength(value: Bool) returns Int
    Return 0
End function
word = "é"
Yield scalarLength(word)"#,
            "G005",
        ),
        (
            "case-sensitive-intrinsic",
            "word = \"é\"\nYield ScalarLength(word)",
            "G001",
        ),
        (
            "unknown-qualified-alias",
            "word = \"é\"\nYield tools::byteLength(word)",
            "G001",
        ),
    ]
    .into_iter()
    .map(|(id, source, code)| (id, entry(source), code))
    .collect();
    let mut units = entry(
        r#"Import "tools.syl" as tools
word = "é"
Yield tools::byteLength(word)"#,
    );
    units.push((
        "tools.syl",
        b"Export Function unrelated() returns Int Return 0 End function".to_vec(),
    ));
    cases.push(("unknown-qualified-builtin", units, "G001"));
    cases
}

fn check_execution(
    case: &ExecutionCase,
    program: &Program,
) -> (String, Vec<u8>, Vec<(char, i128)>) {
    let actual = inject(program, 0);
    assert_eq!(
        (actual.0.as_str(), actual.1.as_slice()),
        (case.result, case.stdout.as_bytes()),
        "{} explicit oracle",
        case.id
    );
    assert_eq!(
        actual.2.iter().filter(|event| event.0 == 'A').count(),
        case.allocations,
        "{} successful allocations",
        case.id
    );
    actual
}

#[test]
fn text_intrinsics_reference_oracles() {
    let executions = executions();
    let diagnostics = diagnostics();
    for (width, profile) in TARGETS {
        for case in &executions {
            let program = reference(&case.units, profile)
                .unwrap_or_else(|e| panic!("{} P{width}: {e}", case.id));
            check_execution(case, &program);
        }
        for (id, units, code) in &diagnostics {
            let error = reference(units, profile).expect_err(id);
            assert_eq!(error.source, Path::new(units[0].0), "{id} P{width}");
            assert_eq!(error.diagnostic.code, *code, "{id} P{width}: {error}");
        }
    }
}

#[test]
fn text_intrinsics_match_production() {
    if env::var_os("SYLE_TEXT_OPS_LOWER_RECEIPTS").is_none() {
        return;
    }
    let syntax = reference_dir("SYLE_TEXT_SYNTAX_RECEIPTS");
    let analyzer = reference_dir("SYLE_TEXT_OPS_ANALYZER_RECEIPTS");
    let lowerer = reference_dir("SYLE_TEXT_OPS_LOWER_RECEIPTS");
    let evidence = reference_dir("SYLE_TEXT_OPS_EVIDENCE");
    let executions = executions();
    let diagnostics = diagnostics();
    let mut ledger =
        String::from("id\twidth\tresult\tdisplay_hex\tallocation_failures_checked\timage_bytes\n");
    let mut mismatches = Vec::new();

    for (width, profile) in TARGETS {
        let [scan, parse, analyze, lower] = std::array::from_fn(|i| {
            let dirs = [&syntax, &syntax, &analyzer, &lowerer];
            load_compiler(dirs[i], SELF_SOURCES[i], width, profile)
        });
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

        for case in &executions {
            let id = format!("{}-p{width}", case.id);
            if catch_unwind(AssertUnwindSafe(|| {
                let expected =
                    reference(&case.units, profile).unwrap_or_else(|e| panic!("{id}: {e}"));
                let image = frontend
                    .compile_with(&id, &case.units, width, false, tagged_kind)
                    .unwrap_or_else(|e| panic!("{id}: {e:?}"));
                assert_eq!(&image[..5], b"SYGI\x0d", "{id} wire version");
                let actual =
                    decode_text_ops_for_observation(&image).unwrap_or_else(|e| panic!("{id}: {e}"));
                compare(&id, &actual, &expected);
                let observed = check_execution(case, &actual);
                assert_eq!(observed, inject(&expected, 0), "{id} resource trace");

                for failure in 1..=case.allocations {
                    let trial = inject(&actual, failure);
                    assert_eq!(trial.0, "R006", "{id} allocation {failure}");
                    assert_eq!(
                        trial,
                        inject(&expected, failure),
                        "{id} allocation {failure}"
                    );
                }

                let mut hex = String::new();
                for byte in observed.1 {
                    write!(hex, "{byte:02x}").unwrap();
                }
                store_evidence(&evidence, &format!("{id}.sygi"), &image);
                store_evidence(&evidence, &format!("{id}.syms"), &pack(&case.units));
                writeln!(
                    ledger,
                    "{}\t{width}\t{}\t{hex}\t{}\t{}",
                    case.id,
                    case.result,
                    case.allocations,
                    image.len()
                )
                .unwrap();
            }))
            .is_err()
            {
                mismatches.push(id);
            }
        }

        for (case, units, code) in &diagnostics {
            let id = format!("{case}-p{width}");
            if catch_unwind(AssertUnwindSafe(|| {
                let error = reference(units, profile).expect_err(&id);
                assert_eq!(error.source, Path::new(units[0].0), "{id}");
                assert_eq!(error.diagnostic.code, *code, "{id}: {error}");
                let (stage, report) = frontend
                    .compile_with(&id, units, width, false, tagged_kind)
                    .expect_err(&id);
                store_evidence(&evidence, &format!("{id}.stdout"), report.as_bytes());
                compare_native_diagnostic(&id, &format!("{stage}\n{report}1\n"), &error.diagnostic);
                if error.diagnostic.related.is_none() {
                    assert_eq!(
                        report
                            .split_ascii_whitespace()
                            .skip(5)
                            .take(2)
                            .collect::<Vec<_>>(),
                        ["65535", "65535"],
                        "{id} related span"
                    );
                }
                store_evidence(&evidence, &format!("{id}.syms"), &pack(units));
                writeln!(ledger, "{case}\t{width}\t{code}\t\t0\t0").unwrap();
            }))
            .is_err()
            {
                mismatches.push(id);
            }
        }
    }

    store_evidence(&evidence, "observations.tsv", ledger.as_bytes());
    assert!(
        mismatches.is_empty(),
        "Text intrinsic differences: {mismatches:?}"
    );
}
