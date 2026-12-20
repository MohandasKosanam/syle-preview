//! SYL-GRAM-003, SYL-MEM-002, SYL-SEC-001. Source trees and independent
//! expectations are shared by the CLI and native accounting tests.
use std::{collections::BTreeMap, fs, path::Path};

#[derive(Clone, Debug)]
pub enum Expected {
    Reject(&'static str, &'static str), // source, diagnostic
    Run(&'static str, String),          // status tag, exact stdout
}
use Expected::*;
fn ok(out: impl Into<String>) -> Expected {
    Run("ok", out.into())
}
fn fault(code: &'static str, out: &str) -> Expected {
    Run(code, out.into())
}
fn bad(code: &'static str) -> Expected {
    Reject("main.syl", code)
}
fn lib_bad(code: &'static str) -> Expected {
    Reject("lib.syl", code)
}
pub struct Tree {
    pub id: String,
    pub files: BTreeMap<String, Vec<u8>>,
    pub want: [Expected; 2],
    pub drops: Vec<i128>,
    pub fail: usize,
}
impl Tree {
    fn new(id: &str, main: impl AsRef<[u8]>, want: Expected) -> Self {
        Self {
            id: id.into(),
            files: BTreeMap::from([("main.syl".into(), main.as_ref().into())]),
            want: [want.clone(), want],
            drops: vec![],
            fail: 0,
        }
    }
    fn file(mut self, name: &str, bytes: impl AsRef<[u8]>) -> Self {
        assert!(
            self.files
                .insert(name.into(), bytes.as_ref().into())
                .is_none()
        );
        self
    }
    fn drops(mut self, ids: &[i128]) -> Self {
        self.drops = ids.into();
        self
    }
    fn narrow(mut self, want: Expected) -> Self {
        self.want[0] = want;
        self
    }
    pub fn load(&self, name: &str) -> std::io::Result<Vec<u8>> {
        self.files
            .get(name)
            .cloned()
            .ok_or_else(|| std::io::ErrorKind::NotFound.into())
    }
}
const IMPORT: &str = "Import \"lib.syl\" as m\n";
const INC: &str = "Export Function inc(x:Int) returns Int Return x+1 End function";
fn pair(id: &str, lib: &str, main: &str, want: Expected) -> Tree {
    Tree::new(id, format!("{IMPORT}{main}"), want).file("lib.syl", lib)
}
pub fn cases() -> Vec<Tree> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/evolution/modules");
    let read = |name: &str| fs::read(root.join(name)).unwrap();
    let mut v = vec![
        Tree::new("demo-total", read("main.syl"), ok("150\n"))
            .file("calculations.syl", read("calculations.syl"))
            .drops(&[1]),
        Tree::new("demo-for-each", read("iteration-main.syl"), ok("60\n"))
            .file("iteration.syl", read("iteration.syl"))
            .drops(&[1]),
        Tree::new(
            "demo-search",
            read("search-main.syl"),
            ok("14\n1\n3\n3\n7\n-1\n1\n"),
        )
        .file("search.syl", read("search.syl"))
        .file("sort.syl", read("sort.syl"))
        .drops(&[1]),
        Tree::new(
            "demo-messages",
            read("messages-main.syl"),
            ok("Hello, Syle\nSyle\n11\n"),
        )
        .file("messages.syl", read("messages.syl"))
        .drops(&[2, 3, 1]),
        Tree::new("demo-diamond", read("diamond-main.syl"), ok("18\n10\n"))
            .file("left.syl", read("left.syl"))
            .file("right.syl", read("right.syl"))
            .file("calculations.syl", read("calculations.syl"))
            .drops(&[1]),
        Tree::new(
            "demo-fault",
            read("fault-main.syl"),
            fault("R007", "first value\n7\n"),
        )
        .file("fault.syl", read("fault.syl"))
        .drops(&[2, 1]),
    ];
    syntax(&mut v);
    values(&mut v);
    graphs(&mut v);
    assert!(v.len() >= 100);
    seeded(&mut v);
    v
}
fn syntax(v: &mut Vec<Tree>) {
    for (id, path) in [
        ("empty", ""),
        ("absolute", "/a.syl"),
        ("drive", "C:/a.syl"),
        ("drive-relative", "C:a.syl"),
        ("unc", "//host/share/a.syl"),
        ("device", "//?/C:/a.syl"),
        ("parent", "../a.syl"),
        ("interior-parent", "d/../a.syl"),
        ("dot", "./a.syl"),
        ("interior-dot", "d/./a.syl"),
        ("empty-component", "d//a.syl"),
        ("trailing-slash", "a.syl/"),
        ("no-stem", ".syl"),
        ("suffix", "a.SYL"),
        ("no-suffix", "a"),
        ("double-suffix", "a.syl.syl"),
        ("space", "a b.syl"),
        ("trailing-space", "a.syl "),
        ("component-dot", "a./b.syl"),
        ("unicode", "café.syl"),
        ("device-name", "CON.syl"),
        ("device-dir", "nul/b.syl"),
        ("printer", "PrN.syl"),
        ("serial", "com1.syl"),
        ("parallel", "LPT9.syl"),
        ("stream", "a:stream.syl"),
        ("wildcard", "*.syl"),
        ("url", "https://host/a.syl"),
        ("percent", "%2e%2e/a.syl"),
        ("backslash", r"d\\a.syl"),
        ("escaped", r"a\n.syl"),
    ] {
        v.push(Tree::new(
            &format!("path-{id}"),
            format!("Import \"{path}\" as lib Yield 0"),
            bad("M001"),
        ));
    }
    v.push(Tree::new(
        "component-limit",
        format!("Import \"{}.syl\" as lib Yield 0", "a".repeat(252)),
        bad("M001"),
    ));
    v.push(Tree::new(
        "path-limit",
        format!("Import \"{}a.syl\" as lib Yield 0", "folder/".repeat(146)),
        bad("M001"),
    ));
    for (id, main, code) in [
        ("alias-missing", "Import \"lib.syl\" Yield 0", "G006"),
        ("alias-number", "Import \"lib.syl\" as 5 Yield 0", "G006"),
        (
            "alias-reserved",
            "Import \"lib.syl\" as Yield Yield 0",
            "G006",
        ),
        ("path-unquoted", "Import lib as m Yield 0", "G006"),
        (
            "duplicate-alias",
            "Import \"other.syl\" as m Yield 0",
            "G009",
        ),
        (
            "duplicate-target",
            "Import \"lib.syl\" as n Yield 0",
            "G009",
        ),
        ("alias-binding", "m=1 Yield m", "G009"),
        (
            "alias-param",
            "Function f(m:Int) returns Int Return m End function Yield 0",
            "G009",
        ),
        (
            "alias-function",
            "Function m() returns Int Return 1 End function Yield 0",
            "G009",
        ),
        ("alias-record", "Record m(x:Int) Yield 0", "G009"),
        ("unknown-alias", "Yield n::inc(1)", "G001"),
        ("case-alias", "Yield M::inc(1)", "G001"),
        ("case-member", "Yield m::Inc(1)", "G001"),
        ("unknown-member", "Yield m::missing()", "G001"),
        ("unqualified", "Yield inc(1)", "G001"),
        ("alias-as-value", "Yield m", "G001"),
        ("qualified-intrinsic", "Yield m::length(1)", "G001"),
        ("no-arguments", "Yield m::inc()", "G005"),
        ("extra-argument", "Yield m::inc(1,2)", "G005"),
        ("wrong-bool", "Yield m::inc(true)", "G005"),
        ("wrong-array", "a=[1] Yield m::inc(a)", "G005"),
        ("wrong-text", "a=\"x\" Yield m::inc(a)", "G005"),
        (
            "skipped-invalid",
            "Yield if true then 1 else m::inc(false)",
            "G005",
        ),
        ("missing-member", "Yield m::(1)", "G006"),
        ("missing-call", "Yield m::inc", "G006"),
        ("split-colon", "Yield m: :inc(1)", "G006"),
        (
            "late-import",
            "x=0 Import \"other.syl\" as n Yield x",
            "G006",
        ),
        ("export-record", "Export Record P(x:Int) Yield 0", "G006"),
    ] {
        v.push(pair(id, INC, main, bad(code)).file("other.syl", ""));
    }
    for (id, lib, code) in [
        ("library-yield", "Yield 1", "G006"),
        ("library-display", "Display 1", "G006"),
        ("library-bind", "x=1", "G006"),
        ("library-read", "Read x", "G006"),
        (
            "broken-body",
            "Function f() returns Int Return End function",
            "G006",
        ),
        (
            "wrong-return",
            "Export Function f() returns Int Return true End function",
            "G005",
        ),
        (
            "private-checked",
            "Function f() returns Int Return missing() End function",
            "G001",
        ),
        (
            "export-input",
            "Record P(x:Int) Export Function f(p:P) returns Int Return 1 End function",
            "G005",
        ),
        (
            "export-result",
            "Record P(x:Int) Export Function f() returns P Return New record P(1) End function",
            "G005",
        ),
        (
            "borrow-escape",
            "Export Function f(x:borrow Text) returns Text Return x End function",
            "G017",
        ),
        (
            "array-escape",
            "Export Function f(x:borrow mutable Array<Int>) returns Array<Int> Return x End function",
            "G017",
        ),
        (
            "shared-write",
            "Export Function f(x:borrow Array<Int>) returns Int Set x[0] to 1 Return 0 End function",
            "G017",
        ),
    ] {
        v.push(pair(id, lib, "Yield 0", lib_bad(code)));
    }
    v.extend([
        Tree::new("invalid-utf8", format!("{IMPORT}Yield 0"), lib_bad("G007"))
            .file("lib.syl", [0xff]),
        pair(
            "private",
            "Function inc(x:Int) returns Int Return x End function",
            "Yield m::inc(1)",
            bad("G001"),
        ),
        pair(
            "hidden-record",
            "Record P(x:Int)",
            "p=New record P(1) Yield 0",
            bad("G001"),
        ),
        pair(
            "no-reexport",
            "Import \"leaf.syl\" as inner",
            "Yield m::inc(1)",
            bad("G001"),
        )
        .file("leaf.syl", INC),
        pair(
            "hidden-alias",
            "Import \"leaf.syl\" as inner",
            "Yield inner::inc(1)",
            bad("G001"),
        )
        .file("leaf.syl", INC),
        pair("empty-library", "", "Yield 0", ok("0\n")),
        pair(
            "contextual",
            INC,
            "Import=1 Export=2 as=3 Yield m::inc(Import+Export+as)",
            ok("7\n"),
        ),
        pair("nested-call", INC, "Yield m::inc(m::inc(2))", ok("4\n")),
        pair(
            "local-name",
            INC,
            "Function inc(x:Int) returns Int Return x*2 End function Yield inc(m::inc(4))",
            ok("10\n"),
        ),
        Tree::new(
            "period",
            "Import \"sub_dir/a-1.syl\" as x.\r\nYield x::inc(5).",
            ok("6\n"),
        )
        .file("sub_dir/a-1.syl", INC),
    ]);
}

