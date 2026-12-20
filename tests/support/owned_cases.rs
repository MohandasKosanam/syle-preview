use std::{fs, path::Path};
pub struct Case {
    pub id: String,
    pub edition: String,
    pub src: String,
    pub input: Vec<u8>,
    pub want: [String; 2],
    pub drops: Vec<i128>,
    pub fail: usize,
}
pub fn hex(bytes: &[u8]) -> String {
    if bytes.is_empty() {
        return "-".into();
    }
    bytes.iter().map(|x| format!("{x:02x}")).collect()
}
pub fn unhex(s: &str) -> Vec<u8> {
    if s == "-" {
        return vec![];
    }
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
        .collect()
}
pub fn cases() -> Vec<Case> {
    let mut cases = fixtures(include_str!("../data/ownership.tsv"));
    generated(&mut cases);
    cases
}
pub fn fixtures(data: &str) -> Vec<Case> {
    let mut cases = Vec::new();
    for row in data.lines().skip(1) {
        let fields: Vec<_> = row.split('\t').collect();
        let [id, edition, src, input, a, b, drops, fail] = fields[..] else {
            panic!("{row}")
        };
        let src = if let Some(name) = src.strip_prefix('@') {
            fs::read_to_string(
                Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join(format!("examples/evolution/{name}.syl")),
            )
            .unwrap()
        } else {
            src.into()
        };
        cases.push(Case {
            id: id.into(),
            edition: edition.into(),
            src,
            input: unhex(input),
            want: [a.into(), b.into()],
            drops: if drops == "-" {
                vec![]
            } else {
                drops.split(',').map(|s| s.parse().unwrap()).collect()
            },
            fail: fail.parse().unwrap(),
        });
    }
    cases
}
fn generated(cases: &mut Vec<Case>) {
    let mut add = |id: String, src: String, out: String, drops: Vec<i128>| {
        let want = format!("ok:{}", hex(out.as_bytes()));
        cases.push(Case {
            id,
            edition: "evolution".into(),
            src,
            input: vec![],
            want: [want.clone(), want],
            drops,
            fail: 0,
        });
    };
    // Expected strings and destruction identities follow directly from the
    // construction, independently of the compiler and the tape observer.
    let mut seed = 0x1300_2026u32;
    for i in 1..=64 {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let n = i128::from(seed % 8 + 1);
        let word = format!("w{i}");
        let (src, out, drops) = match i % 4 {
            0 => (
                format!(
                    "Function pass(x:Text) returns Text Return x End function a=\"{word}\" b=pass(a) Display b Display b Yield {n}"
                ),
                format!("{word}\n{word}\n{n}\n"),
                vec![1],
            ),
            1 => (
                format!(
                    "a=\"{word}\" i=0 While i<{n} do b=a Set a to \"next\" Display b Set i to i+1 End while Yield i"
                ),
                format!("{word}\n{}{n}\n", "next\n".repeat(n as usize - 1)),
                (1..=n + 1).collect(),
            ),
            2 => (
                format!(
                    "a=\"{word}\" If {n}>4 then b=a Display b else Display a End if Set a to \"done\" Display a Yield 0"
                ),
                format!("{word}\ndone\n0\n"),
                vec![1, 2],
            ),
            _ => (
                format!(
                    "Function walk(n:Int) returns Int x=\"{word}\" Display x Return if n==1 then 1 else 1+walk(n-1) End function Yield walk({n})"
                ),
                format!("{}{n}\n", format!("{word}\n").repeat(n as usize)),
                (1..=n).rev().collect(),
            ),
        };
        add(format!("OD-{i:03}"), src, out, drops);
    }
    add(
        "OS-loop".into(),
        "i=0 While i<4096 do x=\"cycle\" Set i to i+1 End while Yield i".into(),
        "4096\n".into(),
        (1..=4096).collect(),
    );
    add(
        "OS-size".into(),
        format!("x=\"{}\" Display x Yield 0", "λ".repeat(32768)),
        format!("{}\n0\n", "λ".repeat(32768)),
        vec![1],
    );
    let params = (0..64)
        .map(|i| format!("x{i}:Text"))
        .collect::<Vec<_>>()
        .join(",");
    let args = (0..64)
        .map(|i| format!("\"{i}\""))
        .collect::<Vec<_>>()
        .join(",");
    add(
        "OS-wide".into(),
        format!(
            "Function f({params}) returns Text Return x63 End function Display f({args}) Yield 0"
        ),
        "63\n0\n".into(),
        (1..64).rev().chain([64]).collect(),
    );
    let locals = (0..373)
        .map(|i| format!("x{i}=id({i}) "))
        .collect::<String>();
    let sum = (0..373)
        .map(|i| format!("x{i}"))
        .collect::<Vec<_>>()
        .join("+");
    add(
        "OS-deep".into(),
        format!(
            "Function id(x:Int) returns Int Return x End function Function deep(n:Int,t:Text) returns Int local=\"live\" v=0 If n>0 then {locals} Set v to deep(n-1,t)+{sum} else Display t End if Return v End function Yield deep(127,\"bottom\")"
        ),
        "bottom\n8811006\n".into(),
        [129, 1].into_iter().chain((2..129).rev()).collect(),
    );
}
