//! SYL-LANG-003 and SYL-GRAM-003. Fixed source and independent expected results.
use super::project_cases::{Expected, Tree};
use std::collections::BTreeMap;

type Case = (Tree, Vec<u8>);

const ID: &str = "Function id<T>(value:T) returns T Return value End function";
const SELECT: &str = "Function pick<T>(flag:Bool,left:T,right:T) returns T \
                      Return if flag then left else right End function";

fn ok(stdout: impl Into<String>) -> Expected {
    Expected::Run("ok", stdout.into())
}

fn reject(code: &'static str) -> Expected {
    Expected::Reject("main.syl", code)
}

fn case(id: &str, source: impl AsRef<str>, want: Expected) -> Case {
    (
        Tree {
            id: format!("generic-{id}"),
            files: BTreeMap::from([("main.syl".into(), source.as_ref().as_bytes().to_vec())]),
            want: [want.clone(), want],
            drops: vec![],
            fail: 0,
        },
        vec![],
    )
}

fn module(id: &str, library: &str, main: &str, want: Expected) -> Case {
    let mut fixture = case(id, format!("Import \"lib.syl\" as lib\n{main}"), want);
    fixture
        .0
        .files
        .insert("lib.syl".into(), library.as_bytes().to_vec());
    fixture
}

pub fn cases() -> Vec<Case> {
    let mut fixtures = Vec::new();
    positives(&mut fixtures);
    rejections(&mut fixtures);
    modules(&mut fixtures);
    boundaries(&mut fixtures);
    assert!(fixtures.len() >= 35);
    seeded(&mut fixtures);
    fixtures
}

fn positives(fixtures: &mut Vec<Case>) {
    for (id, declarations, body, stdout) in [
        ("identity-int", ID, "Yield id(-140)", "-140\n"),
        (
            "identity-bool",
            ID,
            "Display id(false) Yield 0",
            "false\n0\n",
        ),
        (
            "both-substitutions",
            ID,
            "Display id(100) Display id(true) Yield id(0)",
            "100\ntrue\n0\n",
        ),
        (
            "repeated-substitutions",
            ID,
            "Display id(false) Display id(-7) Display id(true) Yield id(8)",
            "false\n-7\ntrue\n8\n",
        ),
        (
            "nested-same-specialization",
            ID,
            "Yield id(id(id(-4)))",
            "-4\n",
        ),
        (
            "select-int",
            SELECT,
            "Display pick(true,10,20) Yield pick(false,10,20)",
            "10\n20\n",
        ),
        (
            "select-bool",
            SELECT,
            "Display pick(false,true,false) Display pick(true,true,false) Yield 0",
            "false\ntrue\n0\n",
        ),
        (
            "select-in-guard",
            SELECT,
            "Yield if pick(true,false,true) then 2 else 5",
            "5\n",
        ),
        (
            "copy-local",
            "Function cloneValue<Value>(v:Value) returns Value saved=v other=saved Return other End function",
            "Display cloneValue(true) Yield cloneValue(-6)",
            "true\n-6\n",
        ),
        (
            "set-local",
            "Function replace<T>(v:T,w:T) returns T saved=v Set saved to w Return saved End function",
            "Display replace(false,true) Yield replace(5,8)",
            "true\n8\n",
        ),
        (
            "concrete-bool-result",
            "Function same<T>(left:T,right:T) returns Bool Return left==right End function",
            "Display same(9,3) Display same(false,false) Yield 0",
            "false\ntrue\n0\n",
        ),
        (
            "concrete-int-result",
            "Function constant<T>(v:T,n:Int) returns Int Return n+1 End function",
            "Display constant(true,7) Yield constant(19,2)",
            "8\n3\n",
        ),
        (
            "concrete-text-result",
            "Function keep<T>(v:T,message:Text) returns Text Return message End function",
            "Display keep(false,\"hello\") Yield 0",
            "hello\n0\n",
        ),
        (
            "concrete-tagged-argument",
            "Function keep<T>(tag:Option<Int>,fallback:T) returns T Return fallback End function",
            "Display keep(None of Int,true) Yield keep(Some of (11),4)",
            "true\n4\n",
        ),
        (
            "concrete-record-argument",
            "Record Point(x:Int) Function keep<T>(point:Point,value:T) returns T Display Field named x of point Return value End function",
            "p=New record Point(6) Yield keep(p,4)",
            "6\n4\n",
        ),
        (
            "forward-reference",
            "Function first<T>(v:T) returns T Return second(v) End function Function second<U>(v:U) returns U Return v End function",
            "Display first(false) Yield first(12)",
            "false\n12\n",
        ),
        (
            "call-both-from-generic-body",
            "Function twice<T>(v:T) returns T Display id(10) Display id(true) Return id(v) End function Function id<U>(x:U) returns U Return x End function",
            "Yield twice(21)",
            "10\ntrue\n21\n",
        ),
        (
            "call-from-concrete-body",
            "Function number() returns Int Return id(11) End function Function flag() returns Bool Return id(false) End function Function id<T>(x:T) returns T Return x End function",
            "Display flag() Yield number()",
            "false\n11\n",
        ),
        ("unused-valid-body", ID, "Yield 10", "10\n"),
        (
            "contextual-binder",
            "Function Match<None>(Some:None) returns None Return Some End function",
            "Match=Match(false) Display Match Yield 0",
            "false\n0\n",
        ),
        (
            "binder-value-namespace",
            "Function get<T>(T:T) returns T Return T End function",
            "Display get(true) Yield get(1)",
            "true\n1\n",
        ),
        (
            "comparison-around-call",
            ID,
            "Display id(4)<9 Display id(7)>11 Yield 0",
            "true\nfalse\n0\n",
        ),
        (
            "concrete-neighbor",
            "Function addOne(v:Int) returns Int Return v+1 End function Function id<T>(v:T) returns T Return v End function Function flip(v:Bool) returns Bool Return not v End function",
            "Display flip(id(true)) Yield addOne(id(8))",
            "false\n9\n",
        ),
        (
            "left-to-right-effects",
            "Function say(x:Int) returns Int Display x Return x End function Function pick<T>(a:T,b:T) returns T Return a End function",
            "Yield pick(say(4),say(8))",
            "4\n8\n4\n",
        ),
        (
            "skips-branch-effects",
            "Function say(x:Int) returns Int Display x Return x End function Function pick<T>(flag:Bool,a:T,b:T) returns T Return if flag then a else b End function",
            "Yield if pick(false,true,false) then say(9) else say(7)",
            "7\n7\n",
        ),
    ] {
        let mut fixture = case(id, format!("{declarations}\n{body}"), ok(stdout));
        if id == "concrete-text-result" {
            fixture.0.drops = vec![1];
        }
        fixtures.push(fixture);
    }
}

