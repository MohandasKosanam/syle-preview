//! Independently inspect the Stage C parser's raw v5 output under both profiles.
use crate::{
    Edition, Timings,
    bootstrap_scanner_wire::decode_ownership_for_observation,
    compile_edition,
    ir::{Profile, Program},
    test_observer::{
        ByteFile, ByteFiles, observe_resources_with_files_bounded, resources::Resources,
    },
};
use std::{
    env, fs,
    io::Write,
    path::{Path, PathBuf},
};

const FUEL: usize = 1_200_000_000;
const NEGATIVE_PAIRS: &[(&str, &str)] = &[
    ("builtin-int", "G005"),
    ("builtin-bool", "G005"),
    ("builtin-text", "G005"),
    ("builtin-array", "G005"),
    ("builtin-option", "G005"),
    ("builtin-result", "G005"),
    ("literal", "G006"),
    ("boolean", "G006"),
    ("logical", "G006"),
    ("reserved", "G006"),
    ("empty", "G006"),
    ("multiple", "G006"),
    ("missing", "G006"),
    ("builtin-malformed", "G006"),
    ("wrong-angle", "G006"),
    ("eof", "G006"),
    ("eof-with-trivia", "G006"),
    ("missing-binder-eof", "G006"),
    ("nested-0", "G006"),
    ("nested-1", "G006"),
    ("nested-2", "G006"),
    ("nested-3", "G006"),
    ("bare-borrow-non-binder", "G006"),
    ("borrowed-return-non-binder", "G006"),
    ("word-array-close", "G006"),
    ("word-tagged-close", "G006"),
];

fn directory(env_name: &str) -> PathBuf {
    let dir = PathBuf::from(env::var_os(env_name).unwrap_or_else(|| panic!("set {env_name}")));
    assert!(dir.is_absolute() && dir.is_dir(), "{env_name}");
    dir
}

fn read(dir: &Path, name: &str) -> Vec<u8> {
    fs::read(dir.join(name)).unwrap_or_else(|error| panic!("{name}: {error}"))
}

fn store(dir: &Path, name: &str, bytes: &[u8]) {
    fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(dir.join(name))
        .unwrap()
        .write_all(bytes)
        .unwrap();
}

fn observe(
    program: &Program,
    input_port: &str,
    input: &[u8],
    output_port: &str,
) -> Result<Vec<u8>, Vec<u8>> {
    let mut files = ByteFiles::from([
        (input_port.into(), ByteFile::Input(input.to_vec())),
        (output_port.into(), ByteFile::Output(Vec::new())),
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
    let Some(ByteFile::Output(bytes)) = files.remove(output_port) else {
        panic!("missing parser verification output grant");
    };
    if status == "0" {
        assert!(stdout.is_empty() && !bytes.is_empty());
        Ok(bytes)
    } else {
        assert_eq!(status, "1");
        assert!(bytes.is_empty(), "error published {} bytes", bytes.len());
        Err(stdout)
    }
}

fn word(row: &[u8], offset: usize) -> usize {
    usize::from(u16::from_le_bytes(
        row[offset..offset + 2].try_into().unwrap(),
    ))
}

fn frames<'a>(wire: &'a [u8], magic: &[u8; 4], stride: usize) -> Vec<(usize, &'a [u8])> {
    let mut result = Vec::new();
    let mut bytes = wire;
    while !bytes.is_empty() {
        assert_eq!(&bytes[..4], magic);
        assert_eq!(&bytes[4..8], &[5, 2, 0, 1]);
        let length = word(bytes, 8);
        let count = word(bytes, 10);
        assert!(length <= 36_855);
        assert!(count <= if stride == 5 { 4_096 } else { 4_000 });
        let end = 12 + count * stride;
        assert_eq!(&bytes[end..end + 4], b"DONE");
        result.push((length, &bytes[12..end]));
        bytes = &bytes[end + 4..];
    }
    assert!((1..=256).contains(&result.len()));
    result
}

fn span<'a>(source: &'a str, row: &[u8], offset: usize) -> &'a str {
    let first = word(row, offset);
    let last = word(row, offset + 2);
    assert!(first < last && last <= source.len());
    &source[first..last]
}

