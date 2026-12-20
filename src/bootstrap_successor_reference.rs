//! Production-only oracle for the separately captured Syle pipeline. These
//! routines are excluded from compiler builds and from generation processing.
use crate::{
    Edition, Timings,
    bootstrap_scanner_wire::decode_successor_for_observation,
    compile_project,
    ir::{Profile, Program},
};
use std::{collections::BTreeMap, env, fs, path::Path};

#[path = "bootstrap_advanced_reference.rs"]
mod advanced;

fn read16(bytes: &[u8], at: usize) -> usize {
    usize::from(u16::from_le_bytes(bytes[at..at + 2].try_into().unwrap()))
}

fn sources(bytes: &[u8]) -> (&str, BTreeMap<&str, &[u8]>) {
    assert_eq!(&bytes[..5], b"SYMS\x05");
    let mut files = BTreeMap::new();
    let mut entry = "";
    let mut cursor = 6;
    for index in 0..bytes[5] {
        let path_size = read16(bytes, cursor);
        let size = read16(bytes, cursor + 2) + 65536 * read16(bytes, cursor + 4);
        cursor += 6;
        let name = std::str::from_utf8(&bytes[cursor..cursor + path_size]).unwrap();
        cursor += path_size;
        if index == 0 {
            entry = name;
        }
        assert!(files.insert(name, &bytes[cursor..cursor + size]).is_none());
        cursor += size;
    }
    assert_eq!(cursor, bytes.len());
    (entry, files)
}

fn compare(id: &str, actual: &Program, expected: &Program) {
    assert_eq!(actual.profile(), expected.profile(), "{id}");
    assert_eq!(
        actual.signatures(),
        expected.signatures(),
        "{id} signatures"
    );
    assert_eq!(actual.literals(), expected.literals(), "{id} literals");
    assert_eq!(
        actual.file_capabilities(),
        expected.file_capabilities(),
        "{id} file grants"
    );
    assert_eq!(actual.modules().len(), expected.modules().len());
    for (left, right) in actual.modules().iter().zip(expected.modules()) {
        assert_eq!(left.source, right.source);
        assert_eq!(left.source_len, right.source_len);
        assert_eq!(left.functions, right.functions);
        assert_eq!(left.records, right.records);
        assert_eq!(left.literals, right.literals);
        assert_eq!(left.file_capabilities, right.file_capabilities);
        assert_eq!(left.imports.len(), right.imports.len());
        for (a, b) in left.imports.iter().zip(&right.imports) {
            assert_eq!(
                (&a.alias, a.target, a.path, a.alias_span),
                (&b.alias, b.target, b.path, b.alias_span)
            );
        }
    }
    assert_eq!(actual.records().len(), expected.records().len());
    for (left, right) in actual.records().iter().zip(expected.records()) {
        assert_eq!(left.name, right.name);
        assert_eq!(left.fields, right.fields);
    }
    assert_eq!(actual.functions().len(), expected.functions().len());
    for (index, (left, right)) in actual
        .functions()
        .iter()
        .zip(expected.functions())
        .enumerate()
    {
        assert_eq!(
            (left.module, left.name, left.exported),
            (right.module, right.name, right.exported)
        );
        assert_eq!(left.specialization, right.specialization);
        assert_eq!(left.external, right.external);
        assert_eq!(left.parameters, right.parameters);
        assert_eq!(left.code.len(), right.code.len(), "{id} function {index}");
        assert_eq!(left.origins.len(), right.origins.len());
        for (i, (a, b)) in left.code.iter().zip(&right.code).enumerate() {
            assert_eq!(
                a, b,
                "{id} function {index} operation {i} at {:?}",
                right.origins[i]
            );
            assert_eq!(
                left.origins[i], right.origins[i],
                "{id} function {index} origin {i} for {a:?}"
            );
        }
    }
    assert_eq!(
        actual.instructions(),
        expected.instructions(),
        "{id} root code"
    );
    assert_eq!(actual.origins(), expected.origins(), "{id} root origins");
}

