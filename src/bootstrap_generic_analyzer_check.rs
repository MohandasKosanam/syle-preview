//! Compare Stage C's resolved v6 bytes with independent production frontend decisions.
use crate::{
    Edition, Timings,
    bootstrap_scanner_wire::decode_ownership_for_observation,
    compile_project,
    ir::{Element, Op, Profile, Program, Ty},
    test_observer::{
        ByteFile, ByteFiles, observe_resources_with_files_bounded, resources::Resources,
    },
};
use std::{
    env, fs,
    path::{Path, PathBuf},
};

const FUEL: usize = 1_200_000_000;
type Unit<'a> = (&'a str, &'a str);

const MAIN: &str = r#"Import "first.syl" as first
Import "second.syl" as second
Function forward(flag: Bool) returns Bool
    Return wrap(flag, true)
End function
Function wrap<T>(value: T, done: Bool) returns T
    Return if done then first::choose(value, value, done) else wrap(value, true)
End function
Function same<borrow>(left: borrow, witness: borrow Array<Int>, right: borrow) returns Bool
    Return left == right
End function
Function idle<T>(value: T, known: Option<Int>) returns T
    Display "idle"
    Return value
End function
a = [9]
Yield if forward(true) and same(true, a, true) and same(1, a, 1) then second::choose(wrap(5, false)) else 0
"#;
const FIRST: &str = "Export Function choose<T>(left: T, right: T, pick: Bool) returns T\nReturn if pick then left else right\nEnd function\n";
const SECOND: &str = "Export Function choose<T>(value: T) returns T\nReturn value\nEnd function\n";
const PAIR: &str =
    "Function same<T>(left: T, right: T) returns Bool\nReturn left == right\nEnd function\n";

fn directory(key: &str) -> PathBuf {
    let dir = PathBuf::from(env::var_os(key).unwrap_or_else(|| panic!("set {key}")));
    assert!(dir.is_absolute() && dir.is_dir(), "{key}");
    dir
}

fn stage(dir: &Path, role: &str, width: u8, profile: Profile) -> Program {
    let path = dir.join(format!("{role}-p{width}.sygi"));
    let bytes = fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let program = decode_ownership_for_observation(&bytes).expect("valid v8 tool artifact");
    assert_eq!(program.profile(), profile);
    program
}

fn observe(
    program: &Program,
    inputs: &[(&str, &[u8])],
    output: &str,
) -> (String, Vec<u8>, Vec<u8>) {
    let mut files: ByteFiles = inputs
        .iter()
        .map(|(name, bytes)| ((*name).into(), ByteFile::Input(bytes.to_vec())))
        .collect();
    files.insert(output.into(), ByteFile::Output(Vec::new()));
    let mut stdout = Vec::new();
    let mut resources = Resources::default();
    resources.discard_trace = true;
    let status = observe_resources_with_files_bounded(
        program,
        &mut &[][..],
        &mut stdout,
        &mut resources,
        &mut files,
        FUEL,
    );
    let Some(ByteFile::Output(bytes)) = files.remove(output) else {
        panic!("missing grant {output}");
    };
    (status, stdout, bytes)
}

fn pass(program: &Program, input: &str, bytes: &[u8], output: &str) -> Vec<u8> {
    let (status, stdout, result) = observe(program, &[(input, bytes)], output);
    assert_eq!(status, "0", "{}", String::from_utf8_lossy(&stdout));
    assert!(stdout.is_empty() && !result.is_empty(), "{output}");
    result
}

