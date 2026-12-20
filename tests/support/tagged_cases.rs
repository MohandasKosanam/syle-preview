//! SYL-MEM-001, SYL-MEM-002, SYL-GRAM-003 and SYL-EXEC-001.
//! Expected stdout, status, diagnostics and cleanup order come from the
//! development rules and independent scalar models.
use super::project_cases::{Expected, Tree};
use std::collections::BTreeMap;

type Case = (Tree, Vec<u8>);

fn ok(out: impl Into<String>) -> Expected {
    Expected::Run("ok", out.into())
}

fn reject(code: &'static str) -> Expected {
    Expected::Reject("main.syl", code)
}

fn fault(code: &'static str, out: &str) -> Expected {
    Expected::Run(code, out.into())
}

fn case(id: impl Into<String>, src: impl AsRef<str>, expected: Expected) -> Case {
    (
        Tree {
            id: id.into(),
            files: BTreeMap::from([("main.syl".into(), src.as_ref().as_bytes().into())]),
            want: [expected.clone(), expected],
            drops: vec![],
            fail: 0,
        },
        vec![],
    )
}

fn module(id: &str, lib: &str, main: &str, expected: Expected, drops: &[i128]) -> Case {
    let mut fixture = case(id, format!("Import \"lib.syl\" as lib\n{main}"), expected);
    fixture
        .0
        .files
        .insert("lib.syl".into(), lib.as_bytes().into());
    fixture.0.drops = drops.into();
    fixture
}

// Each Cargo crate includes this shared fixture module separately. The
// accounting crate omits the purely scalar focused cases from its run.
#[allow(dead_code)]
pub fn cases() -> Vec<Case> {
    let mut cases = Vec::new();
    options(&mut cases);
    results(&mut cases);
    seeds(&mut cases);
    boundaries(&mut cases);
    cases.extend(accounted());
    cases
}

const OPTION_INT: &str = "Match option item with Some value then value None then -1 End match";

