//! Shared SYL-032 differential inputs and independently specified examples.

use std::fmt::Write as _;

const SEED: u64 = 0x032a_78d2_b46c_5e9f;

pub struct CorpusCase {
    pub id: String,
    pub source: Vec<u8>,
    pub expectation: Expectation,
}

pub enum Expectation {
    ExactTree(Vec<u8>),
    Diagnostic(&'static str, usize, usize),
    Valid,
}

pub fn tree_bytes(source_length: u16, nodes: &[(u8, u16, u16, u16, u16)]) -> Vec<u8> {
    let mut tree = b"SYLA\x01\x00".to_vec();
    tree.extend(source_length.to_le_bytes());
    tree.extend((nodes.len() as u16).to_le_bytes());
    for &(kind, start, end, left, right) in nodes {
        tree.push(kind);
        for value in [start, end, left, right] {
            tree.extend(value.to_le_bytes());
        }
    }
    tree
}

fn exact(id: &str, source: &[u8], nodes: &[(u8, u16, u16, u16, u16)]) -> CorpusCase {
    CorpusCase {
        id: id.into(),
        source: source.to_vec(),
        expectation: Expectation::ExactTree(tree_bytes(source.len() as u16, nodes)),
    }
}

fn error(id: &str, source: &[u8], code: &'static str, start: usize, end: usize) -> CorpusCase {
    CorpusCase {
        id: id.into(),
        source: source.to_vec(),
        expectation: Expectation::Diagnostic(code, start, end),
    }
}

fn next_word(state: &mut u64) -> u64 {
    // SplitMix64 is reproducible across hosts and Rust versions.
    *state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let mut value = *state;
    value = (value ^ (value >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    value = (value ^ (value >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    value ^ (value >> 31)
}

fn atom(source: &mut String, state: &mut u64, depth: usize) {
    let choice = next_word(state);
    match choice % 6 {
        0 | 1 if depth > 0 => {
            source.push('(');
            expression(source, state, depth - 1);
            source.push(')');
        }
        2 => source.push_str("_A17"),
        3 => source.push_str("Plus"),
        4 => write!(source, "-{}", choice % 997).unwrap(),
        _ => write!(source, "{}", choice % 997).unwrap(),
    }
}

fn expression(source: &mut String, state: &mut u64, depth: usize) {
    atom(source, state, depth);
    for _ in 0..next_word(state) % 4 {
        let operator = [" + ", "\tplus\t", "/", "\r\n/ "][(next_word(state) % 4) as usize];
        source.push_str(operator);
        atom(source, state, depth);
    }
}

pub fn cases() -> Vec<CorpusCase> {
    let mut cases = vec![
        exact("integer", b"Yield -0.", &[(1, 6, 8, 0, 0), (6, 6, 8, 1, 0)]),
        exact(
            "arithmetic",
            b"Let total be -7.\r\nnext=total plus 8/2.\nYield (next+3) / 2 / 1.",
            &[
                (1, 13, 15, 0, 0),
                (5, 4, 9, 1, 0),
                (2, 23, 28, 0, 0),
                (1, 34, 35, 0, 0),
                (1, 36, 37, 0, 0),
                (4, 35, 36, 4, 5),
                (3, 29, 33, 3, 6),
                (5, 18, 22, 7, 0),
                (2, 46, 50, 0, 0),
                (1, 51, 52, 0, 0),
                (3, 50, 51, 9, 10),
                (1, 56, 57, 0, 0),
                (4, 54, 55, 11, 12),
                (1, 60, 61, 0, 0),
                (4, 58, 59, 13, 14),
                (6, 45, 61, 15, 0),
            ],
        ),
        exact(
            "group-span",
            b"Yield ((1)) .",
            &[(1, 8, 9, 0, 0), (6, 6, 11, 1, 0)],
        ),
        exact(
            "add-associativity",
            b"Yield 1 plus 2+3",
            &[
                (1, 6, 7, 0, 0),
                (1, 13, 14, 0, 0),
                (3, 8, 12, 1, 2),
                (1, 15, 16, 0, 0),
                (3, 14, 15, 3, 4),
                (6, 6, 16, 5, 0),
            ],
        ),
        exact(
            "unresolved",
            b"Yield undefined",
            &[(2, 6, 15, 0, 0), (6, 6, 15, 1, 0)],
        ),
        exact(
            "wide-integer",
            b"Yield 999999999999999999999",
            &[(1, 6, 27, 0, 0), (6, 6, 27, 1, 0)],
        ),
        error("empty", b"", "G011", 0, 0),
        error("missing-yield", b"x = 1\r\n", "G011", 7, 7),
        error("unknown-instruction", b"Display 1\nYield 0", "G002", 0, 7),
        error("missing-equals", b"x 1\nYield 0", "G002", 0, 1),
        error("wrong-equals", b"x == 1\nYield 0", "G006", 2, 4),
        error("double-yield", b"Yield 1\nYield 2", "G011", 8, 13),
        error("nonfinal-yield", b"Yield 1.\nextra=2", "G011", 9, 14),
        error("missing-operand", b"Yield 1 +", "G004", 9, 9),
        error("missing-close", b"Yield (1+2", "G006", 10, 10),
        error("unexpected-close", b"Yield 1)", "G006", 7, 8),
        error("duplicate-period", b"Yield 1..", "G010", 8, 9),
        error("reserved-explicit", b"Let plus = 1\nYield 0", "G013", 4, 8),
        error("reserved-implicit", b"it = 1\nYield 0", "G013", 0, 2),
        error("reserved-operand", b"Yield it", "G012", 6, 8),
        error("integer-leading-zero", b"Yield -08", "G008", 6, 9),
        error("integer-fraction", b"Yield 1.23suffix", "G008", 6, 10),
        error("integer-suffix", b"Yield 1hello_0", "G008", 6, 14),
        error("minus-space", b"Yield - 1", "G006", 6, 7),
        error("lexical-precedence", b"Yield + @\xff", "G006", 8, 9),
        error("single-cr", b"Yield 0\r", "G007", 7, 8),
        error("utf8-two", b"Yield 0\xc2\xa2", "G007", 7, 9),
        error("utf8-three", b"Yield 0\xe2\x82\xac", "G007", 7, 10),
        error("utf8-four", b"Yield 0\xf0\x9f\x8c\x8f", "G007", 7, 11),
        error("utf8-overlong", b"Yield 0\xe0\x9f\x80", "G007", 7, 8),
        error("utf8-surrogate", b"Yield 0\xed\xa0\x80", "G007", 7, 8),
        error(
            "utf8-out-of-range",
            b"Yield 0\xf4\x90\x80\x80",
            "G007",
            7,
            8,
        ),
        error("utf8-truncated", b"Yield 0\xf0\x90\x80", "G007", 7, 8),
        error("zero-byte", b"Yield 0\0", "G007", 7, 8),
    ];

    let mut source = vec![b' '; 63];
    source.extend_from_slice(b"\r\nYield _");
    source.extend([b'a'; 70]);
    source.extend_from_slice(b" plus -");
    source.extend([b'9'; 70]);
    cases.push(exact(
        "source-chunk-edges",
        &source,
        &[
            (2, 71, 142, 0, 0),
            (1, 148, 219, 0, 0),
            (3, 143, 147, 1, 2),
            (6, 71, 219, 3, 0),
        ],
    ));

    let mut source = vec![b' '; 63];
    source.extend_from_slice(b"\xf0\x9f\x8c\x8f");
    cases.push(error("split-utf8-scalar", &source, "G007", 63, 67));

    let mut state = SEED;
    for index in 0..64 {
        let mut source = " ".repeat((next_word(&mut state) % 67) as usize);
        let binders = ["_A17", "Plus", "tmp", "third"];
        for (binding, name) in binders
            .iter()
            .take((next_word(&mut state) % 5) as usize)
            .enumerate()
        {
            match (index + binding) % 3 {
                0 => write!(source, "{name}=").unwrap(),
                1 => write!(source, "Let {name}\tbe ").unwrap(),
                _ => write!(source, "Let {name} = ").unwrap(),
            }
            expression(&mut source, &mut state, 2);
            source.push_str(if next_word(&mut state).is_multiple_of(2) {
                ".\r\n"
            } else {
                "\n"
            });
        }
        source.push_str("Yield ");
        expression(&mut source, &mut state, 2);
        if next_word(&mut state).is_multiple_of(2) {
            source.push('.');
        }
        source.push_str("\t\n");
        cases.push(CorpusCase {
            id: format!("seed-{index:02}"),
            source: source.into_bytes(),
            expectation: Expectation::Valid,
        });
    }
    cases
}