fn rejections(fixtures: &mut Vec<Case>) {
    for (id, declarations, body, code) in [
        (
            "inconsistent-left-int",
            SELECT,
            "Yield pick(true,1,false)",
            "G005",
        ),
        (
            "inconsistent-left-bool",
            SELECT,
            "Display pick(true,false,1) Yield 0",
            "G005",
        ),
        (
            "wrong-concrete-argument",
            SELECT,
            "Yield pick(1,4,7)",
            "G005",
        ),
        ("text-actual", ID, "x=id(\"text\") Yield 0", "G005"),
        (
            "array-actual",
            ID,
            "values=[1] x=id(values) Yield 0",
            "G005",
        ),
        ("option-actual", ID, "x=id(None of Int) Yield 0", "G005"),
        (
            "result-actual",
            ID,
            "x=id(Success of (true)) Yield 0",
            "G005",
        ),
        (
            "record-actual",
            "Record Item(n:Int) Function id<T>(x:T) returns T Return x End function",
            "item=New record Item(1) x=id(item) Yield 0",
            "G005",
        ),
        ("no-actual", ID, "Yield id()", "G005"),
        ("extra-actual", ID, "Yield id(1,2)", "G005"),
        (
            "no-implicit-result-conversion",
            ID,
            "Yield id(false)",
            "G005",
        ),
        (
            "unused-invalid-arithmetic",
            "Function wrong<T>(x:T) returns T Return x+1 End function",
            "Yield 0",
            "G005",
        ),
        (
            "called-invalid-arithmetic",
            "Function wrong<T>(x:T) returns T Return x+x End function",
            "Yield wrong(5)",
            "G005",
        ),
        (
            "unused-invalid-logic",
            "Function wrong<T>(x:T) returns T Return not x End function",
            "Yield 0",
            "G005",
        ),
        (
            "called-invalid-guard",
            "Function wrong<T>(x:T) returns Int Return if x then 1 else 0 End function",
            "Yield wrong(true)",
            "G005",
        ),
        (
            "unused-invalid-return",
            "Function wrong<T>(x:T) returns T Return true End function",
            "Yield 0",
            "G005",
        ),
        (
            "unused-invalid-concrete-call",
            "Function take(n:Int) returns Int Return n End function Function wrong<T>(x:T) returns Int Return take(x) End function",
            "Yield 0",
            "G005",
        ),
        (
            "unused-invalid-inactive-arm",
            "Function wrong<T>(x:T) returns T Return if true then x else x+1 End function",
            "Yield 0",
            "G005",
        ),
        (
            "unused-missing-name",
            "Function wrong<T>(x:T) returns T Return missing End function",
            "Yield 0",
            "G001",
        ),
        (
            "unbound-outside-type-position",
            "Function wrong<T>(x:T) returns T Return T End function",
            "Yield 0",
            "G001",
        ),
        (
            "undeclared-annotation",
            "Function wrong<T>(x:T) returns U Return x End function",
            "Yield 0",
            "G006",
        ),
        (
            "duplicate-function",
            "Function id<T>(x:T) returns T Return x End function Function id(x:Int) returns Int Return x End function",
            "Yield 0",
            "G009",
        ),
        (
            "duplicate-generic-function",
            "Function id<T>(x:T) returns T Return x End function Function id<U>(x:U) returns U Return x End function",
            "Yield 0",
            "G009",
        ),
        (
            "two-type-parameters",
            "Function wrong<T,U>(x:T) returns T Return x End function",
            "Yield 0",
            "G006",
        ),
        (
            "no-type-parameter",
            "Function wrong<>(x:Int) returns Int Return x End function",
            "Yield 0",
            "G006",
        ),
        (
            "borrow-type-parameter",
            "Function wrong<T>(x:borrow T) returns T Return x End function",
            "Yield 0",
            "G006",
        ),
        (
            "nested-array-parameter",
            "Function wrong<T>(x:T,ys:Array<T>) returns T Return x End function",
            "Yield 0",
            "G006",
        ),
        (
            "nested-option-result",
            "Function wrong<T>(x:T) returns Option<T> Return Some of (x) End function",
            "Yield 0",
            "G006",
        ),
        (
            "unused-uninferable-result",
            "Function wrong<T>(x:Int) returns T Return x End function",
            "Yield 0",
            "G005",
        ),
        (
            "unused-uninferable-declaration",
            "Function wrong<T>(x:Int) returns Int Return x End function",
            "Yield 0",
            "G005",
        ),
        (
            "duplicate-built-in-type-binder",
            "Function wrong<Bool>(x:Bool) returns Bool Return x End function",
            "Yield 0",
            "G005",
        ),
        (
            "duplicate-record-type-binder",
            "Record Point(x:Int) Function wrong<Point>(x:Point) returns Point Return x End function",
            "Yield 0",
            "G005",
        ),
        ("explicit-type-argument", ID, "Yield id<Int>(1)", "G006"),
    ] {
        fixtures.push(case(id, format!("{declarations}\n{body}"), reject(code)));
    }
}