fn options(cases: &mut Vec<Case>) {
    // SYL-022 admits these exact sources. The SYL-021 ledger retains their
    // original rejections, and the live fixtures now check the new behavior.
    cases.push(case(
        "tag-opt-none-text",
        "item=None of Text Yield 0",
        ok("0\n"),
    ));
    let mut owned = case(
        "tag-opt-some-text",
        "item=Some of (\"owned\") Yield 0",
        ok("0\n"),
    );
    owned.0.drops = vec![1];
    cases.push(owned);
    cases.push(case(
        "tag-opt-type-text",
        "Function f(x:Option<Text>) returns Int Return 0 End function Yield 0",
        ok("0\n"),
    ));
    for (suffix, src, out) in [
        (
            "some-int",
            "item=Some of (25) Yield Match option item with Some value then value None then 0 End match",
            "25\n",
        ),
        (
            "none-int",
            "item=None of Int Yield Match option item with Some value then value None then 0 End match",
            "0\n",
        ),
        (
            "some-false",
            "item=Some of (false) Display Match option item with Some value then value None then true End match Yield 3",
            "false\n3\n",
        ),
        (
            "some-true",
            "item=Some of (true) Display Match option item with Some value then value None then false End match Yield 4",
            "true\n4\n",
        ),
        (
            "none-bool",
            "item=None of Bool Display Match option item with Some value then value None then true End match Yield 5",
            "true\n5\n",
        ),
        (
            "int-to-bool-match",
            "item=Some of (8) Display Match option item with Some value then value>5 None then false End match Yield 0",
            "true\n0\n",
        ),
        (
            "bool-to-int-match",
            "item=Some of (false) Yield Match option item with Some value then if value then 11 else 12 None then 0 End match",
            "12\n",
        ),
        (
            "present-zero",
            "item=Some of (0) Yield Match option item with Some value then value None then 7 End match",
            "0\n",
        ),
        (
            "negative",
            "item=Some of (-5) Yield Match option item with Some value then value None then 5 End match",
            "-5\n",
        ),
        (
            "arithmetic",
            "Yield 2*(Match option Some of (3+4) with Some value then value None then 1 End match)+1",
            "15\n",
        ),
        (
            "bool-guard",
            "item=Some of (false) Yield if Match option item with Some value then not value None then false End match then 1 else 0",
            "1\n",
        ),
        (
            "unsigned-looking-bit",
            "item=Some of (-2147483648) Yield Match option item with Some value then value None then 0 End match",
            "-2147483648\n",
        ),
        (
            "conditional-int",
            "item=if 4>3 then Some of (16) else None of Int Yield Match option item with Some value then value None then 0 End match",
            "16\n",
        ),
        (
            "conditional-bool",
            "item=if false then Some of (true) else None of Bool Yield Match option item with Some value then 1 None then 2 End match",
            "2\n",
        ),
        (
            "copy-then-none",
            "item=Some of (6) copy=item Set item to None of Int Display Match option item with Some value then value None then 0 End match Yield Match option copy with Some value then value None then 0 End match",
            "0\n6\n",
        ),
        (
            "copy-then-present",
            "item=None of Bool copy=item Set item to Some of (false) Display Match option item with Some value then value None then true End match Yield Match option copy with Some value then 1 None then 2 End match",
            "false\n2\n",
        ),
        (
            "copy-update-copy",
            "item=Some of (11) copy=item Set copy to Some of (4) Display Match option copy with Some value then value None then 0 End match Yield Match option item with Some value then value None then 0 End match",
            "4\n11\n",
        ),
        (
            "reassignment-conditional",
            "item=None of Int If true then Set item to Some of (44) End if Yield Match option item with Some value then value None then 0 End match",
            "44\n",
        ),
        (
            "loop-reuse-binder",
            "n=0 sum=0 While n<3 do item=Some of (n) Set sum to sum+(Match option item with Some value then value None then 8 End match) Set n to n+1 End while Yield sum",
            "3\n",
        ),
        (
            "nested-positive",
            "Yield Match option Some of (5) with Some outer then Match option Some of (3) with Some inner then inner+outer None then 0 End match None then 7 End match",
            "8\n",
        ),
        (
            "nested-negative",
            "Yield Match option None of Int with Some outer then outer None then Match option Some of (3) with Some inner then inner None then 0 End match End match",
            "3\n",
        ),
        (
            "reused-binder",
            "x=Match option Some of (8) with Some value then value None then 0 End match Yield Match option Some of (3) with Some value then x+value None then 0 End match",
            "11\n",
        ),
        (
            "function-pass-int",
            "Function identity(v:Option<Int>) returns Option<Int> Return v End function item=identity(Some of (10)) Yield Match option item with Some value then value None then 0 End match",
            "10\n",
        ),
        (
            "function-pass-bool",
            "Function identity(v:Option<Bool>) returns Option<Bool> Return v End function item=identity(None of Bool) Yield Match option item with Some value then 0 None then 9 End match",
            "9\n",
        ),
        (
            "private-parameter-copy",
            "Function adjust(v:Option<Int>) returns Option<Int> Set v to None of Int Return v End function item=Some of (51) copy=adjust(item) Display Match option copy with Some value then value None then 2 End match Yield Match option item with Some value then value None then 0 End match",
            "2\n51\n",
        ),
        (
            "constructor-context",
            "Some=5 None=3 Success=12 Failure=8 Match=1 option=6 result=2 Ok=4 Error=7 match=9 Yield Some+None+Success+Failure+Match+option+result+Ok+Error+match",
            "57\n",
        ),
        (
            "variant-binder-name",
            "Yield Match option Some of (13) with Some None then None None then 0 End match",
            "13\n",
        ),
        (
            "option-record",
            "Record Option(value:Int) Function use(v:Option) returns Int Return Field named value of v End function v=New record Option(17) Yield use(v)",
            "17\n",
        ),
        (
            "optional-selection-from-read",
            "value=0 Read value item=if value>0 then Some of (value) else None of Int Yield Match option item with Some inner then inner None then 0 End match",
            "13\n",
        ),
        (
            "lowercase-binder-phrase",
            "With=11 Yield Match option Some of (3) with Some Some then Some+With None then 0 End match",
            "14\n",
        ),
    ] {
        let mut fixture = case(format!("tag-opt-{suffix}"), src, ok(out));
        if suffix == "optional-selection-from-read" {
            fixture.1 = b"13\r\n".to_vec();
        }
        cases.push(fixture);
    }

    for (suffix, src, code) in [
        (
            "constructor-no-parenthesis",
            "item=Some of 7 Yield 0",
            "G006",
        ),
        ("none-without-type", "item=None of Yield 0", "G006"),
        ("none-with-payload", "item=None of Int(1) Yield 0", "G006"),
        ("none-array", "item=None of Array<Int> Yield 0", "G006"),
        ("some-nested", "item=Some of (Some of (1)) Yield 0", "G005"),
        (
            "some-result",
            "item=Some of (Success of (1)) Yield 0",
            "G005",
        ),
        (
            "type-array",
            "Function f(x:Option<Array<Int>>) returns Int Return 0 End function Yield 0",
            "G006",
        ),
        (
            "type-nested",
            "Function f(x:Option<Option<Int>>) returns Int Return 0 End function Yield 0",
            "G006",
        ),
        (
            "array-elements",
            "Function f(x:Array<Option<Int>>) returns Int Return 0 End function Yield 0",
            "G006",
        ),
        ("record-field", "Record R(x:Option<Int>) Yield 0", "G006"),
        (
            "borrowed-tag",
            "Function f(x:borrow Option<Int>) returns Int Return 0 End function Yield 0",
            "G006",
        ),
        (
            "conversion-at-call",
            "Function f(x:Option<Int>) returns Int Return 0 End function Yield f(3)",
            "G005",
        ),
        (
            "conversion-at-return",
            "Function f() returns Option<Int> Return 3 End function Yield 0",
            "G005",
        ),
        (
            "option-to-int",
            "Function f() returns Int Return None of Int End function Yield 0",
            "G005",
        ),
        (
            "mismatched-payload-update",
            "item=Some of (1) Set item to None of Bool Yield 0",
            "G005",
        ),
        (
            "scalar-to-option-update",
            "item=Some of (1) Set item to 2 Yield 0",
            "G005",
        ),
        (
            "option-to-scalar-update",
            "item=2 Set item to Some of (1) Yield 0",
            "G005",
        ),
        ("indexed-payload", "item=Some of (1) Yield item[0]", "G005"),
        (
            "equality",
            "x=None of Int y=None of Int Yield if x==y then 1 else 0",
            "G005",
        ),
        ("direct-yield", "Yield Some of (1)", "G005"),
        ("direct-display", "Display Some of (1) Yield 0", "G005"),
        (
            "missing-none",
            "Yield Match option Some of (1) with Some value then value End match",
            "G006",
        ),
        (
            "duplicate-some",
            "Yield Match option Some of (1) with Some value then value Some other then 2 End match",
            "G006",
        ),
        (
            "reversed-arms",
            "Yield Match option Some of (1) with None then 0 Some value then value End match",
            "G006",
        ),
        (
            "absent-has-binder",
            "Yield Match option None of Int with Some value then value None other then 0 End match",
            "G006",
        ),
        (
            "unused-arm-checked",
            "Yield Match option Some of (1) with Some value then value None then missing End match",
            "G001",
        ),
        (
            "no-binder-in-absent",
            "Yield Match option None of Int with Some value then value None then value End match",
            "G001",
        ),
        (
            "inactive-type-checked",
            "Yield Match option Some of (1) with Some value then value None then false End match",
            "G005",
        ),
    ] {
        cases.push(case(format!("tag-opt-{suffix}"), src, reject(code)));
    }
}

