//! Independent fixture judgments and SYLS v1 transport encodings for SYL-033.
use std::fmt::Write as _;

const SEED: u64 = 0x033a_412b_b7cd_0845;

#[derive(Clone, Debug)]
pub enum Judgment {
    Resolved,
    Bindings(Vec<u16>),
    Literals(Vec<i64>),
    Reject(String),
}

pub struct SourceCase {
    pub id: String,
    pub category: &'static str,
    pub source: Vec<u8>,
    pub targets: [Judgment; 2],
    pub nodes: Option<usize>,
    pub runtime: [Option<&'static str>; 2],
}

impl SourceCase {
    fn new(id: impl Into<String>, category: &'static str, source: impl Into<Vec<u8>>) -> Self {
        Self {
            id: id.into(),
            category,
            source: source.into(),
            targets: [Judgment::Resolved, Judgment::Resolved],
            nodes: None,
            runtime: [None, None],
        }
    }

    fn both(mut self, judgment: Judgment) -> Self {
        self.targets = [judgment.clone(), judgment];
        self
    }

    fn reject(id: impl Into<String>, category: &'static str, marked: &str, code: &str) -> Self {
        let (source, diagnostic) = marked_diagnostic(marked, code);
        Self::new(id, category, source).both(Judgment::Reject(diagnostic))
    }
}

// Brackets mark the primary span and braces mark the first declaration, if any.
fn marked_diagnostic(marked: &str, code: &str) -> (Vec<u8>, String) {
    let mut source = Vec::new();
    let mut span = [u16::MAX as usize; 4];
    for byte in marked.bytes() {
        match byte {
            b'[' => span[0] = source.len(),
            b']' => span[1] = source.len(),
            b'{' => span[2] = source.len(),
            b'}' => span[3] = source.len(),
            _ => source.push(byte),
        }
    }
    let [start, end, related_start, related_end] = span;
    assert!(start < end && end <= source.len());
    assert!(related_start == u16::MAX as usize || related_start < related_end);
    (
        source,
        format!("{code} {start} {end} {related_start} {related_end}"),
    )
}

fn name_cases(cases: &mut Vec<SourceCase>) {
    for (index, (first, second)) in [
        ("x", "X"),
        ("total", "total2"),
        ("_", "_0"),
        ("plusValue", "plusvalue"),
        ("LET", "let"),
        ("It", "it0"),
    ]
    .into_iter()
    .enumerate()
    {
        let id = |kind| format!("name-{index}-{kind}");
        for (kind, source, bindings) in [
            (
                "independent",
                format!("{first}=3.{second}=7.Yield {second}+{first}+{second}"),
                &[0, 1, 1, 0, 1][..],
            ),
            (
                "earlier",
                format!("Let {first}\tbe 3\r\nLet {second} = ({first}). Yield {second}"),
                &[0, 0, 1, 1],
            ),
        ] {
            cases.push(
                SourceCase::new(id(kind), "name", source)
                    .both(Judgment::Bindings(bindings.to_vec())),
            );
        }
        for (kind, marked, code) in [
            ("missing", format!("Yield [{first}]"), "G001"),
            ("near-match", format!("{first}=1. Yield [{second}]"), "G001"),
            (
                "forward",
                format!("{first}=[{second}]. {second}=1. Yield {first}"),
                "G001",
            ),
            (
                "self",
                format!("{first}=([{first}]). Yield {first}"),
                "G001",
            ),
            (
                "duplicate",
                format!("Let {{{first}}} be 1\r\n[{first}]={first}+2.Yield {first}"),
                "G009",
            ),
            (
                "initializer-first",
                format!("{first}=1. Let {first} be ({first} + [{second}]). Yield {first}"),
                "G001",
            ),
            (
                "second-declaration",
                format!("{first}=1.{{{second}}}=2.Let [{second}]={first}.Yield {first}"),
                "G009",
            ),
        ] {
            cases.push(SourceCase::reject(id(kind), "name", &marked, code));
        }
    }

    let long = format!("_{}x", "a".repeat(997));
    let near = format!("_{}y", "a".repeat(997));
    cases.push(
        SourceCase::new("name-long-exact", "name", format!("{long}=1 Yield {long}"))
            .both(Judgment::Bindings(vec![0, 0])),
    );
    cases.push(SourceCase::reject(
        "name-long-final-byte",
        "name",
        &format!("{long}=1 Yield [{near}]"),
        "G001",
    ));
    cases.push(SourceCase::reject(
        "name-missing-beats-range",
        "name",
        "big=9999999999999999999999. Yield 5+([missing]/1)",
        "G001",
    ));
    cases.push(SourceCase::reject(
        "name-duplicate-beats-range",
        "name",
        "{old}=9999999999999999999999. [old]=old/0. Yield 1",
        "G009",
    ));
    cases.push(SourceCase::reject(
        "name-duplicate-beats-later-missing",
        "name",
        "{first}=1. [first]=first. Yield missing",
        "G009",
    ));
    cases.push(SourceCase::reject(
        "name-first-missing",
        "name",
        "Yield ([one]+two)/three",
        "G001",
    ));
}

fn literal_cases(cases: &mut Vec<SourceCase>) {
    let magnitudes = [
        "0",
        "1",
        "9",
        "10",
        "127",
        "128",
        "255",
        "256",
        "257",
        "32767",
        "32768",
        "65535",
        "65536",
        "16777215",
        "16777216",
        "2147483646",
        "2147483647",
        "2147483648",
        "2147483649",
        "4294967295",
        "4294967296",
        "1099511627776",
        "281474976710656",
        "72057594037927936",
        "9223372036854775806",
        "9223372036854775807",
        "9223372036854775808",
        "9223372036854775809",
        "18446744073709551615",
        "18446744073709551616",
        "999999999999999999999999999999999999",
    ];
    for (index, magnitude) in magnitudes.into_iter().enumerate() {
        for (sign, label) in [("", "positive"), ("-", "negative")] {
            let literal = format!("{sign}{magnitude}");
            let marked = format!("\tYield ([{literal}]).\r\n");
            let (source, diagnostic) = marked_diagnostic(&marked, "G008");
            let judgment = |min, max| {
                literal
                    .parse::<i128>()
                    .ok()
                    .filter(|value| (min..=max).contains(value))
                    .map_or_else(
                        || Judgment::Reject(diagnostic.clone()),
                        |value| Judgment::Literals(vec![i64::try_from(value).unwrap()]),
                    )
            };
            let mut case =
                SourceCase::new(format!("literal-{index:02}-{label}"), "literal", source);
            case.targets = [
                judgment(i32::MIN.into(), i32::MAX.into()),
                judgment(i64::MIN.into(), i64::MAX.into()),
            ];
            cases.push(case);
        }
    }
    for (id, marked) in [
        (
            "literal-first-binding",
            "v=[999999999999999999999]. Yield -999999999999999999999",
        ),
        (
            "literal-first-postfix",
            "Yield ([9223372036854775808]/-9223372036854775809) + 0",
        ),
        (
            "literal-late-operand",
            "Yield ((1+2)+[-9223372036854775809])/0",
        ),
    ] {
        cases.push(SourceCase::reject(id, "literal", marked, "G008"));
    }
    let wide = "9".repeat(2042);
    cases.push(SourceCase::reject(
        "literal-whole-source-budget",
        "literal",
        &format!("Yield [{wide}]"),
        "G008",
    ));
    let (source, only_p32) = marked_diagnostic("x=[2147483648]. Yield 9223372036854775808", "G008");
    let (_, only_p64) = marked_diagnostic("x=2147483648. Yield [9223372036854775808]", "G008");
    let mut case = SourceCase::new("literal-target-first", "literal", source);
    case.targets = [Judgment::Reject(only_p32), Judgment::Reject(only_p64)];
    cases.push(case);
}

fn next_word(state: &mut u64) -> u64 {
    // SplitMix64 fixes the corpus across hosts and Rust versions.
    *state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let mut value = *state;
    value = (value ^ (value >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    value = (value ^ (value >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    value ^ (value >> 31)
}

fn small_literal(state: &mut u64) -> i64 {
    (next_word(state) % 2_000_001) as i64 - 1_000_000
}

fn operator(state: &mut u64) -> &'static str {
    ["+", " plus ", " / ", "\t/\r\n"][(next_word(state) % 4) as usize]
}

fn generated_cases(cases: &mut Vec<SourceCase>) {
    let mut state = SEED;
    for index in 0..64 {
        let id = format!("seed-{index:02}");
        let mut source = " ".repeat((next_word(&mut state) % 80) as usize);
        let names: Vec<_> = (0..1 + next_word(&mut state) % 5)
            .map(|binder| format!("_s{binder}_{:08x}", next_word(&mut state) as u32))
            .collect();
        for (binder, name) in names.iter().enumerate() {
            let initializer = if binder == 0 {
                small_literal(&mut state).to_string()
            } else {
                let previous = &names[(next_word(&mut state) % binder as u64) as usize];
                format!(
                    "({previous}{}{})",
                    operator(&mut state),
                    small_literal(&mut state)
                )
            };
            let statement = match next_word(&mut state) % 3 {
                0 => format!("{name}={initializer}"),
                1 => format!("Let {name} be {initializer}"),
                _ => format!("Let {name} = {initializer}"),
            };
            source.push_str(&statement);
            source.push_str(if next_word(&mut state).is_multiple_of(2) {
                ".\r\n"
            } else {
                "\t"
            });
        }
        let last = names.last().unwrap();
        let op = operator(&mut state);
        let value = small_literal(&mut state);
        let case = match next_word(&mut state) % 5 {
            0 => {
                write!(source, "Yield ({last}{op}[absent_{index}])+{value}").unwrap();
                SourceCase::reject(id, "seed", &source, "G001")
            }
            1 => {
                write!(source, "Yield ({last}{op}[9223372036854775808])+{value}").unwrap();
                SourceCase::reject(id, "seed", &source, "G008")
            }
            2 => {
                write!(source, "Yield ({last}{op}[2147483648])+{value}").unwrap();
                let (source, diagnostic) = marked_diagnostic(&source, "G008");
                let mut case = SourceCase::new(id, "seed", source);
                case.targets[0] = Judgment::Reject(diagnostic);
                case
            }
            _ => {
                write!(
                    source,
                    "Yield ({last}{op}{value}){}{}.",
                    operator(&mut state),
                    names[0]
                )
                .unwrap();
                SourceCase::new(id, "seed", source)
            }
        };
        cases.push(case);
    }
}

fn limit_and_runtime_cases(cases: &mut Vec<SourceCase>) {
    let mut source = " ".repeat(2041);
    source.push_str("Yield 7");
    let mut ceiling = SourceCase::new("limit-source-2048", "limit", source);
    ceiling.nodes = Some(2);
    cases.push(ceiling);

    let mut source = String::new();
    for index in 0..169 {
        write!(source, "b{index}=1 ").unwrap();
    }
    source.push_str("Yield b168");
    let mut bindings: Vec<_> = (0..169).collect();
    bindings.push(168);
    let mut ceiling =
        SourceCase::new("limit-bindings-169", "limit", source).both(Judgment::Bindings(bindings));
    ceiling.nodes = Some(340);
    cases.push(ceiling);

    let source = format!("Yield 1{}.", "+1".repeat(254));
    let mut ceiling = SourceCase::new("limit-nodes-510", "limit", source);
    ceiling.nodes = Some(510);
    cases.push(ceiling);

    for (id, source, p32, p64) in [
        ("runtime-zero-divisor", "Yield 1/0.", Some("R002"), "R002"),
        (
            "runtime-p32-add",
            "Yield 2147483647+1",
            Some("R001"),
            "2147483648",
        ),
        (
            "runtime-p32-divide",
            "Yield -2147483648/-1",
            Some("R001"),
            "2147483648",
        ),
        (
            "runtime-p64-add",
            "Yield [9223372036854775807]+1",
            None,
            "R001",
        ),
        (
            "runtime-p64-divide",
            "Yield [-9223372036854775808]/-1",
            None,
            "R001",
        ),
    ] {
        let mut case = if p32.is_some() {
            SourceCase::new(id, "runtime", source)
        } else {
            let (source, diagnostic) = marked_diagnostic(source, "G008");
            let mut case = SourceCase::new(id, "runtime", source);
            case.targets[0] = Judgment::Reject(diagnostic);
            case
        };
        case.runtime = [p32, Some(p64)];
        cases.push(case);
    }
}

pub fn source_cases() -> Vec<SourceCase> {
    let mut cases = Vec::new();
    name_cases(&mut cases);
    literal_cases(&mut cases);
    generated_cases(&mut cases);
    limit_and_runtime_cases(&mut cases);
    cases
}

pub fn lexical_cases() -> [(&'static str, &'static [u8], &'static str); 8] {
    [
        ("leading-zero", b"Yield -08", "G008 6 9"),
        ("decimal-point", b"Yield 1.23suffix", "G008 6 10"),
        ("numeric-suffix", b"Yield 1hello_0", "G008 6 14"),
        ("separated-minus", b"Yield - 1", "G006 6 7"),
        ("punctuation", b"Yield + @\xff", "G006 8 9"),
        ("bare-cr", b"Yield 0\r", "G007 7 8"),
        ("utf8-scalar", b"Yield 0\xf0\x9f\x8c\x8f", "G007 7 11"),
        ("zero-byte", b"Yield 0\0", "G007 7 8"),
    ]
}

pub fn pack(source: &[u8], tree: &[u8], width: u8) -> Vec<u8> {
    let mut bundle = b"SYLS\x01\x00".to_vec();
    bundle.extend([width, 0]);
    for size in [source.len(), tree.len()] {
        bundle.extend(u16::try_from(size).unwrap().to_le_bytes());
    }
    let (a, b) = bundle
        .iter()
        .chain(source)
        .chain(tree)
        .fold((0_u32, 0_u32), |(a, b), byte| {
            let a = (a + u32::from(*byte)) % 65521;
            (a, (b + a) % 65521)
        });
    bundle.extend(u16::try_from(a).unwrap().to_le_bytes());
    bundle.extend(u16::try_from(b).unwrap().to_le_bytes());
    bundle.extend(source);
    bundle.extend(tree);
    bundle
}

fn tree(source: &[u8], nodes: &[(u8, u16, u16, u16, u16)]) -> Vec<u8> {
    let mut bytes = b"SYLA\x01\x00".to_vec();
    bytes.extend(u16::try_from(source.len()).unwrap().to_le_bytes());
    bytes.extend(u16::try_from(nodes.len()).unwrap().to_le_bytes());
    for &(kind, start, end, left, right) in nodes {
        bytes.push(kind);
        for field in [start, end, left, right] {
            bytes.extend(field.to_le_bytes());
        }
    }
    bytes
}

pub fn malformed_bundles() -> Vec<(String, Vec<u8>)> {
    let source = b"a=1 Yield a+2/3";
    let nodes = [
        (1, 2, 3, 0, 0),
        (5, 0, 1, 1, 0),
        (2, 10, 11, 0, 0),
        (1, 12, 13, 0, 0),
        (1, 14, 15, 0, 0),
        (4, 13, 14, 4, 5),
        (3, 11, 12, 3, 6),
        (6, 10, 15, 7, 0),
    ];
    let valid_tree = tree(source, &nodes);
    let valid = pack(source, &valid_tree, 32);
    let mut cases = Vec::new();

    for length in [0, 1, 4, 8, 12, 15, 16, 17, 30, 31, 40, valid.len() - 1] {
        cases.push((format!("truncate-{length}"), valid[..length].to_vec()));
    }
    for (id, offset, value) in [
        ("outer-magic", 0, b'X'),
        ("outer-version-low", 4, 2),
        ("outer-version-high", 5, 1),
        ("outer-target", 6, 16),
        ("outer-flags", 7, 1),
        ("outer-source-length", 8, 0),
        ("outer-tree-length", 10, 0),
        ("checksum-a", 12, valid[12] ^ 16),
        ("checksum-b", 14, valid[14] ^ 16),
        ("changed-source", 16, b'b'),
        ("changed-tree", 16 + source.len(), b'X'),
    ] {
        let mut mutated = valid.clone();
        mutated[offset] = value;
        cases.push((id.into(), mutated));
    }
    let mut trailer = valid;
    trailer.push(0);
    cases.push(("physical-trailer".into(), trailer));
    cases.push((
        "source-too-large".into(),
        pack(&[b' '; 2049], &valid_tree, 64),
    ));
    cases.push(("tree-too-large".into(), pack(source, &[0; 4619], 64)));
    cases.push((
        "beyond-total-ceiling".into(),
        pack(&[b' '; 2048], &[0; 4619], 64),
    ));

    for (id, offset, value) in [
        ("tree-magic", 0, b'X'),
        ("tree-version", 4, 2),
        ("tree-profile", 5, 32),
        ("tree-source-length", 6, 14),
        ("tree-count-small", 8, 1),
        ("tree-count-cap", 9, 3),
        ("tree-count-mismatch", 8, 9),
    ] {
        let mut mutated = valid_tree.clone();
        mutated[offset] = value;
        cases.push((id.into(), pack(source, &mutated, 32)));
    }
    cases.push((
        "tree-physical-truncation".into(),
        pack(source, &valid_tree[..valid_tree.len() - 1], 32),
    ));
    let mut extra_tree = valid_tree.clone();
    extra_tree.push(0);
    cases.push((
        "tree-physical-trailer".into(),
        pack(source, &extra_tree, 32),
    ));

    for (id, node, replacement) in [
        ("unknown-node", 1, (7, 2, 3, 0, 0)),
        ("empty-span", 1, (1, 2, 2, 0, 0)),
        ("reversed-span", 1, (1, 3, 2, 0, 0)),
        ("span-past-source", 8, (6, 10, 16, 7, 0)),
        ("literal-child", 1, (1, 2, 3, 0, 1)),
        ("reference-child", 3, (2, 10, 11, 1, 0)),
        ("bind-no-child", 2, (5, 0, 1, 0, 0)),
        ("bind-second-child", 2, (5, 0, 1, 1, 1)),
        ("bind-literal-label", 2, (5, 2, 3, 1, 0)),
        ("early-yield", 2, (6, 2, 3, 1, 0)),
        ("wrong-reference-label", 3, (2, 11, 12, 0, 0)),
        ("bad-literal-label", 4, (1, 11, 12, 0, 0)),
        ("wrong-div-label", 6, (4, 11, 12, 4, 5)),
        ("wrong-add-label", 7, (3, 13, 14, 3, 6)),
        ("div-reversed", 6, (4, 13, 14, 5, 4)),
        ("div-reused", 6, (4, 13, 14, 5, 5)),
        ("div-missing-operand", 6, (4, 13, 14, 0, 5)),
        ("div-nonneighbor", 6, (4, 13, 14, 3, 5)),
        ("add-consumed-subtree", 7, (3, 11, 12, 1, 6)),
        ("add-forward", 7, (3, 11, 12, 3, 8)),
        ("yield-wrong-root", 8, (6, 10, 15, 3, 0)),
        ("yield-second-child", 8, (6, 10, 15, 7, 3)),
        ("yield-wrong-span", 8, (6, 0, 1, 7, 0)),
        ("last-not-yield", 8, (5, 0, 1, 7, 0)),
    ] {
        let mut mutated = nodes;
        mutated[node - 1] = replacement;
        cases.push((id.into(), pack(source, &tree(source, &mutated), 64)));
    }
    for (id, source, leaves) in [
        (
            "zero-padded-literal",
            &b"Yield 00"[..],
            [(1, 6, 8, 0, 0), (6, 6, 8, 1, 0)],
        ),
        (
            "separated-sign",
            b"Yield - 1",
            [(1, 6, 9, 0, 0), (6, 6, 9, 1, 0)],
        ),
        (
            "non-digit-tail",
            b"Yield 1x",
            [(1, 6, 8, 0, 0), (6, 6, 8, 1, 0)],
        ),
        (
            "invalid-identifier-tail",
            b"Yield a-1",
            [(2, 6, 9, 0, 0), (6, 6, 9, 1, 0)],
        ),
        (
            "invalid-identifier-start",
            b"Yield 1a",
            [(2, 6, 8, 0, 0), (6, 6, 8, 1, 0)],
        ),
        (
            "non-ascii-identifier",
            b"Yield a\xff",
            [(2, 6, 8, 0, 0), (6, 6, 8, 1, 0)],
        ),
    ] {
        cases.push((id.into(), pack(source, &tree(source, &leaves), 32)));
    }
    let dangling = [(1, 2, 3, 0, 0), (1, 12, 13, 0, 0), (6, 12, 13, 2, 0)];
    cases.push((
        "dangling-before-yield".into(),
        pack(source, &tree(source, &dangling), 64),
    ));
    let dangling = [
        (1, 2, 3, 0, 0),
        (1, 12, 13, 0, 0),
        (5, 0, 1, 2, 0),
        (1, 14, 15, 0, 0),
        (6, 14, 15, 4, 0),
    ];
    cases.push((
        "dangling-before-bind".into(),
        pack(source, &tree(source, &dangling), 64),
    ));
    cases
}