// Compare the auxiliary vocabulary projected from production token kinds.
// Only the bounded bootstrap subset is accepted by this observation oracle.
fn kind_id(t: crate::lexer::Token, source: &[u8]) -> u8 {
    use crate::lexer::Kind::*;
    match t.kind {
        Name => match &source[t.span.start..t.span.end] {
            b"Require" => 43,
            b"input" => 44,
            b"output" => 45,
            b"file" => 46,
            b"Repeat" => 58,
            b"repeat" => 59,
            b"bytes" => 70,
            b"from" => 71,
            b"offset" => 73,
            b"up" => 74,
            b"read" => 75,
            b"Write" => 76,
            b"write" => 77,
            b"Increase" => 78,
            b"Exit" => 80,
            b"Continue" => 81,
            b"loop" => 82,
            b"Decrease" => 84,
            b"Assert" => 90,
            _ => 1,
        },
        Eof => 0,
        Int => 2,
        Assign => 3,
        Let => 4,
        Be => 5,
        Yield => 6,
        Dot => 7,
        Plus | PlusWord => 8,
        Minus => 9,
        Div => 10,
        Open => 11,
        Close => 12,
        Eq => 13,
        Gt | Exceeds => 14,
        Lt => 15,
        Ge => 16,
        Le => 17,
        Ne => 18,
        Mul => 19,
        Rem => 20,
        True => 21,
        False => 22,
        Not | Bang => 23,
        And | AndSym => 24,
        Or => 25,
        If => 26,
        Then => 27,
        Else => 28,
        Function => 29,
        FunctionEnd => 30,
        Return => 31,
        Returns => 32,
        End => 33,
        IntType => 34,
        BoolType => 35,
        Colon => 36,
        Comma => 37,
        Set => 38,
        To => 39,
        It => 41,
        OrSym => 42,
        Record => 47,
        Borrow => 48,
        Mutable => 49,
        ArrayType => 50,
        BracketOpen => 51,
        BracketClose => 52,
        Text(_) => 53,
        IfStmt => 54,
        WhileStmt => 55,
        Do => 56,
        WhileEnd => 57,
        For => 60,
        Each => 61,
        In => 62,
        ForEnd => 63,
        New => 64,
        RecordWord => 65,
        Field => 66,
        Named => 67,
        Of => 68,
        Input => 69,
        At => 72,
        By => 79,
        Display => 83,
        TextType => 85,
        Import => 86,
        As => 87,
        Export => 88,
        Qualify => 89,
        kind if kind.contextual() => 1,
        other => panic!("unexpected grammar kind {other:?}"),
    }
}

fn frames<'a>(
    mut bytes: &'a [u8],
    magic: &[u8],
    stride: usize,
    size: usize,
) -> Vec<(usize, &'a [u8])> {
    let mut base = 0;
    let mut out = vec![];
    while !bytes.is_empty() {
        assert_eq!(&bytes[..4], magic);
        assert_eq!(&bytes[4..8], &[5, 2, 0, 1]);
        let len = read16(bytes, 8);
        let count = read16(bytes, 10);
        let end = 12 + stride * count;
        assert_eq!(&bytes[end..end + 4], b"DONE");
        out.push((base, &bytes[12..end]));
        base += len;
        bytes = &bytes[end + 4..];
    }
    assert_eq!(base, size);
    out
}

fn compare_unit(path: &Path, source: &[u8], entry: bool) {
    let tape = fs::read(path.with_extension("syet")).unwrap();
    let ast = fs::read(path.with_extension("syep")).unwrap();
    compare_artifacts(
        &path.display().to_string(),
        source,
        entry,
        &tape,
        &ast,
        false,
        |token, source, _| kind_id(token, source),
    );
}