fn results(cases: &mut Vec<Case>) {
    cases.push(case(
        "tag-res-type-text",
        "Function f(x:Result<Text>) returns Int Return 0 End function Yield 0",
        ok("0\n"),
    ));
    for (suffix, src, out) in [
        (
            "ok-int",
            "item=Success of (25) Yield Match result item with Ok value then value Error code then -code End match",
            "25\n",
        ),
        (
            "error-int",
            "item=Failure of Int(25) Yield Match result item with Ok value then value Error code then -code End match",
            "-25\n",
        ),
        (
            "ok-true",
            "item=Success of (true) Display Match result item with Ok value then value Error code then false End match Yield 1",
            "true\n1\n",
        ),
        (
            "ok-false",
            "item=Success of (false) Display Match result item with Ok value then value Error code then true End match Yield 2",
            "false\n2\n",
        ),
        (
            "error-bool",
            "item=Failure of Bool(5000) Yield Match result item with Ok value then 0 Error code then code End match",
            "5000\n",
        ),
        (
            "zero-code",
            "item=Failure of Int(0) Yield Match result item with Ok value then 1 Error code then code End match",
            "0\n",
        ),
        (
            "zero-success",
            "item=Success of (0) Yield Match result item with Ok value then 1 Error code then code End match",
            "1\n",
        ),
        (
            "negative-error",
            "item=Failure of Bool(-21) Yield Match result item with Ok value then 0 Error code then code End match",
            "-21\n",
        ),
        (
            "code-expression",
            "item=Failure of Int(17*2+1) Yield Match result item with Ok value then value Error code then code End match",
            "35\n",
        ),
        (
            "success-expression",
            "item=Success of (3<2) Yield Match result item with Ok value then if value then 5 else 9 Error code then code End match",
            "9\n",
        ),
        (
            "code-is-data",
            "item=Failure of Int(1) Display \"continued\" Display Match result item with Ok value then value Error code then code End match Yield 44",
            "continued\n1\n44\n",
        ),
        (
            "failure-without-match",
            "item=Failure of Int(404) Display \"still running\" Yield 9",
            "still running\n9\n",
        ),
        (
            "bool-match",
            "item=Failure of Int(-3) Display Match result item with Ok value then value>0 Error code then code<0 End match Yield 0",
            "true\n0\n",
        ),
        (
            "error-conditional",
            "item=if false then Success of (true) else Failure of Bool(8) Yield Match result item with Ok value then 0 Error code then code End match",
            "8\n",
        ),
        (
            "ok-conditional",
            "item=if true then Success of (7) else Failure of Int(8) Yield Match result item with Ok value then value Error code then code End match",
            "7\n",
        ),
        (
            "copy-ok-to-error",
            "item=Success of (98) copy=item Set item to Failure of Int(12) Display Match result item with Ok value then value Error code then code End match Yield Match result copy with Ok value then value Error code then code End match",
            "12\n98\n",
        ),
        (
            "copy-error-to-ok",
            "item=Failure of Bool(21) copy=item Set item to Success of (true) Display Match result item with Ok value then value Error code then code>0 End match Yield Match result copy with Ok value then 0 Error code then code End match",
            "true\n21\n",
        ),
        (
            "same-spelling-disjoint-arms",
            "item=Failure of Int(19) Yield Match result item with Ok value then value Error value then value End match",
            "19\n",
        ),
        (
            "nested-match",
            "item=Success of (0) Yield Match result item with Ok value then Match result Failure of Int(16) with Ok copy then copy Error code then code+value End match Error other then other End match",
            "16\n",
        ),
        (
            "mixed-nested-match",
            "item=Failure of Int(7) Yield Match result item with Ok value then value Error code then Match option Some of (code) with Some found then found+1 None then 0 End match End match",
            "8\n",
        ),
        (
            "function-result-int",
            "Function pass(value:Result<Int>) returns Result<Int> Return value End function item=pass(Failure of Int(-18)) Yield Match result item with Ok value then value Error code then code End match",
            "-18\n",
        ),
        (
            "function-result-bool",
            "Function pass(value:Result<Bool>) returns Result<Bool> Return value End function item=pass(Success of (false)) Yield Match result item with Ok value then if value then 1 else 2 Error code then code End match",
            "2\n",
        ),
        (
            "result-record",
            "Record Result(value:Int) Function take(v:Result) returns Int Return Field named value of v End function v=New record Result(19) Yield take(v)",
            "19\n",
        ),
        (
            "result-contextual-function",
            "Function Error(Ok:Int) returns Result<Int> Return Success of (Ok) End function Yield Match result Error(5) with Ok Success then Success Error Failure then Failure End match",
            "5\n",
        ),
        (
            "bind-match-scalar",
            "item=Failure of Int(-8) value=Match result item with Ok ok then ok Error code then code End match Set value to -value Yield value",
            "8\n",
        ),
        (
            "statement-guard",
            "item=Success of (false) answer=0 If Match result item with Ok value then not value Error code then false End match then Set answer to 19 End if Yield answer",
            "19\n",
        ),
        (
            "selector-is-conditional",
            "item=Success of (10) Yield Match result if 3<4 then item else Failure of Int(9) with Ok value then value Error code then code End match",
            "10\n",
        ),
        (
            "application-code-ordinary-division",
            "item=Failure of Int(24) Yield (Match result item with Ok value then value Error code then code End match)/3",
            "8\n",
        ),
        (
            "scopes-after-match",
            "item=Success of (3) v=Match result item with Ok n then n Error code then code End match n=6 code=8 Yield v+n+code",
            "17\n",
        ),
    ] {
        cases.push(case(format!("tag-res-{suffix}"), src, ok(out)));
    }

    for (suffix, src, code) in [
        (
            "missing-error",
            "Yield Match result Success of (1) with Ok value then value End match",
            "G006",
        ),
        (
            "missing-ok",
            "Yield Match result Failure of Int(2) with Error code then code End match",
            "G006",
        ),
        (
            "duplicate-ok",
            "Yield Match result Success of (1) with Ok value then value Ok other then 2 End match",
            "G006",
        ),
        (
            "duplicate-error",
            "Yield Match result Success of (1) with Ok value then value Error code then code Error extra then extra End match",
            "G006",
        ),
        (
            "missing-binder",
            "Yield Match result Success of (1) with Ok 1 then 1 Error code then code End match",
            "G006",
        ),
        (
            "error-missing-binder",
            "Yield Match result Success of (1) with Ok value then value Error 2 then 3 End match",
            "G006",
        ),
        (
            "wrong-match-kind",
            "Yield Match result Some of (1) with Ok value then value Error code then code End match",
            "G005",
        ),
        (
            "scalar-selector",
            "Yield Match result 7 with Ok value then value Error code then code End match",
            "G005",
        ),
        (
            "arm-type-mismatch",
            "Yield Match result Success of (1) with Ok value then value Error code then false End match",
            "G005",
        ),
        (
            "non-scalar-arms",
            "item=Match result Success of (1) with Ok value then None of Int Error code then Some of (code) End match Yield 0",
            "G005",
        ),
        (
            "success-binder-in-error",
            "Yield Match result Failure of Int(1) with Ok value then value Error code then value End match",
            "G001",
        ),
        (
            "error-binder-in-success",
            "Yield Match result Success of (1) with Ok value then code Error code then code End match",
            "G001",
        ),
        (
            "binder-escape",
            "item=Match result Success of (1) with Ok value then value Error code then code End match Yield value",
            "G001",
        ),
        (
            "outer-shadow",
            "value=5 Yield Match result Success of (1) with Ok value then value Error code then code End match",
            "G009",
        ),
        (
            "parameter-shadow",
            "Function f(code:Int) returns Int Return Match result Success of (7) with Ok value then value Error code then code End match End function Yield f(8)",
            "G009",
        ),
        (
            "failure-text-code",
            "item=Failure of Int(\"bad\") Yield 0",
            "G005",
        ),
        (
            "failure-bool-code",
            "item=Failure of Bool(false) Yield 0",
            "G005",
        ),
        (
            "failure-tag-code",
            "item=Failure of Int(Some of (2)) Yield 0",
            "G005",
        ),
        (
            "failure-type-required",
            "item=Failure of (5) Yield 0",
            "G006",
        ),
        (
            "failure-record-type",
            "Record R(value:Int) item=Failure of R(5) Yield 0",
            "G006",
        ),
        ("success-array", "v=[1] item=Success of (v) Yield 0", "G005"),
        (
            "success-result",
            "item=Success of (Failure of Int(2)) Yield 0",
            "G005",
        ),
        (
            "type-nested",
            "Function f(x:Result<Option<Int>>) returns Int Return 0 End function Yield 0",
            "G006",
        ),
        (
            "conditional-variant-type",
            "item=if true then Success of (1) else Failure of Bool(2) Yield 0",
            "G005",
        ),
        (
            "conditional-tag-kind",
            "item=if true then Success of (1) else Some of (2) Yield 0",
            "G005",
        ),
        (
            "return-mismatch",
            "Function f() returns Result<Int> Return Success of (true) End function Yield 0",
            "G005",
        ),
        (
            "parameter-mismatch",
            "Function f(value:Result<Int>) returns Int Return 0 End function Yield f(Failure of Bool(5))",
            "G005",
        ),
        (
            "error-evaluation-cannot-hide-unbound",
            "Yield Match result Success of (1) with Ok value then value Error code then code+missing End match",
            "G001",
        ),
    ] {
        cases.push(case(format!("tag-res-{suffix}"), src, reject(code)));
    }
}

