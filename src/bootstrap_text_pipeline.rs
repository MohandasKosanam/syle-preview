//! Bounded general Text observation with an independent production comparator.
use super::*;
use crate::bootstrap_scanner_wire::decode_text_for_observation;

#[test]
fn text_pipeline_matches_production() {
    if env::var_os("SYLE_TEXT_LOWER_RECEIPTS").is_none() {
        return;
    }
    let syntax = reference_dir("SYLE_TEXT_SYNTAX_RECEIPTS");
    let analyzer = reference_dir("SYLE_TEXT_ANALYZER_RECEIPTS");
    let lowerer = reference_dir("SYLE_TEXT_LOWER_RECEIPTS");
    let evidence = reference_dir("SYLE_TEXT_PIPELINE_EVIDENCE");
    let mut ledger =
        String::from("id\twidth\tresult\tdisplay_hex\tinduced_allocations\timage_bytes\n");

    let cases = [
        (
            "transfer",
            "Function echo(value: Text) returns Text\nReturn value\nEnd function\nmessage = \"naïve🙂\"\ncopy = echo(message)\nDisplay copy\nSet message to echo(\"ready\")\nDisplay message\nYield 1",
            "1",
            "naïve🙂\nready\n",
        ),
        (
            "shared-forward",
            "Function read(source: borrow Text) returns Int\nDisplay source\nReturn 1\nEnd function\nFunction wrap(source: borrow Text) returns Int\nReturn read(source)\nEnd function\ndata = \"abc\"\nresultValue = wrap(data)\nDisplay data\nYield resultValue",
            "1",
            "abc\nabc\n",
        ),
        (
            "replace-self",
            "note = \"same\"\nSet note to note\nDisplay note\nYield 2",
            "2",
            "same\n",
        ),
        (
            "escaped-literal",
            r#"note = "Syle \"fold\"\t\\\nΩ"
Display "plain ", note
Yield 3"#,
            "3",
            "plain Syle \"fold\"\t\\\nΩ\n",
        ),
        (
            "empty-owned-and-static",
            "s = \"\"\nDisplay s\nDisplay \"\"\nYield 4",
            "4",
            "\n\n",
        ),
        (
            "generic-concrete-owner",
            "Function keep<T>(key: T, note: Text) returns Text\nReturn note\nEnd function\nDisplay keep(4, \"int\")\nDisplay keep(false, \"bool\")\nYield 5",
            "5",
            "int\nbool\n",
        ),
        (
            "shared-twice",
            "Function both(first: borrow Text, second: borrow Text) returns Int\nDisplay first, second\nReturn 8\nEnd function\ns = \"⌘\"\nYield both(s, s)",
            "8",
            "⌘⌘\n",
        ),
        (
            "stream-before-fault",
            "Function note(value: Int) returns Text\nReturn \"unreachable\"\nEnd function\nDisplay \"before \", note(1/0)\nYield 0",
            "R002",
            "before ",
        ),
        (
            "width-and-early-return",
            "Function pick(guard: Bool, note: Text) returns Text\nIf guard then Return note End if\nReturn \"second\"\nEnd function\ntext = pick(true, \"first\")\nDisplay text\nYield 6",
            "6",
            "first\n",
        ),
    ];
    let module = b"Export Function transfer(value: Text) returns Text Return value End function\nExport Function inspect(value: borrow Text) returns Int Display value Return 7 End function";
    let entry = b"Import \"text-tools.syl\" as tools\nvalue = tools::transfer(\"imported\")\nYield tools::inspect(value)";
    let mut programs: Vec<_> = cases
        .into_iter()
        .map(|(id, src, result, display)| {
            (
                id,
                vec![("main.syl", src.as_bytes().to_vec())],
                result,
                display,
            )
        })
        .collect();
    programs.push((
        "imported",
        vec![
            ("main.syl", entry.to_vec()),
            ("text-tools.syl", module.to_vec()),
        ],
        "7",
        "imported\n",
    ));

    for (width, profile) in TARGETS {
        let [scan, parse, analyze, lower] = [&syntax, &syntax, &analyzer, &lowerer]
            .into_iter()
            .zip(SELF_SOURCES)
            .map(|(dir, role)| load_compiler(dir, role, width, profile))
            .collect::<Vec<_>>()
            .try_into()
            .unwrap();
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
                .compile_with(id, units, width, false, tagged_kind)
                .unwrap_or_else(|error| panic!("{id} P{width}: {error:?}"));
            let candidate = decode_text_for_observation(&bytes)
                .unwrap_or_else(|error| panic!("{id} P{width}: {error}"));
            compare(id, &candidate, &production);
            let observed = inject(&candidate, 0);
            assert_eq!(
                (observed.0.as_str(), observed.1.as_slice()),
                (*result, display.as_bytes()),
                "{id} oracle"
            );
            assert_eq!(observed, inject(&production, 0), "{id} behavior");
            let count = observed.2.iter().filter(|event| event.0 == 'A').count();
            for failure in 1..=count {
                let trial = inject(&candidate, failure);
                assert_eq!(trial, inject(&production, failure), "{id} fault {failure}");
                assert_eq!(trial.0, "R006");
            }
            let mut hex = String::new();
            for byte in &observed.1 {
                write!(hex, "{byte:02x}").unwrap();
            }
            store_evidence(&evidence, &format!("{id}-p{width}.sygi"), &bytes);
            writeln!(
                ledger,
                "{id}\t{width}\t{result}\t{hex}\t{count}\t{}",
                bytes.len()
            )
            .unwrap();
        }
    }
    store_evidence(&evidence, "observations.tsv", ledger.as_bytes());
}