fn compare_artifacts(
    label: &str,
    source: &[u8],
    entry: bool,
    tape: &[u8],
    ast: &[u8],
    advanced: bool,
    map_kind: fn(crate::lexer::Token, &[u8], Option<crate::lexer::Kind>) -> u8,
) {
    use crate::{
        ir::{ContextRef, Op, Origin},
        lexer, parser,
        source::Span,
    };
    let (tokens, _) = lexer::lex(source, Edition::Evolution).unwrap();
    let tree = parser::parse(source, &tokens, Edition::Evolution, entry).unwrap();
    let mut production = tokens.into_iter().peekable();
    let token_frames = frames(tape, b"SYET", 5, source.len());
    let syntax_frames = frames(ast, b"SYEP", 18, source.len());
    assert_eq!(token_frames.len(), syntax_frames.len());
    let mut syntax = tree
        .functions
        .iter()
        .flat_map(|f| &f.body)
        .chain(&tree.root);
    for (i, (base, frame)) in token_frames.iter().copied().enumerate() {
        let end = token_frames.get(i + 1).map_or(source.len(), |f| f.0);
        let (rows, sentinel) = frame.split_last_chunk::<5>().unwrap();
        assert_eq!(sentinel[0], 0);
        assert_eq!(
            (read16(sentinel, 1), read16(sentinel, 3)),
            (end - base, end - base)
        );
        for row in rows.as_chunks::<5>().0 {
            let t = production.next().unwrap();
            let span = Span::new(base + read16(row, 1), base + read16(row, 3));
            assert_eq!(
                (row[0], span),
                (
                    map_kind(t, source, production.peek().map(|next| next.kind)),
                    t.span
                ),
                "{label} {t:?}"
            );
        }
        let (at, ops) = syntax_frames[i];
        assert_eq!(at, base);
        for op in ops.as_chunks::<18>().0 {
            if matches!(op[0], 25..=32 | 71) {
                continue;
            }
            let span = |i| Span::new(base + read16(op, i), base + read16(op, i + 2));
            let proposed = Origin {
                span: span(2),
                related: (read16(op, 6) != 65535).then(|| span(6)),
            };
            let expected = syntax.next().expect("unexpected parsed row");
            assert_eq!(proposed, expected.origin, "{label} syntax opcode {}", op[0]);
            if matches!(op[0], 89..=94) {
                use crate::ir::{Element, TagKind};
                let family = |kind| if kind == TagKind::Option { 1 } else { 2 };
                let element = |element| if element == Element::Int { 1 } else { 2 };
                let (opcode, tag, binder, offset) = match expected.op {
                    Op::TagSome(kind) => (89, family(kind), None, 0),
                    Op::TagNone(ty) => (90, element(ty), None, 0),
                    Op::TagError(ty) => (91, element(ty), None, 0),
                    Op::MatchStart(kind, binder) => (92, family(kind), Some(binder), 2),
                    Op::MatchElse(binder) => (93, 0, binder, 0),
                    Op::MatchEnd => (94, 0, None, 0),
                    _ => panic!("{label} unexpected tagged row {}", op[0]),
                };
                assert_eq!((op[0], op[1]), (opcode, 0), "{label} tagged row");
                let mut payload = [0; 8];
                payload[0] = tag;
                if let Some(binder) = binder {
                    payload[offset..offset + 2].copy_from_slice(
                        &u16::try_from(binder.start - base).unwrap().to_le_bytes(),
                    );
                    payload[offset + 2..offset + 4]
                        .copy_from_slice(&u16::try_from(binder.end - base).unwrap().to_le_bytes());
                }
                assert_eq!(&op[10..18], &payload, "{label} tagged payload");
            } else {
                assert!(
                    !matches!(
                        expected.op,
                        Op::TagSome(_)
                            | Op::TagNone(_)
                            | Op::TagError(_)
                            | Op::MatchStart(..)
                            | Op::MatchElse(_)
                            | Op::MatchEnd
                    ),
                    "{label} missing tagged row"
                );
            }
            if advanced {
                let payload = match expected.op {
                    Op::BindScalar(opener) => Some((72, Some(opener), None)),
                    Op::ContextRead(reference) => Some((
                        match reference {
                            ContextRef::Result => 73,
                            ContextRef::Element => 74,
                            ContextRef::Index => 75,
                        },
                        None,
                        None,
                    )),
                    Op::EachStart(element, Some(index)) => Some((76, Some(element), Some(index))),
                    Op::CountStart(element, index) => Some((77, Some(element), index)),
                    Op::CountEnd => Some((78, None, None)),
                    Op::SumStart(element, index) => Some((79, Some(element), index)),
                    Op::SumFilter => Some((80, None, None)),
                    Op::SumEnd => Some((81, None, None)),
                    Op::CollectStart(element, index, _) => Some((82, Some(element), index)),
                    Op::CollectFilter => Some((83, None, None)),
                    Op::CollectEnd => Some((84, None, None)),
                    Op::EachMutableStart(element, index) => Some((85, Some(element), index)),
                    _ => None,
                };
                if let Some((opcode, first, second)) = payload {
                    assert_eq!((op[0], op[1]), (opcode, 0), "{label} parsed opcode/tag");
                    for (index, field) in [(10, first), (14, second)] {
                        if let Some(expected) = field {
                            assert_eq!(span(index), expected, "{label} parsed payload");
                        } else {
                            assert_eq!(&op[index..index + 4], &[0; 4], "{label} parsed payload");
                        }
                    }
                } else {
                    assert!(!matches!(op[0], 72..=85), "{label} unexpected advanced row");
                }
            }
        }
    }
    assert!(syntax.next().is_none());
    assert_eq!(production.next().unwrap().kind, lexer::Kind::Eof);
    assert!(production.next().is_none());
}