fn seeds(cases: &mut Vec<Case>) {
    // Fixed deterministic input stream. Expected values derive from scalar
    // formulas without evaluating Syle or asking the production compiler.
    let mut state = 0x9e37_79b9_7f4a_7c15_u64;
    let mut next = || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };
    for i in 0..64 {
        let a = (next() % 401) as i64 - 200;
        let b = (next() % 401) as i64 - 200;
        let select = next() & 1 != 0;
        let (src, out) = match i % 4 {
            0 => {
                let src = format!(
                    "p={a} q={b} item=if {select} then Some of (p+q) else None of Int Yield Match option item with Some value then value*2 None then p-q End match"
                );
                let out = if select { (a + b) * 2 } else { a - b };
                (src, format!("{out}\n"))
            }
            1 => {
                let src = format!(
                    "p={a} q={b} item=if {select} then Success of (p<q) else Failure of Bool(p-q) Display Match result item with Ok value then value Error code then code<0 End match Yield Match result item with Ok value then if value then 5 else 9 Error code then code End match"
                );
                let out = if select {
                    if a < b { 5 } else { 9 }
                } else {
                    a - b
                };
                (src, format!("{}\n{out}\n", a < b))
            }
            2 => {
                let src = format!(
                    "Function pack(v:Int, ok:Bool) returns Result<Int> Return if ok then Success of (v) else Failure of Int(v) End function p={a} q={b} item=pack(p,{select}) copy=item Set item to pack(q,not {select}) x=Match result copy with Ok v then v+3 Error e then e-3 End match item2=Some of (Match result item with Ok v then v*2 Error e then e*3 End match) Yield x+(Match option item2 with Some v then v None then 0 End match)"
                );
                let out = if select { a + 3 + b * 3 } else { a - 3 + b * 2 };
                (src, format!("{out}\n"))
            }
            _ => {
                let src = format!(
                    "Function say(x:Int) returns Int Display x Return x End function Function make(x:Int, yes:Bool) returns Option<Int> Display x Return if yes then Some of (x) else None of Int End function p={a} q={b} Yield say(q)+(Match option make(p,{select}) with Some v then say(v+1) None then say(q-1) End match)"
                );
                let selected = if select { a + 1 } else { b - 1 };
                (src, format!("{b}\n{a}\n{selected}\n{}\n", b + selected))
            }
        };
        cases.push(case(format!("tag-seed-{i:02}"), src, ok(out)));
    }
}

