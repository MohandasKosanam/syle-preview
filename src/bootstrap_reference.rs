//! Test-only wire projection of the production Genesis lexer and postorder parser.
use crate::{
    Edition,
    ir::Op,
    lexer::{self, Kind, Token},
    parser,
    source::{Diagnostic, Span},
};
use std::{env, fmt::Write as _, fs};

#[path = "../tests/support/bootstrap_cases.rs"]
mod bootstrap_cases;
use bootstrap_cases::{Expectation, cases};

const SOURCE_LIMIT: usize = 2048;
const RECORD_LIMIT: usize = 512;

fn u16_bytes(value: usize) -> [u8; 2] {
    u16::try_from(value)
        .expect("bounded wire field")
        .to_le_bytes()
}

fn header(magic: &[u8; 4], source_len: usize) -> Vec<u8> {
    let mut bytes = magic.to_vec();
    bytes.extend([1, 0]);
    bytes.extend(u16_bytes(source_len));
    bytes
}

fn push_record(bytes: &mut Vec<u8>, kind: u8, span: Span) {
    bytes.push(kind);
    bytes.extend(u16_bytes(span.start));
    bytes.extend(u16_bytes(span.end));
}

fn token_kind(kind: Kind) -> u8 {
    match kind {
        Kind::Eof => 0,
        Kind::Name => 1,
        Kind::Int => 2,
        Kind::Assign => 3,
        Kind::Let => 4,
        Kind::Be => 5,
        Kind::Yield => 6,
        Kind::Dot => 7,
        Kind::Plus => 8,
        Kind::PlusWord => 9,
        Kind::Div => 10,
        Kind::Open => 11,
        Kind::Close => 12,
        Kind::Eq => 13,
        Kind::Gt => 14,
        Kind::Exceeds => 15,
        Kind::If => 16,
        Kind::Then => 17,
        Kind::Else => 18,
        Kind::True => 19,
        Kind::False => 20,
        Kind::It => 21,
        other => panic!("unclassified Genesis token {other:?}"),
    }
}

fn error_kind(diagnostic: &Diagnostic) -> u8 {
    match diagnostic.code {
        "G006" => 240,
        "G007" => 241,
        "G008" => 242,
        other => panic!("unclassified lexical diagnostic {other}"),
    }
}

fn lexical_tape(source: &[u8], tokens: &[Token], error: Option<&Diagnostic>) -> Vec<u8> {
    let mut tape = header(b"SYLT", source.len());
    for token in &tokens[..tokens.len() - 1] {
        push_record(&mut tape, token_kind(token.kind), token.span);
    }
    if let Some(error) = error {
        push_record(&mut tape, error_kind(error), error.span);
    }
    let end = source.len();
    push_record(&mut tape, 0, Span::new(end, end));
    tape
}

fn unsupported(span: Span) -> Diagnostic {
    Diagnostic::new("B103", "bootstrap", span, "outside the arithmetic profile")
}

fn tree_projection(source: &[u8], tokens: &[Token]) -> Result<Vec<u8>, Diagnostic> {
    if let Some(token) = tokens
        .iter()
        .find(|token| (14..=20).contains(&token_kind(token.kind)))
    {
        return Err(unsupported(token.span));
    }
    let unit = parser::parse(source, tokens, Edition::Genesis, true)?;
    assert!(unit.root.len() <= RECORD_LIMIT);
    let mut tree = header(b"SYLA", source.len());
    tree.extend(u16_bytes(unit.root.len()));
    let mut operand_ids = Vec::new();
    for (index, node) in unit.root.iter().enumerate() {
        let span = node.origin.span;
        let (kind, first, second) = match node.op {
            Op::Int(_) | Op::Read(_) => {
                operand_ids.push(index + 1);
                (if matches!(node.op, Op::Int(_)) { 1 } else { 2 }, 0, 0)
            }
            Op::Add | Op::Div => {
                let right = operand_ids.pop().expect("right operand");
                let left = operand_ids.pop().expect("left operand");
                operand_ids.push(index + 1);
                (if matches!(node.op, Op::Add) { 3 } else { 4 }, left, right)
            }
            Op::Bind(_) | Op::Yield => {
                let child = operand_ids.pop().expect("statement expression");
                assert!(operand_ids.is_empty());
                (if matches!(node.op, Op::Bind(_)) { 5 } else { 6 }, child, 0)
            }
            _ => return Err(unsupported(span)),
        };
        push_record(&mut tree, kind, span);
        tree.extend(u16_bytes(first));
        tree.extend(u16_bytes(second));
    }
    assert!(operand_ids.is_empty());
    Ok(tree)
}

fn reference(source: &[u8]) -> (Vec<u8>, Result<Vec<u8>, Diagnostic>) {
    assert!(
        source.len() <= SOURCE_LIMIT,
        "source outside the shared corpus"
    );
    match lexer::lex(source, Edition::Genesis) {
        Ok((tokens, _)) => {
            assert!(
                tokens.len() <= RECORD_LIMIT,
                "tokens outside the shared corpus"
            );
            (
                lexical_tape(source, &tokens, None),
                tree_projection(source, &tokens),
            )
        }
        Err(error) => {
            // A failed production lex returns no tokens. Recover its valid
            // prefix with the same lexer, with no probe of later source bytes.
            let (prefix, _) = lexer::lex(&source[..error.span.start], Edition::Genesis)
                .expect("production lexer prefix before its first error");
            assert!(prefix.len() < RECORD_LIMIT);
            (lexical_tape(source, &prefix, Some(&error)), Err(error))
        }
    }
}

fn hex(bytes: &[u8]) -> String {
    let mut result = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        write!(result, "{byte:02x}").unwrap();
    }
    result
}

#[test]
fn export_production_genesis_bootstrap_reference() {
    let output = env::var_os("SYLE_BOOTSTRAP_REFERENCE_RESULTS");
    let mut rows = String::from("id\tsource_hex\ttape_hex\ttree_hex\tdiagnostic\n");
    for case in cases() {
        let (tape, actual) = reference(&case.source);
        match case.expectation {
            Expectation::ExactTree(expected) => {
                assert_eq!(actual.as_ref().unwrap(), &expected, "{}", case.id);
            }
            Expectation::Valid => {
                assert!(actual.is_ok(), "{} {actual:?}", case.id);
            }
            Expectation::Diagnostic(code, start, end) => {
                let actual = actual.as_ref().unwrap_err();
                assert_eq!(
                    (actual.code, actual.span),
                    (code, Span::new(start, end)),
                    "{}",
                    case.id
                );
            }
        }
        if output.is_some() {
            let (tree, diagnostic) = match actual {
                Ok(tree) => (hex(&tree), "-".to_owned()),
                Err(error) => (
                    "-".into(),
                    format!("{} {} {}", error.code, error.span.start, error.span.end),
                ),
            };
            writeln!(
                rows,
                "{}\t{}\t{}\t{tree}\t{diagnostic}",
                case.id,
                hex(&case.source),
                hex(&tape)
            )
            .unwrap();
        }
    }
    if let Some(output) = output {
        fs::write(output, rows).unwrap();
    }
}