type ExpectedType<'a> = (u8, Option<&'a str>);
type ExpectedParam<'a> = (&'a str, ExpectedType<'a>);

fn verify_type(source: &str, row: &[u8], expected: ExpectedType<'_>) {
    assert_eq!(row[1], expected.0);
    if let Some(name) = expected.1 {
        assert_eq!(span(source, row, 10), name);
        assert_eq!(row[1], 4, "signature candidate must remain nominal");
    } else {
        assert_eq!(&row[10..14], &[0; 4]);
    }
    assert_eq!(word(row, 14), 0);
}

type ExpectedDeclaration<'a> = (
    &'a str,
    Option<&'a str>,
    ExpectedType<'a>,
    usize,
    &'a [ExpectedParam<'a>],
);

fn verify_positive(source: &[u8], tokens: &[u8], parsed: &[u8]) {
    let tokens = frames(tokens, b"SYET", 5);
    let parsed = frames(parsed, b"SYEP", 18);
    assert_eq!(tokens.len(), parsed.len());
    let mut base = 0;
    let mut units = Vec::new();
    for ((token_size, tape), (size, rows)) in tokens.into_iter().zip(parsed) {
        assert_eq!(token_size, size);
        let eof = &tape[tape.len() - 5..];
        assert_eq!((eof[0], word(eof, 1), word(eof, 3)), (0, size, size));
        let segment = std::str::from_utf8(&source[base..base + size]).unwrap();
        units.push((segment, rows));
        base += size;
    }
    assert_eq!(base, source.len());
    let declarations: &[ExpectedDeclaration<'_>] = &[
        ("ordinary", None, (1, None), 0, &[("no", (2, None))]),
        (
            "choose",
            Some("T"),
            (4, Some("T")),
            0,
            &[
                ("left", (4, Some("T"))),
                ("right", (4, Some("T"))),
                ("takeLeft", (2, None)),
            ],
        ),
        (
            "same",
            Some("borrow"),
            (2, None),
            1,
            &[
                ("left", (4, Some("borrow"))),
                ("witness", (5, None)),
                ("right", (4, Some("borrow"))),
            ],
        ),
        (
            "concrete",
            Some("While"),
            (4, Some("While")),
            0,
            &[
                ("value", (4, Some("While"))),
                ("item", (4, Some("Entry"))),
                ("opt", (16, None)),
                ("array", (8, None)),
                ("report", (19, None)),
            ],
        ),
        (
            "borrowed",
            Some("borrow"),
            (4, Some("borrow")),
            0,
            &[("value", (4, Some("borrow")))],
        ),
        (
            "directive",
            Some("Use"),
            (4, Some("Use")),
            0,
            &[("value", (4, Some("Use")))],
        ),
        (
            "defined",
            Some("Define"),
            (4, Some("Define")),
            0,
            &[("value", (4, Some("Define")))],
        ),
        (
            "caseSensitive",
            Some("text"),
            (4, Some("text")),
            0,
            &[("value", (4, Some("text")))],
        ),
    ];
    assert_eq!(units.len(), declarations.len() + 2);
    for (&(source, bytes), &(name, binder, result, export, params)) in
        units[1..units.len() - 1].iter().zip(declarations)
    {
        let mut rows = bytes.as_chunks::<18>().0.iter();
        let head = rows.next().unwrap();
        assert_eq!(head[0], 25);
        assert_eq!(span(source, head, 2), name);
        if let Some(binder) = binder {
            assert_eq!(span(source, head, 6), binder);
            assert_eq!(source[word(head, 4)..word(head, 6)].trim(), "<");
            assert!(source[word(head, 8)..].trim_start().starts_with('>'));
        } else {
            assert_eq!(&head[6..10], &[0xff; 4]);
        }
        verify_type(source, head, result);
        if result.1.is_some() {
            assert!(source[..word(head, 10)].ends_with("returns "));
        }
        assert_eq!(word(head, 16), export);
        for &(name, type_info) in params {
            let param = rows.next().unwrap();
            assert_eq!(param[0], 26);
            assert_eq!(span(source, param, 2), name);
            assert_eq!(&param[6..10], &[0xff; 4]);
            verify_type(source, param, type_info);
            if type_info.1.is_some() {
                assert_eq!(source[word(param, 4)..word(param, 10)].trim(), ":");
            }
            assert_eq!(word(param, 16), 0);
        }
        assert!(rows.all(|row| !matches!(row[0], 25 | 26)));
    }
    let (source, rows) = *units.last().unwrap();
    for (op, name) in [
        (10, "<"),
        (12, ">"),
        (12, "exceeds"),
        (20, "one"),
        (20, "choose"),
    ] {
        let candidates = rows.as_chunks::<18>().0.iter().filter(|row| row[0] == op);
        assert!(
            candidates.into_iter().any(|row| {
                span(source, row, 2) == name && (name != "one" || span(source, row, 12) == "policy")
            }),
            "{op} {name}"
        );
    }
}