fn boundaries(cases: &mut Vec<Case>) {
    cases.push(module(
        "tag-target-module-roundtrip",
        "Function private(value:Option<Bool>) returns Option<Bool> Return value End function Export Function relay(value:Option<Bool>) returns Option<Bool> Return private(value) End function Export Function failure(value:Result<Int>) returns Result<Int> Return value End function",
        "item=lib::relay(Some of (false)) Display Match option item with Some v then v None then true End match item2=lib::failure(Failure of Int(7024)) Yield Match result item2 with Ok v then v Error e then e End match",
        ok("false\n7024\n"),
        &[],
    ));
    cases.push(module(
        "tag-target-module-private",
        "Function private(value:Option<Bool>) returns Option<Bool> Return value End function",
        "item=lib::private(None of Bool) Yield 0",
        reject("G001"),
        &[],
    ));
    cases.push(module(
        "tag-target-module-exact-type",
        "Export Function exported(value:Option<Bool>) returns Option<Bool> Return value End function",
        "item=lib::exported(None of Int) Yield 0",
        reject("G005"),
        &[],
    ));
    cases.push(module(
        "tag-target-module-invalid-body",
        "Export Function exported() returns Result<Int> Return None of Int End function",
        "item=lib::exported() Yield 0",
        Expected::Reject("lib.syl", "G005"),
        &[],
    ));

    for (suffix, expr, expect32, expect64) in [
        (
            "some-overflow",
            "item=Some of (2147483647+1)",
            fault("R001", "begin\n"),
            ok("begin\n2147483648\n"),
        ),
        (
            "result-error-overflow",
            "item=Failure of Bool(-2147483648-1)",
            fault("R001", "begin\n"),
            ok("begin\n-2147483649\n"),
        ),
        (
            "some-max-int",
            "item=Some of (9223372036854775807)",
            reject("G008"),
            ok("begin\n9223372036854775807\n"),
        ),
        (
            "result-min-int",
            "item=Failure of Bool(-9223372036854775808)",
            reject("G008"),
            ok("begin\n-9223372036854775808\n"),
        ),
    ] {
        let select = if suffix.starts_with("some") {
            OPTION_INT
        } else {
            "Match result item with Ok value then 0 Error code then code End match"
        };
        let mut fixture = case(
            format!("tag-target-{suffix}"),
            format!("Display \"begin\" {expr} Yield {select}"),
            expect64,
        );
        fixture.0.want[0] = expect32;
        cases.push(fixture);
    }

    let parameters = (0..64)
        .map(|i| {
            format!(
                "p{i}:{}",
                if i % 2 == 0 {
                    "Option<Int>"
                } else {
                    "Result<Bool>"
                }
            )
        })
        .collect::<Vec<_>>()
        .join(",");
    let arguments = (0..64)
        .map(|i| {
            if i % 2 == 0 {
                format!("Some of ({i})")
            } else {
                format!("Failure of Bool(-{i})")
            }
        })
        .collect::<Vec<_>>()
        .join(",");
    cases.push(case(
        "tag-target-abi-64-tagged-parameters",
        format!("Function wide({parameters}) returns Result<Bool> Display Match option p62 with Some value then value None then -1 End match Return p63 End function item=wide({arguments}) Yield Match result item with Ok value then 1 Error code then code End match"),
        ok("62\n-63\n"),
    ));
    cases.push(case(
        "tag-target-abi-65-tagged-parameters",
        format!("Function wide({parameters},more:Option<Bool>) returns Int Return 0 End function Yield 0"),
        reject("C001"),
    ));

    for (depth, expected) in [(128, ok("67\n")), (129, fault("R005", ""))] {
        cases.push(case(
            format!("tag-target-abi-depth-{depth}"),
            format!("Function recurse(n:Int, value:Result<Bool>) returns Result<Bool> Return if n==1 then value else recurse(n-1,value) End function item=recurse({depth},Failure of Bool(67)) Yield Match result item with Ok value then 0 Error code then code End match"),
            expected,
        ));
    }
    cases.push(case(
        "tag-target-abi-adjacent-returns",
        "Function optionValue(v:Int) returns Option<Int> Return Some of (v) End function Function resultValue(v:Int) returns Result<Bool> Return Failure of Bool(v) End function Function combine(a:Option<Int>, b:Result<Bool>, c:Option<Int>, d:Result<Bool>) returns Int x=Match option a with Some v then v None then 0 End match y=Match result b with Ok v then 0 Error e then e End match z=Match option c with Some v then v None then 0 End match w=Match result d with Ok v then 0 Error e then e End match Return 1000*x+100*y+10*z+w End function Yield combine(optionValue(4),resultValue(7),optionValue(2),resultValue(6))",
        ok("4726\n"),
    ));

    for (depth, group, expected) in [
        (47, false, ok("1\n")),
        (48, false, reject("C001")),
        (23, true, ok("1\n")),
        (24, true, reject("C001")),
    ] {
        let expr = (0..depth).fold("1".to_owned(), |inner, i| {
            let text = format!("Match option x with Some b{i} then {inner} None then 0 End match");
            if group { format!("({text})") } else { text }
        });
        let form = if group { "group" } else { "open" };
        cases.push(case(
            format!("tag-target-parser-{form}-{depth}"),
            format!("x=Some of (1) Yield {expr}"),
            expected,
        ));
    }

    cases.push(case(
        "tag-target-skipped-exclusive-loan-conflict",
        "Function take(values:borrow mutable Array<Int>, n:Int) returns Int Return n End function values=[1] Yield take(values,Match option None of Int with Some value then values[value] None then 0 End match)",
        reject("G017"),
    ));
    cases.push(case(
        "tag-target-possibly-moved-after-match",
        "Function consume(value:Text) returns Int Return 1 End function note=\"owned\" x=Match option None of Int with Some value then consume(note) None then 0 End match Display note Yield x",
        reject("G015"),
    ));
}

