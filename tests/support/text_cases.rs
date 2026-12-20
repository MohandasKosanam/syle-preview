use super::cases::{Case, fixtures, hex};

pub fn cases() -> Vec<Case> {
    let mut cases = fixtures(include_str!("../data/text-operations.tsv"));
    let mut add = |id: &str, src: String, tag: &str, out: &str, drops: &[i128], fail: usize| {
        let want = format!("{tag}:{}", hex(out.as_bytes()));
        cases.push(Case {
            id: id.into(),
            edition: "evolution".into(),
            src,
            input: vec![],
            want: [want.clone(), want],
            drops: drops.to_vec(),
            fail,
        });
    };
    let half = "é".repeat(16_384);
    add(
        "TX-max",
        format!(
            "x=\"{half}\" y=concat(x,x) z=clone(y) Display textEquals(y,z) Yield byteLength(z)"
        ),
        "ok",
        "true\n65536\n",
        &[3, 2, 1],
        0,
    );
    let max = "λ".repeat(32_768);
    add(
        "TX-max-literal",
        format!("x=\"{max}\" y=\"\" z=concat(x,y) Yield byteLength(z)"),
        "ok",
        "65536\n",
        &[3, 2, 1],
        0,
    );
    for (id, second, fail) in [("TX-oversize", "a", 0), ("TX-size-before-alloc", "λ", 3)] {
        add(
            id,
            format!("x=\"{max}\" y=\"{second}\" Display \"before\" z=concat(x,y) Yield 0"),
            "R008",
            "before\n",
            &[2, 1],
            fail,
        );
    }
    for (id, depth, tag, out) in [
        ("TX-recurse", 127, "ok", "256\n"),
        ("TX-depth-fault", 128, "R005", ""),
    ] {
        add(
            id,
            format!(
                "Function f(v:borrow Text,n:Int) returns Int Return if n==0 then byteLength(v) else byteLength(v)+f(v,n-1) End function x=\"é\" Yield f(x,{depth})"
            ),
            tag,
            out,
            &[1],
            0,
        );
    }
    cases
}
