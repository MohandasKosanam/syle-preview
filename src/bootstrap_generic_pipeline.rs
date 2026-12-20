//! Executes source-observed Stage C output with the independent typed oracle.
use super::*;
use crate::bootstrap_scanner_wire::decode_generics_for_observation;

#[test]
fn generic_pipeline_matches_production() {
    if env::var_os("SYLE_GENERIC_LOWER_RECEIPTS").is_none() {
        return;
    }
    let dirs = [
        "SYLE_GENERIC_PARSER_TAGGED_TOOLS",
        "SYLE_GENERIC_PARSER_PREDECESSOR",
        "SYLE_GENERIC_ANALYZER_RECEIPTS",
        "SYLE_GENERIC_LOWER_RECEIPTS",
    ]
    .map(reference_dir);
    let evidence = reference_dir("SYLE_GENERIC_PIPELINE_EVIDENCE");
    let mut rows = String::from("id\twidth\tresult\tdisplay_hex\timage_bytes\n");
    let lib = b"Export Function choose<T>(first:T, second:T, takeFirst:Bool) returns T
Return if takeFirst then first else second
End function
Export Function same<U>(left:U, right:U) returns Bool
Return left == right
End function
";
    let mut programs = vec![
        ("generic-contextual-binder".to_owned(), vec![("main.syl", b"  \nFunction echo<End>(value: End) returns End
function = value
Return function
End function
Yield echo(5)".to_vec())], "5".to_owned(), vec![]),
        ("generic-import".to_owned(), vec![
            ("main.syl", b"Import \"selection.syl\" as selection
guard = selection::choose(true, false, true)
score = selection::choose(72, 54, guard)
Display selection::same(score, 72)
Yield score".to_vec()),
            ("selection.syl", lib.to_vec()),
        ], "72".to_owned(), b"true\n".to_vec()),
        ("generic-recursion".to_owned(), vec![("main.syl", b"Function last<T>(value:T, alternate:T, remaining:Int) returns T
Return if remaining == 0 then value else last(alternate, value, remaining - 1)
End function
Display last(false, true, 3)
Yield last(14, 25, 4)".to_vec())], "14".to_owned(), b"true\n".to_vec()),
        ("generic-literals-and-tagged".to_owned(), vec![("main.syl", b"Function note<T>(value:T, code:Result<Int>) returns T
Display \"application code \", Match result code with Ok id then id Error failure then failure End match
Return value
End function
saved = Failure of Int(-4)
Display note(false, saved)
Yield note(5, saved)".to_vec())], "5".to_owned(), b"application code -4\nfalse\napplication code -4\n".to_vec()),
    ];
    programs.push((
        "app-student-evaluation".to_owned(),
        vec![
            (
                "main.syl",
                include_bytes!(
                    "../examples/evolution/bootstrap/expanded/acceptance/student-evaluation.syl"
                )
                .to_vec(),
            ),
            (
                "selection.syl",
                include_bytes!("../examples/evolution/bootstrap/expanded/acceptance/selection.syl")
                    .to_vec(),
            ),
        ],
        "151".to_owned(),
        b"Passing students 2\nCombined passing marks 151\n".to_vec(),
    ));
    let binder = "X".repeat(4097);
    let source = format!(
        "Function identity<{binder}>(value:{binder}) returns {binder} Return value End function Yield identity(14)"
    );
    programs.push((
        "generic-long-binder".to_owned(),
        vec![("main.syl", source.into_bytes())],
        "14".to_owned(),
        vec![],
    ));
    let mut seed = 0x4300_00c5_u32;
    let mut seeded_sources = BTreeSet::new();
    for case in 0u32..64 {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let left = seed >> 12;
        let right = case + 1;
        let guard = case / 4 % 2 == 0;
        let (src, result) = match case % 4 {
            0 => (
                format!(
                    "Function choose<T>(first:T, second:T, takeFirst:Bool) returns T\nReturn if takeFirst then first else second\nEnd function\nselected = choose(true, false, {guard})\nYield choose({left}, {right}, selected)"
                ),
                if guard { left } else { right },
            ),
            1 => (
                format!(
                    "Function countCopies<T>(left:T, right:T) returns Int\nvalues = [left, right]\nReturn Count elements for elementValue in values where elementValue == left End count\nEnd function\nYield countCopies(false, {guard}) + countCopies({left}, {right})"
                ),
                u32::from(!guard) + u32::from(left == right) + 2,
            ),
            2 => (
                format!(
                    "Function get<T>(key:T, expected:T, values:borrow Array<Int>) returns Int\nReturn if key == expected then values[0] else 0\nEnd function\nitems = [{left}]\nYield get({guard}, true, items) + get({right}, {right}, items)"
                ),
                if guard { 2 * left } else { left },
            ),
            _ => (
                format!(
                    "Function decide<T>(key:T, expected:T) returns Option<Bool>\nReturn if key == expected then Some of (true) else None of Bool\nEnd function\nfirst = decide({left}, {right})\nsecond = decide({guard}, false)\nYield (Match option first with Some x then 10 None then 0 End match) + (Match option second with Some y then {right} None then 0 End match)"
                ),
                10 * u32::from(left == right) + if guard { 0 } else { right },
            ),
        };
        assert!(seeded_sources.insert(src.clone()));
        programs.push((
            format!("generic-seed-{case}"),
            vec![("main.syl", src.into_bytes())],
            result.to_string(),
            vec![],
        ));
    }
    for (width, profile) in TARGETS {
        let [scan, parse, analyze, lower] =
            std::array::from_fn(|idx| load_compiler(&dirs[idx], SELF_SOURCES[idx], width, profile));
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
        for (id, units, result, display) in &programs {
            let production =
                reference(units, profile).unwrap_or_else(|error| panic!("{id}: {error}"));
            let bytes = frontend
                .compile_with(id, units, width, true, tagged_kind)
                .unwrap_or_else(|error| panic!("{id}: {error:?}"));
            let candidate = decode_generics_for_observation(&bytes)
                .unwrap_or_else(|error| panic!("{id} P{width}: {error}"));
            compare(id, &candidate, &production);
            let (actual, stdout, trace) = inject(&candidate, 0);
            assert_eq!(
                (actual.as_str(), &stdout),
                (result.as_str(), display),
                "{id} oracle"
            );
            assert_eq!(
                (actual, stdout, trace),
                inject(&production, 0),
                "{id} behavior"
            );
            let mut hex = String::new();
            for byte in display {
                write!(hex, "{byte:02x}").unwrap();
            }
            if !id.starts_with("generic-seed") {
                store_evidence(&evidence, &format!("{id}-p{width}.sygi"), &bytes);
                store_evidence(&evidence, &format!("{id}-p{width}.syms"), &pack(units));
            }
            writeln!(rows, "{id}\t{width}\t{result}\t{hex}\t{}", bytes.len()).unwrap();
        }
    }
    store_evidence(&evidence, "observations.tsv", rows.as_bytes());
}