pub fn accounted() -> Vec<Case> {
    let with_division = "Function consume(v:Text, values:borrow Array<Int>, n:Int) returns Int Display v Return values[0]+n End function Function explode(n:Int) returns Int Display n Return 9/(n-n) End function values=[3,9] note=\"live\" Display note";
    let with_alloc = "Function consume(v:Text, values:borrow Array<Int>, n:Int) returns Int Display v Return values[0]+n End function Function measure(v:Text) returns Int Display v Return 4 End function values=[3,9] note=\"live\" Display note";
    let with_bounds = "Function consume(v:Text, values:borrow Array<Int>, n:Int) returns Int Display v Return values[0]+n End function Function readAt(values:borrow Array<Int>, n:Int) returns Int Return values[n] End function values=[3,9] note=\"live\" Display note";
    let filtered = "Function log(n:Int) returns Int Display n Return n End function Function make(n:Int) returns Option<Int> Display 2 Return Some of (n) End function";
    let mut fixtures = vec![
        case(
            "tag-account-scalar-no-allocation",
            format!(
                "item=Some of (11) Display {OPTION_INT} another=Failure of Int(8) Yield Match result another with Ok value then value Error code then code End match"
            ),
            ok("11\n8\n"),
        ),
        case(
            "tag-account-scrutinee-and-order",
            format!(
                "{filtered} Yield log(1)+(Match option make(9) with Some value then log(value) None then log(80) End match)+log(3)"
            ),
            ok("1\n2\n9\n3\n13\n"),
        ),
        case(
            "tag-account-skipped-runtime-fault",
            format!(
                "{with_division} Yield consume(\"pending\",values,Match result Success of (5) with Ok value then value Error code then explode(code) End match)"
            ),
            ok("live\npending\n8\n"),
        ),
        case(
            "tag-account-pending-text-shared-array-fault",
            format!(
                "{with_division} Yield consume(\"pending\",values,Match result Failure of Int(44) with Ok value then value Error code then explode(code) End match)"
            ),
            fault("R002", "live\n44\n"),
        ),
        case(
            "tag-account-selected-allocation",
            format!(
                "{with_alloc} Yield consume(\"pending\",values,Match option None of Int with Some value then value None then measure(\"selected\") End match)"
            ),
            ok("live\nselected\npending\n7\n"),
        ),
        case(
            "tag-account-injected-allocation",
            format!(
                "{with_alloc} Yield consume(\"pending\",values,Match option None of Int with Some value then value None then measure(\"selected\") End match)"
            ),
            fault("R006", "live\n"),
        ),
        case(
            "tag-account-selected-bounds-fault",
            format!(
                "{with_bounds} Yield consume(\"pending\",values,Match option Some of (2) with Some value then readAt(values,value) None then 0 End match)"
            ),
            fault("R007", "live\n"),
        ),
        case(
            "tag-account-skipped-bounds-fault",
            "values=[3,9] note=\"live\" Display note Yield Match option None of Int with Some value then values[2] None then 7 End match",
            ok("live\n7\n"),
        ),
        case(
            "tag-account-selected-input-fault",
            "Function next(v:Int) returns Int Display v Read v Return v End function note=\"live\" Display note Yield Match result Failure of Int(19) with Ok value then value Error code then next(code) End match",
            fault("R003", "live\n19\n"),
        ),
        case(
            "tag-account-selected-size-fault",
            "Function expand(n:Int) returns Int v=newIntArray(n,1) Return length(v) End function values=[3,9] note=\"live\" Display note Yield Match result Failure of Int(4097) with Ok value then value Error code then expand(code) End match",
            fault("R008", "live\n"),
        ),
        case(
            "tag-account-nested-match-sum",
            "values=[1,2,3] Yield Sum of Match option Some of (v*2) with Some value then Match result Success of (value) with Ok inner then inner Error code then 0 End match None then 0 End match for v in values where Match result Success of (v>1) with Ok keep then Match option Some of (keep) with Some flag then flag None then false End match Error code then false End match End sum",
            ok("10\n"),
        ),
    ];
    let drops: &[&[i128]] = &[
        &[],
        &[],
        &[3, 2, 1],
        &[3, 2, 1],
        &[4, 3, 2, 1],
        &[3, 2, 1],
        &[3, 2, 1],
        &[2, 1],
        &[1],
        &[2, 1],
        &[1],
    ];
    assert_eq!(fixtures.len(), drops.len());
    for (fixture, &drop_order) in fixtures.iter_mut().zip(drops) {
        fixture.0.drops = drop_order.into();
        if fixture.0.id == "tag-account-injected-allocation" {
            fixture.0.fail = 4;
        }
        if fixture.0.id == "tag-account-selected-input-fault" {
            fixture.1 = b"bad\n".to_vec();
        }
    }
    fixtures
}
