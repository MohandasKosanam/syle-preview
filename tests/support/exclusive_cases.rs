use super::cases::{Case, fixtures, hex};

pub fn cases() -> Vec<Case> {
    let mut cases = fixtures(include_str!("../data/exclusive-borrowing.tsv"));
    let params = (0..62)
        .map(|i| format!("b{i}:borrow Array<Bool>"))
        .collect::<Vec<_>>()
        .join(",");
    let args = (0..62)
        .map(|i| format!("b{i}"))
        .collect::<Vec<_>>()
        .join(",");
    let shared = ["flags"; 62].join(",");
    let output = format!("ok:{}", hex(b"true\n128\n128\n"));
    cases.push(Case {
        id: "MB-wide".into(),
        edition: "evolution".into(),
        src: format!(
            "Function step(n:Int,v:borrow mutable Array<Int>,{params}) returns Int Set v[0] to v[0]+1 If n==0 then Display b61[0] End if Return if n==0 then v[0] else step(n-1,v,{args}) End function a=[0] flags=[true] Display step(127,a,{shared}) Yield a[0]"
        ),
        input: vec![],
        want: [output.clone(), output],
        drops: vec![2, 1],
        fail: 0,
    });
    cases
}