fn analyze_project(
    scanner: &Program,
    parser: &Program,
    analyzer: &Program,
    width: u8,
    units: &[Unit<'_>],
) -> (String, Vec<u8>, Vec<u8>) {
    let num = u8::try_from(units.len()).unwrap();
    let mut sources = [b"SYMS\x05".as_slice(), &[num]].concat();
    let mut parsed = [b"SYMP\x05".as_slice(), &[num]].concat();
    for (name, source) in units {
        let tape = pass(scanner, "entry::source", source.as_bytes(), "entry::tokens");
        let tree = pass(parser, "entry::tokens", &tape, "entry::parsed");
        sources.extend(u16::try_from(name.len()).unwrap().to_le_bytes());
        sources.extend(u32::try_from(source.len()).unwrap().to_le_bytes());
        sources.extend(name.as_bytes());
        sources.extend(source.as_bytes());
        parsed.extend(u32::try_from(tree.len()).unwrap().to_le_bytes());
        parsed.extend(tree);
    }
    observe(
        analyzer,
        &[
            ("graph.syl::source", &sources),
            ("graph.syl::parsed", &parsed),
            ("entry::target", &[width]),
        ],
        "entry::resolved",
    )
}

fn reference(units: &[Unit<'_>], profile: Profile) -> Result<Program, crate::source::ProjectError> {
    compile_project(
        Path::new(units[0].0),
        units[0].1.as_bytes(),
        profile,
        Edition::Evolution,
        &mut Timings::default(),
        |name| {
            units
                .iter()
                .find(|u| u.0 == name)
                .map(|u| u.1.as_bytes().to_vec())
                .ok_or_else(|| std::io::ErrorKind::NotFound.into())
        },
    )
}

fn word(bytes: &[u8], at: usize) -> usize {
    usize::from(u16::from_le_bytes(bytes[at..at + 2].try_into().unwrap()))
}

fn long(bytes: &[u8], at: usize) -> usize {
    usize::try_from(u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap())).unwrap()
}

fn span(bytes: &[u8], at: usize, base: usize) -> crate::source::Span {
    crate::source::Span::new(base + word(bytes, at), base + word(bytes, at + 2))
}

fn call_rows(rows: &[u8]) -> impl Iterator<Item = &[u8; 18]> {
    rows.as_chunks::<18>().0.iter().filter(|row| row[0] == 20)
}

fn verify_calls(
    rows: &[u8],
    base: usize,
    code: &[crate::ir::Instruction],
    origins: &[crate::ir::Origin],
) {
    let actual: Vec<_> = call_rows(rows)
        .map(|row| (span(row, 2, base), word(row, 10), word(row, 12), row[1]))
        .collect();
    let expected: Vec<_> = code
        .iter()
        .zip(origins)
        .filter_map(|(instruction, origin)| {
            let Op::Call(target, count) = instruction.op else {
                return None;
            };
            let tag = match instruction.ty {
                Some(Ty::Int) => 1,
                Some(Ty::Bool) => 2,
                ty => panic!("unexpected fixture call result {ty:?}"),
            };
            Some((origin.span, target, count, tag))
        })
        .collect();
    assert_eq!(actual, expected);
}

fn verify_positive(bytes: &[u8], width: u8, program: &Program, units: &[Unit<'_>]) {
    assert_eq!(&bytes[..8], &[b'S', b'Y', b'G', b'R', 6, width, 3, 1]);
    assert_eq!(program.functions().len(), 11);
    let mut cursor = 8;
    let mut function_id = 0;
    for (module, expected_frames) in program.modules().iter().zip([9, 3, 3]) {
        let path_len = word(bytes, cursor);
        let unit_len = long(bytes, cursor + 2);
        let count = word(bytes, cursor + 6);
        let source_start = long(bytes, cursor + 8);
        cursor += 12;
        assert_eq!(count, expected_frames);
        assert_eq!(unit_len, module.source_len);
        assert_eq!(&bytes[cursor..cursor + path_len], module.source.as_bytes());
        let mut pack_cursor = 6;
        for (path, source) in units {
            pack_cursor += 6 + path.len();
            if *path == module.source {
                assert_eq!(source_start, pack_cursor);
                break;
            }
            pack_cursor += source.len();
        }
        let source = units.iter().find(|u| u.0 == module.source).unwrap().1;
        cursor += path_len;
        let mut source_base = 0;
        let mut int_frame = None;
        for _ in 0..count {
            assert_eq!(
                &bytes[cursor..cursor + 8],
                &[b'S', b'Y', b'E', b'R', 6, 2, width, 1]
            );
            let size = word(bytes, cursor + 8);
            let row_count = word(bytes, cursor + 10);
            let first = cursor + 12;
            let end = first + 18 * row_count;
            assert_eq!(&bytes[end..end + 4], b"DONE");
            let rows = &bytes[first..end];
            cursor = end + 4;
            let mut base = source_base;
            let mut advances = true;
            if rows.first() == Some(&25) {
                let head = &rows[..18];
                let f = &program.functions()[function_id];
                let flags = word(head, 16);
                if let Some(spec) = f.specialization {
                    assert!(size > 0);
                    let (variant, variant_bit) = match spec.argument {
                        Element::Int => (1, 2),
                        Element::Bool => (2, 4),
                    };
                    assert_eq!(
                        flags,
                        usize::from(f.exported) | variant_bit | (usize::from(spec.result) << 3)
                    );
                    if variant == 1 {
                        assert!(int_frame.replace((base, size, row_count)).is_none());
                    } else {
                        let (previous_base, previous_size, previous_count) =
                            int_frame.take().unwrap();
                        assert_eq!((previous_size, previous_count), (size, row_count));
                        base = previous_base;
                        advances = false;
                    }
                    assert_eq!(span(head, 6, base), spec.binder);
                    let binder = &source[spec.binder.start..spec.binder.end];
                    if spec.result {
                        assert_eq!(head[1], variant);
                        let ty = span(head, 10, base);
                        assert_eq!(&source[ty.start..ty.end], binder);
                        assert_eq!(word(head, 14), 0);
                    } else {
                        assert_eq!(&head[10..16], &[0; 6]);
                        assert_eq!(head[1], 2);
                    }
                    for (index, parameter) in rows
                        .as_chunks::<18>()
                        .0
                        .iter()
                        .skip(1)
                        .take_while(|r| r[0] == 26)
                        .enumerate()
                    {
                        assert_eq!(span(parameter, 2, base), f.parameters[index]);
                        assert_eq!(&parameter[6..10], &[255; 4]);
                        assert_eq!(word(parameter, 14), 0);
                        assert_eq!(word(parameter, 16), usize::from(spec.specializes(index)));
                        if spec.specializes(index) {
                            let ty = span(parameter, 10, base);
                            assert_eq!(&source[ty.start..ty.end], binder);
                            assert_eq!(parameter[1], variant);
                        } else {
                            assert_eq!(&parameter[10..14], &[0; 4]);
                        }
                    }
                } else {
                    assert_eq!(flags, usize::from(f.exported));
                    assert_eq!(&head[6..10], &[255; 4]);
                }
                assert_eq!(span(head, 2, base), f.name);
                verify_calls(rows, base, &f.code, &f.origins);
                function_id += 1;
            } else if rows.as_chunks::<18>().0.iter().any(|r| r[0] == 24) {
                verify_calls(rows, base, program.instructions(), program.origins());
            } else {
                for row in rows.as_chunks::<18>().0.iter().filter(|r| r[0] == 71) {
                    let name = span(row, 10, base);
                    let alias = &source[name.start..name.end];
                    let edge = module.imports.iter().find(|e| e.alias == alias).unwrap();
                    assert_eq!(word(row, 14), edge.target);
                }
            }
            if advances {
                source_base += size;
            }
        }
        assert!(int_frame.is_none());
        assert_eq!(source_base, unit_len);
    }
    assert_eq!(function_id, program.functions().len());
    assert_eq!(&bytes[cursor..], b"DONE");
}

fn related_span(rendered: &str) -> Option<(usize, usize)> {
    let line = rendered.lines().find(|line| line.starts_with("related "))?;
    let (_, range) = line.split_once("bytes [").unwrap();
    let (bounds, _) = range.split_once(')').unwrap();
    let (start, end) = bounds.split_once(',').unwrap();
    Some((start.parse().unwrap(), end.parse().unwrap()))
}

type DiagnosticCase<'a> = (&'a str, &'a str, &'a [Unit<'a>], usize, Option<usize>);

#[test]
fn generic_analyzer_byte_observations() {
    if env::var_os("SYLE_GENERIC_ANALYZER_EVIDENCE").is_none() {
        return;
    }
    let evidence = directory("SYLE_GENERIC_ANALYZER_EVIDENCE");
    let tools = directory("SYLE_GENERIC_PARSER_TAGGED_TOOLS");
    let parser_receipt = directory("SYLE_GENERIC_PARSER_PREDECESSOR");
    let analyzer_receipt = directory("SYLE_GENERIC_ANALYZER_PREDECESSOR");
    let positive = [
        ("main.syl", MAIN),
        ("second.syl", SECOND),
        ("first.syl", FIRST),
    ];
    let mut ledger = String::from(
        "width\tcase\tresult\towner\tstart\tend\trelated_first\trelated_last\trelated_owner\tresolved_bytes\n",
    );
    for (width, profile) in [(32, Profile::P32), (64, Profile::P64)] {
        let scanner = stage(&tools, "scan", width, profile);
        let parser = stage(&parser_receipt, "parse", width, profile);
        let analyzer = stage(&analyzer_receipt, "analyze", width, profile);
        let (status, stdout, bytes) =
            analyze_project(&scanner, &parser, &analyzer, width, &positive);
        assert_eq!(
            status,
            "0",
            "P{width}: {}",
            String::from_utf8_lossy(&stdout)
        );
        assert!(stdout.is_empty());
        verify_positive(
            &bytes,
            width,
            &reference(&positive, profile).unwrap(),
            &positive,
        );
        fs::write(evidence.join(format!("positive-p{width}.sygr")), &bytes).unwrap();
        ledger.push_str(&format!(
            "{width}\tpositive\tOK\t\t\t\t\t\t\t{}\n",
            bytes.len()
        ));

        let wrong_arity = format!("{PAIR}Yield if same(1) then 1 else 0\n");
        let conflict = format!("{PAIR}Yield if same(1, true) then 1 else 0\n");
        let aggregate = format!("{PAIR}Yield if same([1], [2]) then 1 else 0\n");
        let tagged = format!("{PAIR}Yield if same(Some of (1), Some of (2)) then 1 else 0\n");
        let text = format!("{PAIR}Yield if same(\"one\", \"two\") then 1 else 0\n");
        let bad: &[DiagnosticCase<'_>] = &[
            (
                "unused-bool-replay",
                "G005",
                &[(
                    "main.syl",
                    "Function add<T>(x: T) returns Int\nReturn x + 1\nEnd function\nYield 0\n",
                )],
                0,
                None,
            ),
            (
                "unused-int-replay",
                "G005",
                &[(
                    "main.syl",
                    "Function negate<T>(x: T) returns Bool\nReturn not x\nEnd function\nYield 0\n",
                )],
                0,
                None,
            ),
            (
                "return-context",
                "G005",
                &[(
                    "main.syl",
                    "Function id<T>(x: T) returns T\nReturn x\nEnd function\nYield id(true)\n",
                )],
                0,
                None,
            ),
            (
                "return-body",
                "G005",
                &[(
                    "main.syl",
                    "Function constant<T>(x: T) returns T\nReturn 3\nEnd function\nYield 0\n",
                )],
                0,
                None,
            ),
            (
                "wrong-arity",
                "G005",
                &[("main.syl", &wrong_arity)],
                0,
                None,
            ),
            (
                "conflicting-scalars",
                "G005",
                &[("main.syl", &conflict)],
                0,
                None,
            ),
            (
                "aggregate-argument",
                "G005",
                &[("main.syl", &aggregate)],
                0,
                None,
            ),
            ("tagged-argument", "G005", &[("main.syl", &tagged)], 0, None),
            ("text-argument", "G005", &[("main.syl", &text)], 0, None),
            (
                "no-participation",
                "G005",
                &[(
                    "main.syl",
                    "Function absent<T>(x: Int) returns T\nReturn x\nEnd function\nYield 0\n",
                )],
                0,
                None,
            ),
            (
                "nominal-collision",
                "G005",
                &[(
                    "main.syl",
                    "Record T(value: Int)\nFunction bad<T>(x: T) returns T\nReturn x\nEnd function\nYield 0\n",
                )],
                0,
                Some(0),
            ),
            (
                "unknown-concrete",
                "G006",
                &[(
                    "main.syl",
                    "Function bad<T>(x: T, y: Unknown) returns T\nReturn x\nEnd function\nYield 0\n",
                )],
                0,
                None,
            ),
            (
                "indirect-alias",
                "G001",
                &[
                    (
                        "main.syl",
                        "Import \"first.syl\" as first\nYield second::choose(1)\n",
                    ),
                    ("second.syl", SECOND),
                    (
                        "first.syl",
                        "Import \"second.syl\" as second\nExport Function ok() returns Int\nReturn second::choose(3)\nEnd function\n",
                    ),
                ],
                0,
                None,
            ),
            (
                "private-import",
                "G001",
                &[
                    (
                        "main.syl",
                        "Import \"first.syl\" as first\nYield first::hidden(1)\n",
                    ),
                    (
                        "first.syl",
                        "Function hidden<T>(x: T) returns T\nReturn x\nEnd function\n",
                    ),
                ],
                0,
                Some(1),
            ),
            (
                "imported-body-replay",
                "G005",
                &[
                    (
                        "main.syl",
                        "Import \"first.syl\" as first\nImport \"second.syl\" as second\nYield first::ok()\n",
                    ),
                    ("second.syl", SECOND),
                    (
                        "first.syl",
                        "Export Function ok() returns Int\nReturn 0\nEnd function\nFunction invalid<T>(x: T) returns Int\nReturn x + 1\nEnd function\n",
                    ),
                ],
                2,
                None,
            ),
        ];
        for &(case, code, units, owner, related_owner) in bad {
            let error = reference(units, profile).unwrap_err();
            assert_eq!(error.source, Path::new(units[owner].0), "{case} P{width}");
            let span = error.diagnostic.span;
            let expected_code = error.diagnostic.code;
            assert_eq!(expected_code, code, "{case} P{width}");
            let related = related_span(error.render());
            assert_eq!(
                related.is_some(),
                related_owner.is_some(),
                "{case} P{width}"
            );
            let (related_first, related_last) = related.unwrap_or((65535, 65535));
            let owner_suffix = related_owner.map_or_else(String::new, |id| format!(" {id}"));
            let expected = format!(
                "ERROR {code} {owner} {} {} {related_first} {related_last}{owner_suffix}\n",
                span.start, span.end
            );
            let (status, stdout, partial) =
                analyze_project(&scanner, &parser, &analyzer, width, units);
            assert_eq!(
                status,
                "1",
                "{case} P{width}: {}",
                String::from_utf8_lossy(&stdout)
            );
            assert_eq!(
                String::from_utf8(stdout).unwrap(),
                expected,
                "{case} P{width}"
            );
            ledger.push_str(&format!(
                "{width}\t{case}\t{code}\t{owner}\t{}\t{}\t{related_first}\t{related_last}\t{}\t{}\n",
                span.start, span.end, owner_suffix.trim_start(), partial.len(),
            ));
        }
    }
    fs::write(evidence.join("analyzer-observations.tsv"), ledger).unwrap();
}
