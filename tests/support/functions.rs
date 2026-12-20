use super::*;

#[test]
fn function_conformance() {
    let dir = workspace("functions");
    let mut suite = Suite {
        dir: &dir.0,
        rows: "id\tedition\tprofile\tstage\tstdin_hex\texpected\tobserved\tdisposition\n".into(),
    };
    fixtures(&mut suite, include_str!("../data/functions.tsv"));
    // Independent closed forms or iterative calculations. Vary data and source.
    let mut seed = 0x5120_2026u32;
    for i in 0..64 {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let n = (seed >> 16) % 12 + 1;
        let k = (seed >> 8) % 23 + 1;
        let (src, input, out) = match i % 4 {
            0 => (
                format!(
                    "Function sum(n:Int) returns Int Return if n==0 then 0 else n+sum(n-1) End function Yield sum({n})+{k}"
                ),
                String::new(),
                format!("{}", n * (n + 1) / 2 + k),
            ),
            1 => (
                format!(
                    "Function even(n:Int) returns Bool Return if n==0 then true else odd(n-1) End function Function odd(n:Int) returns Bool Return if n==0 then false else even(n-1) End function Yield if even({n}+{k}) then 1 else 0"
                ),
                String::new(),
                u32::from((n + k).is_multiple_of(2)).to_string(),
            ),
            2 => (
                format!(
                    "Function scale(x:Int) returns Int Set x to x*{k} Display x Return x End function a=0 Read a Yield scale(a)+a"
                ),
                format!("{n}\n"),
                format!("{}\n{}", n * k, n * (k + 1)),
            ),
            _ => {
                let mut a = n;
                let mut b = k;
                while a != b {
                    if a > b { a -= b } else { b -= a }
                }
                (
                    format!(
                        "Function gcd(a:Int,b:Int) returns Int Return if b==0 then a else gcd(b,a%b) End function Yield gcd({n},{k})"
                    ),
                    String::new(),
                    a.to_string(),
                )
            }
        };
        let expected = format!("ok:{}", channel(format!("{out}\n").as_bytes()));
        suite.check(
            &format!("FD-{:03}", i + 1),
            src.as_bytes(),
            input.as_bytes(),
            "evolution",
            [&expected; 2],
        );
    }
    if let Some(path) = env::var_os("SYLE_FUNCTION_RESULTS") {
        fs::write(path, suite.rows).unwrap();
    }
}

#[test]
fn normalized_functions_agree() {
    for profile in [Profile::P32, Profile::P64] {
        let compile = |src: &[u8]| {
            compile_edition(src, profile, Edition::Evolution, &mut Timings::default()).unwrap()
        };
        let a = compile(include_bytes!(
            "../../examples/evolution/recursive-factorial.syl"
        ));
        let b = compile(include_bytes!(
            "../../examples/evolution/recursive-factorial-english.syl"
        ));
        assert_eq!(a.signatures(), b.signatures());
        assert_eq!(a.functions()[0].code, b.functions()[0].code);
        assert_eq!(a.instructions(), b.instructions());
        assert_eq!(a.literals(), b.literals());
    }
}

#[test]
fn stack_envelope() {
    for n in [47, 48, 5000] {
        let src = format!(
            "Function f(x:Int) returns Int Return x End function Yield {}1{}",
            "f(".repeat(n),
            ")".repeat(n)
        );
        let result = compile_edition(
            src.as_bytes(),
            Profile::P64,
            Edition::Evolution,
            &mut Timings::default(),
        );
        if n == 47 {
            result.unwrap();
        } else {
            let error = result.unwrap_err();
            assert_eq!(error.code, "C001");
            assert!(
                error
                    .render(Path::new("nested.syl"), src.as_bytes())
                    .contains("Evolution compiler resource limit")
            );
        }
    }
    let dir = workspace("frames");
    let mut suite = Suite {
        dir: &dir.0,
        rows: String::new(),
    };
    for count in [128, 129] {
        let mut src = String::new();
        for i in 0..count {
            let next = if i + 1 == count {
                "7".into()
            } else {
                format!("f{}()", i + 1)
            };
            src.push_str(&format!(
                "Function f{i}() returns Int Return {next} End function "
            ));
        }
        src.push_str("Yield f0()");
        let want = if count == 128 { "ok:370a" } else { "R005:-" };
        suite.check("chain", src.as_bytes(), b"", "evolution", [want; 2]);
    }
    let list = |n: usize, make: fn(usize) -> String| (0..n).map(make).collect::<Vec<_>>().join(",");
    let params = list(64, |i| format!("x{i}:Int"));
    let args = list(64, |i| i.to_string());
    let pass = list(64, |i| {
        if i == 0 {
            "x0-1".into()
        } else {
            format!("x{i}")
        }
    });
    let src = format!(
        "Function f({params}) returns Int Return if x0==0 then x63 else f({pass}) End function Yield f(127,{})",
        &args[2..]
    );
    suite.check("wide", src.as_bytes(), b"", "evolution", ["ok:36330a"; 2]);
    let wide = format!("Function f({params},extra:Int) returns Int Return 0 End function Yield 0");
    assert_eq!(
        compile_edition(
            wide.as_bytes(),
            Profile::P64,
            Edition::Evolution,
            &mut Timings::default()
        )
        .unwrap_err()
        .code,
        "C001"
    );
    // Keep distinct dynamic values live across calls to force spills.
    let live = (0..340)
        .map(|i| format!("x{i}=id({i}) "))
        .collect::<String>();
    let total = (0..340)
        .map(|i| format!("x{i}"))
        .collect::<Vec<_>>()
        .join("+");
    let deep = format!(
        "Function id(n:Int) returns Int Return n End function Function deep(n:Int) returns Int v=0 If n>0 then {live} Set v to deep(n-1)+{total} End if Return v End function Yield deep(127)"
    );
    let expected = format!(
        "ok:{}",
        channel(format!("{}\n", 127 * 339 * 340 / 2).as_bytes())
    );
    suite.check(
        "deep spills",
        deep.as_bytes(),
        b"",
        "evolution",
        [&expected; 2],
    );
    let locals = (0..600)
        .map(|i| format!("x{i}=id({i}) "))
        .collect::<String>();
    let sum = (0..600)
        .map(|i| format!("x{i}"))
        .collect::<Vec<_>>()
        .join("+");
    for body in [
        format!("Function huge() returns Int {locals} Return {sum} End function Yield huge()"),
        format!("{locals} Yield {sum}"),
    ] {
        let src = format!("Function id(n:Int) returns Int Return n End function {body}");
        let result = build(&dir.0, src.as_bytes(), "evolution");
        let err = String::from_utf8_lossy(&result.stderr);
        assert!(err.contains("native frame exceeds"), "{err}");
        assert!(!result.status.success() && !dir.0.join("program.exe").exists());
    }
}