#[test]
fn generic_parser_byte_observations() {
    if env::var_os("SYLE_GENERIC_PARSER_EVIDENCE").is_none() {
        return;
    }
    let evidence = directory("SYLE_GENERIC_PARSER_EVIDENCE");
    let fixtures = directory("SYLE_GENERIC_PARSER_FIXTURES");
    let predecessor = directory("SYLE_GENERIC_PARSER_PREDECESSOR");
    let tools = directory("SYLE_GENERIC_PARSER_TAGGED_TOOLS");
    let mut ledger = String::from("width\tcase\tresult\tstart\tend\ttoken_bytes\tparsed_bytes\n");
    for (width, profile) in [(32, Profile::P32), (64, Profile::P64)] {
        let stage = |dir: &Path, role: &str| {
            let bytes = read(dir, &format!("{role}-p{width}.sygi"));
            let program = decode_ownership_for_observation(&bytes).expect("valid predecessor v8");
            assert_eq!(program.profile(), profile);
            program
        };
        let scanner = stage(&tools, "scan");
        let ordinary_parser = stage(&tools, "parse");
        let generic_parser = stage(&predecessor, "parse");
        for fixture in ["positive", "ordinary"] {
            let source = read(&fixtures, &format!("{fixture}.syl"));
            let tokens = observe(&scanner, "entry::source", &source, "entry::tokens").unwrap();
            let parsed =
                observe(&generic_parser, "entry::tokens", &tokens, "entry::parsed").unwrap();
            if fixture == "positive" {
                verify_positive(&source, &tokens, &parsed);
            } else {
                let prior =
                    observe(&ordinary_parser, "entry::tokens", &tokens, "entry::parsed").unwrap();
                assert!(parsed == prior, "ordinary v5 bytes changed");
            }
            store(&evidence, &format!("{fixture}-p{width}.syet"), &tokens);
            store(&evidence, &format!("{fixture}-p{width}.syep"), &parsed);
            ledger.push_str(&format!(
                "{width}\t{fixture}\tOK\t\t\t{}\t{}\n",
                tokens.len(),
                parsed.len()
            ));
        }
        for &(fixture, code) in NEGATIVE_PAIRS {
            let source = read(&fixtures, &format!("{fixture}.syl"));
            let Err(ordinary) = compile_edition(
                &source,
                profile,
                Edition::Evolution,
                &mut Timings::default(),
            ) else {
                panic!("{fixture} P{width}: expected {code}");
            };
            assert_eq!(ordinary.code, code, "{fixture} P{width}");
            assert!(ordinary.related.is_none());
            let tokens = observe(&scanner, "entry::source", &source, "entry::tokens").unwrap();
            let result =
                observe(&generic_parser, "entry::tokens", &tokens, "entry::parsed").unwrap_err();
            let (start, end) = (ordinary.span.start, ordinary.span.end);
            assert_eq!(
                result,
                format!("ERROR {code} {start} {end} 65535 65535\n").as_bytes(),
                "{fixture} P{width}"
            );
            ledger.push_str(&format!(
                "{width}\t{fixture}\t{code}\t{start}\t{end}\t{}\t0\n",
                tokens.len()
            ));
        }
    }
    store(&evidence, "parser-observations.tsv", ledger.as_bytes());
}