fn modules(fixtures: &mut Vec<Case>) {
    fixtures.push(module(
        "module-both-types",
        &format!("Export {ID}"),
        "Display lib::id(true) Yield lib::id(41)",
        ok("true\n41\n"),
    ));
    fixtures.push(module(
        "module-local-same-name",
        &format!("Export {ID}"),
        "Function id<S>(x:S) returns S Display 8 Return x End function Display id(true) Yield lib::id(45)",
        ok("8\ntrue\n45\n"),
    ));
    fixtures.push(module(
        "module-private-helper",
        &format!("{ID} Export Function relay<T>(x:T) returns T Return id(x) End function"),
        "Display lib::relay(false) Yield lib::relay(3)",
        ok("false\n3\n"),
    ));
    fixtures.push(module(
        "module-private-rejection",
        ID,
        "Yield lib::id(1)",
        reject("G001"),
    ));
    fixtures.push(module(
        "module-uncalled-export-checked",
        "Export Function invalid<T>(x:T) returns T Return x+1 End function",
        "Yield 0",
        Expected::Reject("lib.syl", "G005"),
    ));
    fixtures.push(module(
        "module-cross-file-inference",
        &format!("Export {SELECT}"),
        "Function choose<U>(left:U,right:U) returns U Return lib::pick(false,left,right) End function Display choose(false,true) Yield choose(9,8)",
        ok("true\n8\n"),
    ));
    fixtures.push(module(
        "module-cross-file-conflict",
        &format!("Export {SELECT}"),
        "Yield lib::pick(false,1,true)",
        reject("G005"),
    ));
}