fn values(v: &mut Vec<Tree>) {
    let update = "Export Function f(x:borrow mutable Array<Int>, y:borrow Array<Int>) returns Int Set x[0] to y[0] Return x[0] End function";
    let transfer = "Export Function f(x:Array<Int>) returns Array<Int> Return x End function";
    let borrow = "Export Function f(x:borrow Text) returns Int Return byteLength(x) End function";
    v.extend([
        pair("loan-conflict",update,"a=[2] Yield m::f(a,a)",bad("G017")),
        pair("loan-distinct",update,"a=[2] b=[4] Display m::f(a,b) Yield a[0]",ok("4\n4\n")).drops(&[2,1]),
        pair("borrow-temporary",borrow,"Yield m::f(\"x\")",bad("G017")),
        pair("borrow-utf8",borrow,"a=\"雪\" Display a Yield m::f(a)",ok("雪\n3\n")).drops(&[1]),
        pair("move-return",transfer,"a=[8] b=m::f(a) Yield b[0]",ok("8\n")).drops(&[1]),
        pair("after-move",transfer,"a=[8] b=m::f(a) Yield a[0]",bad("G017")),
        pair("library-after-move","Function take(a:Array<Int>) returns Int Return a[0] End function Export Function f(a:Array<Int>) returns Int n=take(a) Return a[0] End function","Yield 0",lib_bad("G017")),
        pair("bool-array","Export Function f(x:borrow mutable Array<Bool>) returns Bool Set x[0] to not x[0] Return x[0] End function","a=[true] Display m::f(a) Display a[0] Yield 0",ok("false\nfalse\n0\n")).drops(&[1]),
        pair("bool-transfer","Export Function f(x:Array<Bool>) returns Array<Bool> Return x End function","a=[false] b=m::f(a) Display b[0] Yield length(b)",ok("false\n1\n")).drops(&[1]),
        pair("scalar-copy","Export Function f(x:Bool) returns Bool Set x to not x Return x End function","x=true Display m::f(x) Display x Yield 0",ok("false\ntrue\n0\n")),
        pair("argument-order","Export Function mark(x:Int) returns Int Display x Return x End function Export Function sub(x:Int,y:Int) returns Int Return x-y End function","Yield m::sub(m::mark(4),m::mark(3))",ok("4\n3\n1\n")),
        pair("pending-move","Export Function f(x:Text,n:Int) returns Int Return n End function","x=\"a\" Yield m::f(x,1/0)",fault("R002","")).drops(&[1]),
        pair("lazy",INC,"Yield if true then 5 else m::inc(1/0)",ok("5\n")),
        pair("overflow",INC,"Yield m::inc(2147483647)",ok("2147483648\n")).narrow(fault("R001","")),
        pair("local-record","Record Point(x:Int) Export Function f() returns Int p=make() Return Field named x of p End function Function make() returns Point Return New record Point(6) End function","Record Point(y:Bool) p=New record Point(true) Display Field named y of p Yield m::f()",ok("true\n6\n")),
        pair("mutual","Export Function even(n:Int) returns Int Return if n==0 then 1 else odd(n-1) End function Function odd(n:Int) returns Int Return if n==0 then 0 else even(n-1) End function","Yield m::even(12)",ok("1\n")),
        pair("intrinsic-shadow","Export Function length(x:Int) returns Int Return x+1 End function","a=[1] Yield length(a)+m::length(3)",ok("5\n")).drops(&[1]),
    ]);
    let recurse = "Export Function f(a:borrow Array<Int>,n:Int) returns Int Return if n==0 then a[0] else f(a,n-1) End function";
    for (n, want) in [(127, ok("3\n")), (128, fault("R005", ""))] {
        v.push(
            pair(
                &format!("depth-{}", n + 1),
                recurse,
                &format!("a=[3] Yield m::f(a,{n})"),
                want,
            )
            .drops(&[1]),
        );
    }
    for n in [64, 65] {
        let params = (0..n)
            .map(|i| format!("p{i}:Int"))
            .collect::<Vec<_>>()
            .join(",");
        let args = (0..n).map(|i| i.to_string()).collect::<Vec<_>>().join(",");
        v.push(pair(
            &format!("params-{n}"),
            &format!("Export Function f({params}) returns Int Return p63 End function"),
            &format!("Yield m::f({args})"),
            if n == 64 { ok("63\n") } else { lib_bad("C001") },
        ));
    }
    let mut injected = pair(
        "allocation-failure",
        "Export Function f(x:borrow Text) returns Text Return clone(x) End function",
        "x=\"a\" Display x Display m::f(x) Yield 0",
        fault("R006", "a\n"),
    )
    .drops(&[1]);
    injected.fail = 2;
    v.push(injected);
}
fn graphs(v: &mut Vec<Tree>) {
    v.extend([
        Tree::new("missing", format!("{IMPORT}Yield 0"), bad("M002")),
        pair(
            "missing-child",
            "Import \"lost.syl\" as lost",
            "Yield 0",
            lib_bad("M002"),
        ),
        Tree::new("self", "Import \"main.syl\" as me Yield 0", bad("M003")),
        pair(
            "cycle",
            "Import \"main.syl\" as root",
            "Yield 0",
            lib_bad("M003"),
        ),
        pair(
            "indirect-cycle",
            "Import \"b.syl\" as b",
            "Yield 0",
            Reject("b.syl", "M003"),
        )
        .file("b.syl", "Import \"lib.syl\" as a"),
        Tree::new(
            "relative",
            "Import \"d/a.syl\" as a Yield a::f()",
            ok("9\n"),
        )
        .file(
            "d/a.syl",
            "Import \"b.syl\" as b Export Function f() returns Int Return b::inc(8) End function",
        )
        .file("d/b.syl", INC)
        .file("b.syl", "unrelated invalid source"),
    ]);
    for n in [32, 33] {
        let imports = (0..n)
            .map(|i| format!("Import \"u{i}.syl\" as u{i}\n"))
            .collect::<String>();
        let mut tree = Tree::new(
            &format!("count-{n}"),
            format!("{imports}Yield 0"),
            if n == 32 { ok("0\n") } else { bad("C001") },
        );
        for i in 0..n {
            tree = tree.file(&format!("u{i}.syl"), "");
        }
        v.push(tree);
    }
    // Visit the suffix first, then reach it one edge too deep via a second arm.
    for (n, reuse) in [(16, false), (17, false), (17, true)] {
        let first = if reuse {
            "Import \"u16.syl\" as short\n"
        } else {
            ""
        };
        let want = if n == 16 {
            ok("0\n")
        } else if reuse {
            Reject("u15.syl", "C001")
        } else {
            Reject("u16.syl", "C001")
        };
        let mut tree = Tree::new(
            &format!("chain-{n}-{reuse}"),
            format!("{first}Import \"u1.syl\" as start Yield 0"),
            want,
        );
        for i in 1..=n {
            let next = if i == n {
                String::new()
            } else {
                format!("Import \"u{}.syl\" as next", i + 1)
            };
            tree = tree.file(&format!("u{i}.syl"), next);
        }
        v.push(tree);
    }
    const LIMIT: usize = 2 * 1024 * 1024;
    v.push(
        Tree::new(
            "per-file-limit",
            format!("{IMPORT}Yield 0"),
            lib_bad("C001"),
        )
        .file("lib.syl", vec![b' '; LIMIT + 1]),
    );
    for extra in [0, 1] {
        let main = "Import \"a.syl\" as a Import \"b.syl\" as b Import \"c.syl\" as c Import \"d.syl\" as d Yield 0";
        let mut t = Tree::new(
            &format!("aggregate-plus-{extra}"),
            main,
            if extra == 0 { ok("0\n") } else { bad("C001") },
        );
        for name in ["a.syl", "b.syl", "c.syl"] {
            t = t.file(name, vec![b' '; LIMIT]);
        }
        v.push(t.file("d.syl", vec![b' '; LIMIT - main.len() + extra]));
    }
}
// Seed 19019, wrapping LCG. Calculate answers directly from the generated
// operands, independently of the parser, resolved function IDs and IR observer.
fn seeded(v: &mut Vec<Tree>) {
    let mut state = 19019u32;
    let mut next = || {
        state = state.wrapping_mul(1664525).wrapping_add(1013904223);
        (state >> 16) as i64
    };
    for i in 0..64 {
        let n = 2 + next() % 6;
        let a = (0..n).map(|_| next() % 97 + 1).collect::<Vec<_>>();
        let k = next() % 19 + 1;
        let total: i64 = a.iter().sum();
        let weighted: i64 = a.iter().enumerate().map(|(j, x)| j as i64 * x).sum();
        let (body, answer) = match i % 8 {
            0 => ("Return Sum of x*j for x at j in a End sum".into(), weighted),
            1 => (
                format!("Return Sum of x for x in a where x>{k} End sum"),
                a.iter().filter(|&&x| x > k).sum(),
            ),
            2 => (format!("Set a[0] to a[0]+{k} Return a[0]"), a[0] + k),
            3 => (
                format!("Return if a[0]>{k} then a[1] else length(a)"),
                if a[0] > k { a[1] } else { n },
            ),
            4 => ("Return Sum of x for x in a End sum".into(), total),
            5 => (format!("Display a[0] Return {k}/(a[1]-a[1])"), 0),
            6 => ("Return 2147483647+a[0]".into(), 2147483647 + a[0]),
            _ => (format!("Return a[0]*{k}-a[1]"), a[0] * k - a[1]),
        };
        let lib = format!(
            "Export Function eval(a:borrow mutable Array<Int>) returns Int {body} End function"
        );
        let bridge = "Import \"leaf.syl\" as leaf Export Function eval(a:borrow mutable Array<Int>) returns Int Return leaf::eval(a) End function";
        let main = format!("a={a:?} Display m::eval(a) Yield a[0]");
        let first = if i % 8 == 2 { answer } else { a[0] };
        let want = if i % 8 == 5 {
            fault("R002", &format!("{}\n", a[0]))
        } else {
            ok(format!("{answer}\n{first}\n"))
        };
        let mut t = pair(&format!("seed-{i:02}"), bridge, &main, want)
            .file("leaf.syl", lib)
            .drops(&[1]);
        if i % 8 == 6 {
            t = t.narrow(fault("R001", ""));
        }
        v.push(t);
    }
}
