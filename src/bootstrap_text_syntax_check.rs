//! Independently read Stage D's raw token and syntax frames.
use crate::{
    Edition, Timings,
    bootstrap_scanner_wire::decode_ownership_for_observation,
    compile_edition,
    ir::{Profile, Program},
    test_observer::{
        ByteFile, ByteFiles, observe_resources_with_files_bounded, resources::Resources,
    },
};
use std::{env, fs, path::Path, str};

const FUEL: usize = 1_200_000_000;
const WINDOW_BYTES: usize = 36_855;
const POSITIVE: &str = r#"Function relay(value: Text) returns Text
    Return value
End function.
Function show<borrow>(mark: borrow, value: borrow Text) returns borrow
    Display value
    Return mark
End function
Export Function choose<T>(mark: T, value: Text) returns Text
    Return value
End function
Text = "é界😀"
Display show(true, (Text)), "", ("\n\t\\\"é"), (Text), relay(Text)
Display choose(0, "😀")
Display "direct"
Yield 0
"#;

fn observe(program: &Program, input: (&str, &[u8]), output: &str) -> Result<Vec<u8>, String> {
    let mut files = ByteFiles::from([
        (input.0.into(), ByteFile::Input(input.1.to_vec())),
        (output.into(), ByteFile::Output(Vec::new())),
    ]);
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
        panic!("missing {output} grant");
    };
    if status == "0" {
        assert!(stdout.is_empty() && !bytes.is_empty());
        Ok(bytes)
    } else {
        assert_eq!(status, "1", "{stdout:?}");
        assert!(bytes.is_empty(), "error published {} bytes", bytes.len());
        Err(String::from_utf8(stdout).unwrap())
    }
}

fn scan(program: &Program, source: &[u8]) -> Result<Vec<u8>, String> {
    observe(program, ("entry::source", source), "entry::tokens")
}

fn parse(program: &Program, tokens: &[u8]) -> Result<Vec<u8>, String> {
    observe(program, ("entry::tokens", tokens), "entry::parsed")
}

fn u16_at(bytes: &[u8], offset: usize) -> usize {
    u16::from_le_bytes(bytes[offset..offset + 2].try_into().unwrap()).into()
}

fn frames<'a>(
    mut wire: &'a [u8],
    expected_magic: &[u8; 4],
    version: u8,
    stride: usize,
    source_len: usize,
) -> Vec<(usize, Vec<&'a [u8]>)> {
    let mut frames = Vec::new();
    let mut base = 0;
    while !wire.is_empty() {
        assert_eq!(&wire[..4], expected_magic);
        assert_eq!(&wire[4..8], &[version, 2, 0, 1]);
        let size = u16_at(wire, 8);
        let count = u16_at(wire, 10);
        assert!(size <= WINDOW_BYTES);
        assert!(count <= if stride == 5 { 4096 } else { 4000 });
        let rows_end = 12 + count * stride;
        assert_eq!(&wire[rows_end..rows_end + 4], b"DONE");
        frames.push((base, wire[12..rows_end].chunks_exact(stride).collect()));
        base += size;
        wire = &wire[rows_end + 4..];
    }
    assert_eq!(base, source_len);
    frames
}

fn token_literals<'a>(wire: &[u8], source: &'a [u8]) -> Vec<&'a str> {
    let mut quotes = Vec::new();
    for (base, rows) in frames(wire, b"SYET", 5, 5, source.len()) {
        assert_eq!(rows.last().unwrap()[0], 0);
        for row in rows {
            if row[0] == 53 {
                let start = base + u16_at(row, 1);
                let end = base + u16_at(row, 3);
                quotes.push(str::from_utf8(&source[start..end]).unwrap());
            }
        }
    }
    quotes
}