fn boundaries(fixtures: &mut Vec<Case>) {
    let mut fixture = case(
        "target-input",
        format!("{ID} input=0 Read input Display id(input<0) Yield id(input)"),
        ok("true\n-27\n"),
    );
    fixture.1 = b" -27\r\n".to_vec();
    fixtures.push(fixture);

    let mut fixture = case(
        "target-profile-overflow",
        format!("{ID} Display \"before\" Yield id(2147483647+1)"),
        ok("before\n2147483648\n"),
    );
    fixture.0.want[0] = Expected::Run("R001", "before\n".into());
    fixtures.push(fixture);

    let mut fixture = case(
        "target-profile-width",
        format!("{ID} Yield id(-9223372036854775808)"),
        ok("-9223372036854775808\n"),
    );
    fixture.0.want[0] = reject("G008");
    fixtures.push(fixture);

    let recurse = "Function recurse<T>(n:Int,v:T) returns T \
                   Return if n==1 then v else recurse(n-1,v) End function";
    fixtures.push(case(
        "target-depth-128",
        format!("{recurse} Display recurse(128,false) Yield recurse(128,-16)"),
        ok("false\n-16\n"),
    ));
    fixtures.push(case(
        "target-depth-129",
        format!("{recurse} Display \"before\" Display recurse(129,true) Yield 0"),
        Expected::Run("R005", "before\n".into()),
    ));
    fixtures.push(case(
        "target-mutual-recursion",
        "Function even<T>(n:Int,v:T,w:T) returns T Return if n==0 then v else odd(n-1,v,w) End function Function odd<U>(n:Int,v:U,w:U) returns U Return if n==0 then w else even(n-1,v,w) End function Display even(7,false,true) Yield even(6,3,4)",
        ok("true\n3\n"),
    ));

    let parameters = (0..64)
        .map(|index| format!("p{index}:{}", if index == 63 { "T" } else { "Int" }))
        .collect::<Vec<_>>()
        .join(",");
    let arguments = (0..63)
        .map(|index| index.to_string())
        .collect::<Vec<_>>()
        .join(",");
    fixtures.push(case(
        "target-parameter-64",
        format!("Function tail<T>({parameters}) returns T Return p63 End function Display tail({arguments},true) Yield tail({arguments},-64)"),
        ok("true\n-64\n"),
    ));
    fixtures.push(case(
        "target-parameter-65",
        format!("Function tail<T>({parameters},p64:T) returns T Return p64 End function Yield 0"),
        reject("C001"),
    ));
}

fn seeded(fixtures: &mut Vec<Case>) {
    // Fixed, bounded scalar inputs and Rust formulas with independent semantics.
    let mut state = 0x32d6_b4bf_2c71_6ef3_u64;
    let mut next = || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };
    for index in 0..32 {
        let left = (next() % 401) as i64 - 200;
        let right = (next() % 401) as i64 - 200;
        let select = next() & 1 != 0;
        let value = if select { left } else { right };
        let (body, stdout) = match index % 4 {
            0 => (
                format!("Display id({select}) Yield id({left})+id({right})"),
                format!("{select}\n{}\n", left + right),
            ),
            1 => (
                format!("selected=pick(id({select}),id({left}),id({right})) Yield selected*2+1"),
                format!("{}\n", value * 2 + 1),
            ),
            2 => (
                format!(
                    "Display pick({select},{left}<0,{right}<0) Yield pick({select},{left},{right})"
                ),
                format!("{}\n{value}\n", value < 0),
            ),
            _ => (
                format!(
                    "flag=id({left}<{right}) Display pick(flag,false,true) Yield pick(flag,{left},{right})"
                ),
                format!("{}\n{}\n", left >= right, left.min(right)),
            ),
        };
        fixtures.push(case(
            &format!("seed-{index:02}"),
            format!("{ID} {SELECT}\n{body}"),
            ok(stdout),
        ));
    }
}