fn project_cases(directory: &Path) {
    let cases = fs::read_to_string(directory.join("cases.tsv")).unwrap();
    let mut units = BTreeMap::new();
    for item in fs::read_dir(directory).unwrap() {
        let path = item.unwrap().path();
        if path
            .file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("unit-")
            && path.extension().is_some_and(|e| e == "syl")
        {
            units.insert(fs::read(&path).unwrap(), path);
        }
    }
    let mut seen = std::collections::BTreeSet::new();
    for line in cases.lines() {
        let fields: Vec<_> = line.split('\t').collect();
        let [id, width, expect] = &fields[..] else {
            panic!("bad case {line}")
        };
        assert!(seen.insert(*id));
        let input = fs::read(directory.join(format!("{id}.syms"))).unwrap();
        let (entry, files) = sources(&input);
        let target = match *width {
            "32" => Profile::P32,
            "64" => Profile::P64,
            _ => panic!("width"),
        };
        let reference = compile_project(
            Path::new(entry),
            files[entry],
            target,
            Edition::Evolution,
            &mut Timings::default(),
            |name| {
                files
                    .get(name)
                    .map(|bytes| bytes.to_vec())
                    .ok_or_else(|| std::io::ErrorKind::NotFound.into())
            },
        );
        if *expect != "OK" {
            assert_eq!(reference.unwrap_err().diagnostic.code, *expect, "{id}");
            continue;
        }
        for (name, source) in &files {
            if let Some(path) = units.remove(*source) {
                compare_unit(&path, source, *name == entry);
            }
        }
        let expected = reference.unwrap_or_else(|e| panic!("{id} {e}"));
        let frame = fs::read(directory.join(format!("{id}.sygi"))).unwrap();
        let actual =
            decode_successor_for_observation(&frame).unwrap_or_else(|e| panic!("{id} {e}"));
        compare(id, &actual, &expected);
        println!(
            "{id}: {} functions, {} modules, {} IR bytes",
            actual.functions().len(),
            actual.modules().len(),
            frame.len()
        );
    }
    assert!(!seen.is_empty());
}

#[test]
fn successor_project_matches_the_production_frontend() {
    // The regular suite exercises alias visibility with a virtual source map.
    let entry = b"Import \"lib.syl\" as lib Yield lib::f(3)";
    let mut input = b"SYMS\x05\x02".to_vec();
    for (name, source) in [
        ("main.syl", entry.as_slice()),
        (
            "lib.syl",
            b"Export Function f(x: Int) returns Int Return x End function".as_slice(),
        ),
    ] {
        input.extend_from_slice(&(name.len() as u16).to_le_bytes());
        input.extend_from_slice(&(source.len() as u32).to_le_bytes());
        input.extend_from_slice(name.as_bytes());
        input.extend_from_slice(source);
    }
    let (key, files) = sources(&input);
    let p = compile_project(
        Path::new(key),
        files[key],
        Profile::P64,
        Edition::Evolution,
        &mut Timings::default(),
        |name| Ok(files[name].to_vec()),
    )
    .unwrap();
    assert_eq!(p.modules()[0].imports[0].target, 1);
    if let Some(paths) = env::var_os("SYLE_SUCCESSOR_RECEIPTS") {
        for directory in env::split_paths(&paths) {
            project_cases(&directory);
        }
    }
}