fn positive(scanner: &Program, parser: &Program, profile: Profile) -> (Vec<u8>, Vec<u8>) {
    let source = POSITIVE.as_bytes();
    let _ = compile_edition(source, profile, Edition::Evolution, &mut Timings::default())
        .expect("accepted by production Evolution");
    let tokens = scan(scanner, source).unwrap();
    assert_eq!(
        token_literals(&tokens, source),
        [
            r#""é界😀""#,
            r#""""#,
            r#""\n\t\\\"é""#,
            r#""😀""#,
            r#""direct""#
        ]
    );
    let syntax = parse(parser, &tokens).unwrap();
    let mut signatures = Vec::new();
    let mut displays = Vec::new();
    for (base, rows) in frames(&syntax, b"SYEP", 6, 18, source.len()) {
        for row in rows {
            let origin = || &POSITIVE[base + u16_at(row, 2)..base + u16_at(row, 4)];
            let payload = || {
                [
                    u16_at(row, 10),
                    u16_at(row, 12),
                    u16_at(row, 14),
                    u16_at(row, 16),
                ]
            };
            match row[0] {
                25 | 26 => {
                    if matches!(row[1], 7 | 13) {
                        assert_eq!(payload(), [0, 0, 0, usize::from(origin() == "choose")]);
                        assert!(row[1] != 13 || row[0] == 26);
                    }
                    signatures.push((row[0], row[1], origin()));
                }
                3 if origin() == "Text" => displays.push((row[0], origin())),
                55 | 65 | 68 => displays.push((row[0], origin())),
                _ => {}
            }
        }
    }
    assert_eq!(
        signatures,
        [
            (25, 7, "relay"),
            (26, 7, "value"),
            (25, 4, "show"),
            (26, 4, "mark"),
            (26, 13, "value"),
            (25, 7, "choose"),
            (26, 4, "mark"),
            (26, 7, "value"),
        ]
    );
    assert_eq!(
        displays,
        [
            (68, r#""é界😀""#),
            (3, "Text"),
            (65, r#""""#),
            (68, r#""\n\t\\\"é""#),
            (3, "Text"),
            (3, "Text"),
            (68, r#""😀""#),
            (55, r#""direct""#),
        ]
    );
    (tokens, syntax)
}

fn literal(raw: &[u8]) -> Vec<u8> {
    [b"Display \"".as_slice(), raw, b"\" Yield 0"].concat()
}

fn window_literal(contents: &[u8], contents_start: usize) -> Vec<u8> {
    let mut source = b"Function leaf() returns Int Return 0 End function.\n".to_vec();
    source.resize(contents_start - b"Display \"".len(), b' ');
    source.extend(literal(contents));
    source
}

fn negative_literals() -> Vec<(&'static str, Vec<u8>, &'static str, usize, usize)> {
    let prefix = b"Display \"".len();
    let normal: &[(&str, &[u8], &str, usize, usize)] = &[
        ("nul", b"a\0", "G014", 1, 2),
        ("tab", b"a\t", "G014", 1, 2),
        ("lf", b"\n", "G014", 0, 1),
        ("crlf", b"\r\n", "G014", 0, 1),
        ("del", b"\x7f", "G014", 0, 1),
        ("c1-low", b"\xc2\x80", "G014", 0, 2),
        ("c1-high", b"a\xc2\x9f\xc2\x80", "G014", 1, 3),
        ("c1-before-control", b"\xc2\x80\n", "G014", 0, 2),
        ("c1-before-escape", b"\xc2\x80\\q", "G014", 0, 2),
        ("malformed-before-c1", b"\xff\xc2\x80", "G007", 0, 1),
        ("malformed-after-c1", b"\xc2\x80a\xe2\x82", "G007", 3, 5),
        (
            "c1-run-before-malformed-run",
            b"\xc2\x80\\t\xff",
            "G014",
            0,
            2,
        ),
        ("lone-continuation", b"\x80", "G007", 0, 1),
        ("overlong", b"\xc0\xaf", "G007", 0, 1),
        ("surrogate", b"\xed\xa0\x80", "G007", 0, 1),
        ("above-max-scalar", b"\xf4\x90\x80\x80", "G007", 0, 1),
        ("two-good-prefix-bytes", b"\xe2\x82X", "G007", 0, 2),
        ("three-good-prefix-bytes", b"\xf0\x9f\x98X", "G007", 0, 3),
        ("unknown-escape", b"\\q", "G014", 0, 2),
        ("multibyte-escape", b"\\\xf0\x9f\x98\x80", "G014", 0, 5),
        ("malformed-escape", b"\\\xf0\x9f\x98X", "G007", 1, 4),
        ("escape-del", b"\\\x7f", "G014", 0, 2),
    ];
    let mut cases: Vec<_> = normal
        .iter()
        .map(|&(name, raw, code, start, end)| {
            (name, literal(raw), code, prefix + start, prefix + end)
        })
        .collect();
    cases.extend([
        (
            "unterminated",
            b"Display \"a".to_vec(),
            "G014",
            prefix - 1,
            prefix + 1,
        ),
        (
            "c1-at-eof",
            b"Display \"\xc2\x80".to_vec(),
            "G014",
            prefix,
            prefix + 2,
        ),
        (
            "escape-at-eof",
            b"Display \"a\\".to_vec(),
            "G014",
            prefix + 1,
            prefix + 2,
        ),
        (
            "malformed-at-eof",
            b"Display \"\xe2\x82".to_vec(),
            "G007",
            prefix,
            prefix + 2,
        ),
        (
            "malformed-escape-at-eof",
            b"Display \"\\\xe2\x82".to_vec(),
            "G007",
            prefix + 1,
            prefix + 3,
        ),
        (
            "c1-before-window-split-malformed",
            window_literal(b"\xc2\x80a\xf0\x9f\x98X", WINDOW_BYTES - 5),
            "G007",
            WINDOW_BYTES - 2,
            WINDOW_BYTES + 1,
        ),
        (
            "c1-before-window-split-valid",
            window_literal(b"\xc2\x80a\xf0\x9f\x98\x80", WINDOW_BYTES - 5),
            "G014",
            WINDOW_BYTES - 5,
            WINDOW_BYTES - 3,
        ),
    ]);
    cases
}

fn check_diagnostic(
    label: &str,
    result: Result<Vec<u8>, String>,
    source: &[u8],
    profile: Profile,
    code: &str,
    expected: Option<(usize, usize)>,
) {
    let Err(ordinary) =
        compile_edition(source, profile, Edition::Evolution, &mut Timings::default())
    else {
        panic!("{label}: production accepted invalid fixture");
    };
    assert_eq!(ordinary.code, code, "{label}");
    let span = (ordinary.span.start, ordinary.span.end);
    if let Some(expected) = expected {
        assert_eq!(span, expected, "{label}");
    }
    assert!(ordinary.related.is_none(), "{label}");
    assert_eq!(
        result.unwrap_err(),
        format!("ERROR {code} {} {} 65535 65535\n", span.0, span.1),
        "{label}"
    );
}

#[test]
fn text_syntax_byte_observations() {
    let Some(tools) = env::var_os("SYLE_TEXT_SYNTAX_TOOLS") else {
        return;
    };
    let tools = Path::new(&tools);
    assert!(tools.is_absolute() && tools.is_dir());
    let mut previous = None;
    for (width, profile) in [(32, Profile::P32), (64, Profile::P64)] {
        let stage = |role| {
            let bytes = fs::read(tools.join(format!("{role}-p{width}.sygi"))).unwrap();
            let program = decode_ownership_for_observation(&bytes).expect("predecessor v8");
            assert_eq!(program.profile(), profile);
            program
        };
        let scanner = stage("scan");
        let parser = stage("parse");
        let artifact = positive(&scanner, &parser, profile);
        if let Some(previous) = &previous {
            assert_eq!(previous, &artifact);
        }
        previous = Some(artifact);
        for scalar_start in [4095, 12284, WINDOW_BYTES - 1] {
            let source = window_literal("😀".as_bytes(), scalar_start);
            let (production, strings) = crate::lexer::lex(&source, Edition::Evolution).unwrap();
            assert!(!production.is_empty());
            assert_eq!(strings, ["😀"]);
            let tokens = scan(&scanner, &source).unwrap();
            assert_eq!(token_literals(&tokens, &source), ["\"😀\""]);
            let syntax = parse(&parser, &tokens).unwrap();
            let parsed = frames(&syntax, b"SYEP", 6, 18, source.len());
            assert_eq!(parsed.len(), 2);
        }
        for (label, source, code, start, end) in negative_literals() {
            check_diagnostic(
                label,
                scan(&scanner, &source),
                &source,
                profile,
                code,
                Some((start, end)),
            );
        }
        for (label, source) in [
            (
                "mutable-text",
                "Function f(p: borrow mutable Text) returns Int Return 0 End function Yield 0",
            ),
            (
                "shared-scalar",
                "Function f(p: borrow Int) returns Int Return 0 End function Yield 0",
            ),
            (
                "lowercase-text",
                "Function f(p: borrow text) returns Int Return 0 End function Yield 0",
            ),
            (
                "bare-borrow",
                "Function f(p: borrow) returns Int Return 0 End function Yield 0",
            ),
            (
                "shared-result",
                "Function f() returns borrow Text Return \"\" End function Yield 0",
            ),
            (
                "array-text",
                "Function f(p: Array<Text>) returns Int Return 0 End function Yield 0",
            ),
            ("record-text", "Record pair(value: Text) Yield 0"),
            (
                "greater-than-word",
                "Function f(p: Array<Int exceeds) returns Int Return 0 End function Yield 0",
            ),
        ] {
            let source = source.as_bytes();
            let tokens = scan(&scanner, source).unwrap();
            check_diagnostic(
                label,
                parse(&parser, &tokens),
                source,
                profile,
                "G006",
                None,
            );
        }
        let contextual =
            b"Function f<borrow>(x: borrow) returns borrow Text Return x End function Yield 0";
        let tokens = scan(&scanner, contextual).unwrap();
        check_diagnostic(
            "bare result binder followed by invalid statement",
            parse(&parser, &tokens),
            contextual,
            profile,
            "G002",
            None,
        );
        for source in [
            "Function f(p: Option<Text>) returns Int Return 0 End function Yield 0",
            "Function f() returns Result<Text> Return Failure of Text(0) End function Yield 0",
        ] {
            let source = source.as_bytes();
            assert!(
                compile_edition(source, profile, Edition::Evolution, &mut Timings::default())
                    .is_ok()
            );
            let tokens = scan(&scanner, source).unwrap();
            let start = source.windows(4).position(|word| word == b"Text").unwrap();
            assert_eq!(
                parse(&parser, &tokens).unwrap_err(),
                format!("ERROR B108 {start} {} 65535 65535\n", start + 4)
            );
        }
    }
}
