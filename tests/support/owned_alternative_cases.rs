//! SYL-GRAM-003, SYL-MEM-001, SYL-MEM-002 and SYL-EXEC-001.
//! Each case states its result and cleanup order independently of compiler IR.
use super::project_cases::{Expected, Tree};
use std::collections::BTreeMap;

type Case = (Tree, Vec<u8>);

fn run(status: &'static str, stdout: impl Into<String>) -> Expected {
    Expected::Run(status, stdout.into())
}

fn case(id: &str, source: impl AsRef<str>, expected: Expected, drops: &[i128]) -> Case {
    (
        Tree {
            id: format!("owned-alternative-{id}"),
            files: BTreeMap::from([("main.syl".into(), source.as_ref().as_bytes().to_vec())]),
            want: [expected.clone(), expected],
            drops: drops.to_vec(),
            fail: 0,
        },
        vec![],
    )
}

fn ok(id: &str, source: impl AsRef<str>, stdout: impl Into<String>, drops: &[i128]) -> Case {
    case(id, source, run("ok", stdout), drops)
}

fn reject(id: &str, source: impl AsRef<str>, code: &'static str) -> Case {
    case(id, source, Expected::Reject("main.syl", code), &[])
}

fn module(id: &str, lib: &str, main: &str, want: Expected, drops: &[i128]) -> Case {
    let mut fixture = case(
        id,
        format!("Import \"lib.syl\" as lib\n{main}"),
        want,
        drops,
    );
    fixture
        .0
        .files
        .insert("lib.syl".into(), lib.as_bytes().to_vec());
    fixture
}

#[allow(dead_code)]
pub fn cases() -> Vec<Case> {
    let mut fixtures = Vec::new();
    values(&mut fixtures);
    rejected(&mut fixtures);
    boundaries(&mut fixtures);
    assert!(fixtures.len() >= 60);
    seeded(&mut fixtures);
    fixtures.extend(accounted());
    fixtures
}

#[allow(dead_code)]
fn values(fixtures: &mut Vec<Case>) {
    for (id, source, stdout, drops) in [
        ("option-empty", "item=None of Text Yield 0", "0\n", &[][..]),
        (
            "option-owned-literal",
            "item=Some of (\"one\") Yield 0",
            "0\n",
            &[1],
        ),
        (
            "option-move-in",
            "message=\"one\" item=Some of (message) Yield 1",
            "1\n",
            &[1],
        ),
        (
            "option-move-between-bindings",
            "first=Some of (\"one\") second=first Yield 1",
            "1\n",
            &[1],
        ),
        (
            "option-move-absence",
            "first=None of Text second=first Yield 1",
            "1\n",
            &[],
        ),
        (
            "option-replace-present",
            "item=Some of (\"one\") Set item to Some of (\"two\") Yield 2",
            "2\n",
            &[1, 2],
        ),
        (
            "option-replace-with-empty",
            "item=Some of (\"one\") Set item to None of Text Yield 2",
            "2\n",
            &[1],
        ),
        (
            "option-replace-empty",
            "item=None of Text Set item to Some of (\"two\") Yield 2",
            "2\n",
            &[1],
        ),
        (
            "option-replace-empty-with-empty",
            "item=None of Text Set item to None of Text Yield 2",
            "2\n",
            &[],
        ),
        (
            "option-reinitialize-moved",
            "item=Some of (\"one\") moved=item Set item to Some of (\"two\") Yield 2",
            "2\n",
            &[2, 1],
        ),
        (
            "option-owning-parameter",
            "Function ignore(a:Option<Text>) returns Int Return 8 End function item=Some of (\"one\") Yield ignore(item)",
            "8\n",
            &[1],
        ),
        (
            "option-owning-return",
            "Function wrap(text:Text) returns Option<Text> Return Some of (text) End function item=wrap(\"one\") Yield 4",
            "4\n",
            &[1],
        ),
        (
            "result-empty-success-payload",
            "item=Success of (\"\") Yield 3",
            "3\n",
            &[1],
        ),
        (
            "result-move-in",
            "source=\"one\" item=Success of (source) moved=item Yield 3",
            "3\n",
            &[1],
        ),
        (
            "result-move-failure",
            "item=Failure of Text(-17) moved=item Yield Match result moved with Ok payload then 0 Error code then code End match",
            "-17\n",
            &[],
        ),
        (
            "result-replace-success",
            "item=Success of (\"one\") Set item to Success of (\"two\") Yield 2",
            "2\n",
            &[1, 2],
        ),
        (
            "result-replace-with-failure",
            "item=Success of (\"one\") Set item to Failure of Text(0) Yield 2",
            "2\n",
            &[1],
        ),
        (
            "result-replace-failure",
            "item=Failure of Text(57) Set item to Success of (\"two\") Yield 2",
            "2\n",
            &[1],
        ),
        (
            "result-replace-failure-with-failure",
            "item=Failure of Text(57) Set item to Failure of Text(-9) Yield Match result item with Ok payload then 0 Error code then code End match",
            "-9\n",
            &[],
        ),
        (
            "result-owning-parameter",
            "Function ignore(a:Result<Text>) returns Int Return 8 End function Yield ignore(Success of (\"one\"))",
            "8\n",
            &[1],
        ),
        (
            "result-owning-return",
            "Function wrap(text:Text) returns Result<Text> Return Success of (text) End function item=wrap(\"one\") Yield 4",
            "4\n",
            &[1],
        ),
        (
            "result-error-return",
            "Function fail(n:Int) returns Result<Text> Return Failure of Text(n-1) End function Yield Match result fail(6) with Ok text then 0 Error code then code End match",
            "5\n",
            &[],
        ),
        (
            "match-option-uses-text",
            "item=Some of (\"é\") Yield Match option item with Some message then byteLength(message) None then 0 End match",
            "2\n",
            &[1],
        ),
        (
            "match-result-uses-text",
            "item=Success of (\"abc\") Display Match result item with Ok message then byteLength(message)==3 Error code then false End match Yield 0",
            "true\n0\n",
            &[1],
        ),
        (
            "match-option-unused-binder",
            "Yield Match option Some of (\"unused\") with Some payload then 7 None then 0 End match",
            "7\n",
            &[1],
        ),
        (
            "match-result-unused-binder",
            "Yield Match result Success of (\"unused\") with Ok payload then 7 Error code then code End match",
            "7\n",
            &[1],
        ),
        (
            "match-option-owned-result",
            "Display Match option Some of (\"selected\") with Some payload then payload None then \"missing\" End match Yield 0",
            "selected\n0\n",
            &[1],
        ),
        (
            "match-option-owned-fallback",
            "Display Match option None of Text with Some payload then payload None then \"missing\" End match Yield 0",
            "missing\n0\n",
            &[1],
        ),
        (
            "match-result-owned-result",
            "Display Match result Success of (\"selected\") with Ok payload then payload Error code then \"failed\" End match Yield 0",
            "selected\n0\n",
            &[1],
        ),
        (
            "match-result-owned-fallback",
            "Display Match result Failure of Text(-9) with Ok payload then payload Error code then \"failed\" End match Yield 0",
            "failed\n0\n",
            &[1],
        ),
        (
            "match-scalar-selector-owned-result",
            "item=Some of (1) Display Match option item with Some n then \"first\" None then \"second\" End match Yield 0",
            "first\n0\n",
            &[1],
        ),
        (
            "match-scalar-selector-owned-fallback",
            "item=Failure of Bool(-9) Display Match result item with Ok flag then \"first\" Error code then \"second\" End match Yield 0",
            "second\n0\n",
            &[1],
        ),
        (
            "match-moves-outer-owner-in-both-arms",
            "other=\"outside\" item=Some of (\"inside\") message=Match option item with Some payload then other None then other End match Display message Yield 0",
            "outside\n0\n",
            &[2, 1],
        ),
        (
            "match-and-reinitialize-selector",
            "item=Some of (\"here\") Display Match option item with Some payload then payload None then \"missing\" End match Set item to None of Text Yield Match option item with Some payload then 0 None then 1 End match",
            "here\n1\n",
            &[1],
        ),
        (
            "match-nested-owned-option-result",
            "inner=Success of (\"inner\") outer=Some of (\"outer\") Display Match option outer with Some src then Match result inner with Ok dst then dst Error code then src End match None then \"missing\" End match Yield 0",
            "inner\n0\n",
            &[2, 1],
        ),
        (
            "match-binder-rewrapped",
            "Function pack(a:Text) returns Option<Text> Return Some of (a) End function Function size(a:Option<Text>) returns Int Return Match option a with Some v then byteLength(v) None then 0 End match End function Yield Match result Success of (\"same\") with Ok payload then size(pack(payload)) Error code then code End match",
            "4\n",
            &[1],
        ),
        (
            "match-binder-shadow-across-arms",
            "Yield Match result Failure of Text(33) with Ok data then byteLength(data) Error data then data End match",
            "33\n",
            &[],
        ),
        (
            "match-binder-shadow-across-matches",
            "a=Some of (\"a\") b=Some of (\"bb\") x=Match option a with Some v then byteLength(v) None then 0 End match Yield x+Match option b with Some v then byteLength(v) None then 0 End match",
            "3\n",
            &[1, 2],
        ),
        (
            "match-unused-arm-does-not-fault",
            "Yield Match result Failure of Text(8) with Ok payload then 1/0 Error code then code End match",
            "8\n",
            &[],
        ),
        (
            "match-option-selector-once",
            "Function make() returns Option<Text> Display \"once\" Return Some of (\"chosen\") End function Display Match option make() with Some payload then payload None then \"skipped\" End match Yield 0",
            "once\nchosen\n0\n",
            &[1],
        ),
    ] {
        fixtures.push(ok(id, source, stdout, drops));
    }
}

#[allow(dead_code)]
fn rejected(fixtures: &mut Vec<Case>) {
    for (id, source, code) in [
        (
            "moved-text-after-some",
            "message=\"one\" item=Some of (message) Display message Yield 0",
            "G015",
        ),
        (
            "moved-text-after-success",
            "message=\"one\" item=Success of (message) Display message Yield 0",
            "G015",
        ),
        (
            "option-move-twice",
            "a=Some of (\"one\") b=a c=a Yield 0",
            "G015",
        ),
        (
            "option-empty-move-twice",
            "a=None of Text b=a c=a Yield 0",
            "G015",
        ),
        (
            "result-move-twice",
            "a=Success of (\"one\") b=a c=a Yield 0",
            "G015",
        ),
        (
            "result-failure-move-twice",
            "a=Failure of Text(7) b=a c=a Yield 0",
            "G015",
        ),
        (
            "option-use-after-match",
            "a=Some of (\"one\") x=Match option a with Some v then 1 None then 0 End match b=a Yield x",
            "G015",
        ),
        (
            "option-empty-use-after-match",
            "a=None of Text x=Match option a with Some v then 1 None then 0 End match b=a Yield x",
            "G015",
        ),
        (
            "result-use-after-match",
            "a=Success of (\"one\") x=Match result a with Ok v then 1 Error c then c End match b=a Yield x",
            "G015",
        ),
        (
            "result-failure-use-after-match",
            "a=Failure of Text(-7) x=Match result a with Ok v then 1 Error c then c End match b=a Yield x",
            "G015",
        ),
        (
            "match-reuse-selector-in-active-arm",
            "Function consume(a:Option<Text>) returns Int Return 1 End function a=Some of (\"one\") Yield Match option a with Some v then consume(a) None then 0 End match",
            "G015",
        ),
        (
            "match-reuse-selector-in-inactive-arm",
            "Function consume(a:Result<Text>) returns Int Return 1 End function a=Success of (\"one\") Yield Match result a with Ok v then 1 Error c then consume(a) End match",
            "G015",
        ),
        (
            "match-pass-binder-twice",
            "Function consume(a:Text,b:Text) returns Int Return 1 End function Yield Match option Some of (\"one\") with Some v then consume(v,v) None then 0 End match",
            "G015",
        ),
        (
            "match-one-arm-possibly-moves-owner",
            "Function consume(a:Text) returns Int Return 1 End function message=\"one\" a=None of Text x=Match option a with Some v then consume(message) None then 0 End match Display message Yield x",
            "G015",
        ),
        (
            "match-double-move-alternatives",
            "Function consume(a:Option<Text>,b:Option<Text>) returns Int Return 1 End function item=None of Text Yield consume(item,item)",
            "G015",
        ),
        (
            "match-option-binder-escape",
            "a=Some of (\"one\") x=Match option a with Some msg then 1 None then 0 End match Display msg Yield x",
            "G001",
        ),
        (
            "match-result-binder-in-wrong-arm",
            "a=Success of (\"one\") Yield Match result a with Ok msg then 1 Error code then byteLength(msg) End match",
            "G001",
        ),
        (
            "match-result-error-in-wrong-arm",
            "a=Success of (\"one\") Yield Match result a with Ok msg then code Error code then code End match",
            "G001",
        ),
        (
            "match-binder-shadow",
            "msg=1 Yield Match option Some of (\"one\") with Some msg then 0 None then 1 End match",
            "G009",
        ),
        (
            "match-mismatched-arm-types",
            "a=Success of (\"one\") Display Match result a with Ok msg then msg Error code then code End match Yield 0",
            "G005",
        ),
        (
            "match-owned-tagged-arms-unsupported",
            "a=Success of (\"one\") b=Match result a with Ok msg then Some of (msg) Error code then None of Text End match Yield 0",
            "G005",
        ),
        (
            "match-wrong-kind",
            "a=Some of (\"one\") Yield Match result a with Ok msg then 1 Error code then code End match",
            "G005",
        ),
        (
            "match-missing-none",
            "Yield Match option Some of (\"one\") with Some msg then 1 End match",
            "G006",
        ),
        (
            "match-missing-error",
            "Yield Match result Success of (\"one\") with Ok msg then 1 End match",
            "G006",
        ),
        (
            "match-error-wrong-type",
            "a=Failure of Text(true) Yield 0",
            "G005",
        ),
        (
            "option-forbids-borrow-parameter",
            "Function accept(a:borrow Option<Text>) returns Int Return 0 End function Yield 0",
            "G006",
        ),
        (
            "result-forbids-borrow-parameter",
            "Function accept(a:borrow Result<Text>) returns Int Return 0 End function Yield 0",
            "G006",
        ),
        (
            "option-forbids-nesting",
            "Function install(a:Option<Result<Text>>) returns Int Return 0 End function Yield 0",
            "G006",
        ),
        (
            "result-forbids-nesting",
            "item=Success of (None of Text) Yield 0",
            "G005",
        ),
        (
            "option-set-mismatched-payload",
            "item=None of Text Set item to None of Bool Yield 0",
            "G005",
        ),
        (
            "result-set-mismatched-payload",
            "item=Failure of Text(3) Set item to Failure of Int(3) Yield 0",
            "G005",
        ),
        (
            "result-function-return-mismatch",
            "Function get() returns Result<Text> Return Failure of Int(3) End function Yield 0",
            "G005",
        ),
        (
            "option-function-argument-mismatch",
            "Function get(a:Option<Text>) returns Int Return 0 End function Yield get(None of Int)",
            "G005",
        ),
        (
            "option-generic-substitution-rejected",
            "Function id<T>(a:T) returns T Return a End function x=id(None of Text) Yield 0",
            "G005",
        ),
        (
            "result-conditional-unsupported",
            "x=if true then Failure of Text(1) else Failure of Text(2) Yield 0",
            "G005",
        ),
        (
            "result-direct-display-rejected",
            "Display Failure of Text(0) Yield 0",
            "G005",
        ),
        ("option-direct-yield-rejected", "Yield None of Text", "G005"),
    ] {
        fixtures.push(reject(id, source, code));
    }
}

#[allow(dead_code)]
fn boundaries(fixtures: &mut Vec<Case>) {
    fixtures.push(module(
        "module-option-roundtrip",
        "Export Function pass(a:Option<Text>) returns Option<Text> Return a End function",
        "a=lib::pass(Some of (\"module\")) Display Match option a with Some msg then msg None then \"empty\" End match Yield 0",
        run("ok", "module\n0\n"),
        &[1],
    ));
    fixtures.push(module(
        "module-result-roundtrip",
        "Export Function pass(a:Result<Text>) returns Result<Text> Return a End function",
        "a=lib::pass(Failure of Text(-123)) Yield Match result a with Ok msg then 0 Error code then code End match",
        run("ok", "-123\n"),
        &[],
    ));
    fixtures.push(module(
        "module-direct-export-ownership",
        "Function wrap(a:Text) returns Result<Text> Return Success of (a) End function Export Function relay(a:Text) returns Result<Text> Return wrap(a) End function",
        "Display Match result lib::relay(\"module\") with Ok msg then msg Error code then \"empty\" End match Yield 1",
        run("ok", "module\n1\n"),
        &[1],
    ));
    fixtures.push(module(
        "module-private-rejection",
        "Function pass(a:Result<Text>) returns Result<Text> Return a End function",
        "a=lib::pass(Failure of Text(0)) Yield 0",
        Expected::Reject("main.syl", "G001"),
        &[],
    ));
    fixtures.push(module(
        "module-uncalled-invalid-export",
        "Export Function wrong(a:Option<Text>) returns Option<Text> used=a Return a End function",
        "Yield 0",
        Expected::Reject("lib.syl", "G015"),
        &[],
    ));

    let mut wide = ok(
        "result-minimum-signed-code",
        "Function roundtrip(a:Result<Text>) returns Result<Text> Return a End function Yield Match result roundtrip(Failure of Text(-9223372036854775808)) with Ok msg then 0 Error code then code End match",
        "-9223372036854775808\n",
        &[],
    );
    wide.0.want[0] = Expected::Reject("main.syl", "G008");
    fixtures.push(wide);
    let mut wide = ok(
        "result-profile-overflow",
        "Display \"before\" live=Some of (\"kept\") Yield Match result Failure of Text(2147483647+1) with Ok msg then 0 Error code then code End match",
        "before\n2147483648\n",
        &[1],
    );
    wide.0.want[0] = run("R001", "before\n");
    fixtures.push(wide);

    let params = (0..64)
        .map(|i| {
            format!(
                "p{i}:{}<Text>",
                if i % 2 == 0 { "Option" } else { "Result" }
            )
        })
        .collect::<Vec<_>>()
        .join(",");
    let args = (0..64)
        .map(|i| match i {
            0 => "Some of (\"first\")".into(),
            63 => "Success of (\"last\")".into(),
            _ if i % 2 == 0 => "None of Text".into(),
            _ => format!("Failure of Text(-{i})"),
        })
        .collect::<Vec<_>>()
        .join(",");
    fixtures.push(ok(
        "abi-64-mixed-tagged-owners",
        format!("Function wide({params}) returns Result<Text> Display Match option p0 with Some a then a None then \"missing\" End match Return p63 End function Display Match result wide({args}) with Ok b then b Error c then \"missing\" End match Yield 0"),
        "first\nlast\n0\n",
        &[1,2],
    ));
    fixtures.push(reject(
        "abi-65-mixed-tagged-owners",
        format!("Function wide({params},p64:Option<Text>) returns Option<Text> Return p64 End function Yield 0"),
        "C001",
    ));
}

#[allow(dead_code)]
fn seeded(fixtures: &mut Vec<Case>) {
    let mut state = 0x30ec_4c6d_953a_218f_u64;
    let mut next = || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };
    for index in 0..32 {
        let token = format!("v{}", next() % 901);
        let error = (next() % 201) as i64 - 100;
        let active = next() & 1 != 0;
        let (source, stdout, drops) = match index % 4 {
            0 => {
                let constructor = if active {
                    format!("Some of (\"{token}\")")
                } else {
                    "None of Text".into()
                };
                (
                    format!(
                        "a={constructor} b=a Display Match option b with Some t then t None then \"default\" End match Yield {error}"
                    ),
                    format!("{}\n{error}\n", if active { &token } else { "default" }),
                    vec![1],
                )
            }
            1 => {
                let constructor = if active {
                    format!("Success of (\"{token}\")")
                } else {
                    format!("Failure of Text({error})")
                };
                (
                    format!(
                        "Function pass(a:Result<Text>) returns Result<Text> Return a End function r=pass({constructor}) Yield Match result r with Ok t then byteLength(t) Error e then e End match"
                    ),
                    format!("{}\n", if active { token.len() as i64 } else { error }),
                    if active { vec![1] } else { vec![] },
                )
            }
            2 => {
                let replacement = if active {
                    format!("Some of (\"{token}\")")
                } else {
                    "None of Text".into()
                };
                (
                    format!(
                        "r=Some of (\"old\") Set r to {replacement} Yield Match option r with Some t then byteLength(t) None then {error} End match"
                    ),
                    format!("{}\n", if active { token.len() as i64 } else { error }),
                    if active { vec![1, 2] } else { vec![1] },
                )
            }
            _ => {
                let initial = if active {
                    format!("Success of (\"{token}\")")
                } else {
                    format!("Failure of Text({error})")
                };
                (
                    format!(
                        "r={initial} Set r to Failure of Text({error}+2) Yield Match result r with Ok t then byteLength(t) Error e then e End match"
                    ),
                    format!("{}\n", error + 2),
                    if active { vec![1] } else { vec![] },
                )
            }
        };
        fixtures.push(ok(&format!("seed-{index:02}"), source, stdout, &drops));
    }
}

pub fn accounted() -> Vec<Case> {
    let constructors = "Display \"begin\" held=\"old\" tagged=Some of (\"new\") out=Match option tagged with Some msg then \"chosen\" None then \"wrong\" End match Display out Yield 0";
    let depth = "Function step(n:Int,item:Option<Text>) returns Int value=0 If n==1 then Set value to Match option item with Some msg then byteLength(msg) None then 0 End match else Set value to step(n-1,item) End if Return value End function";
    let mut fixtures = vec![
        ok(
            "account-generic-no-allocation",
            "Function id<T>(value:T) returns T Return value End function Display id(false) Yield id(74)",
            "false\n74\n",
            &[],
        ),
        ok(
            "account-inactive-needs-no-resource",
            "Function pass(a:Result<Text>,b:Option<Text>) returns Result<Text> Return a End function code=Match result pass(Failure of Text(-2147483648),None of Text) with Ok msg then 0 Error why then why End match Yield code",
            "-2147483648\n",
            &[],
        ),
        ok(
            "account-wrap-and-extract-same-resource",
            "message=\"actual\" item=Some of (message) Display Match option item with Some payload then payload None then \"unused\" End match Yield 0",
            "actual\n0\n",
            &[1],
        ),
        ok(
            "account-replacement-order",
            constructors,
            "begin\nchosen\n0\n",
            &[2, 3, 1],
        ),
        ok(
            "account-pending-args-and-arm-result",
            "Function consume(a:Text,b:Text) returns Int Display a Display b Return 0 End function Yield consume(\"pending\",Match result Success of (\"unused binder\") with Ok msg then \"arm result\" Error code then \"wrong\" End match)",
            "pending\narm result\n0\n",
            &[2, 3, 1],
        ),
        ok(
            "account-release-to-failure",
            "a=Success of (\"one\") Set a to Failure of Text(-1) Yield Match result a with Ok payload then 0 Error code then code End match",
            "-1\n",
            &[1],
        ),
        ok(
            "account-crossed-active-return-lanes",
            "Function wrapOpt(a:Text) returns Option<Text> Return Some of (a) End function Function wrapRes(a:Text) returns Result<Text> Return Success of (a) End function Function pair(a:Option<Text>,b:Result<Text>) returns Int Display Match option a with Some x then x None then \"missing\" End match Display Match result b with Ok y then y Error e then \"bad\" End match Return 7 End function Yield pair(wrapOpt(\"option\"),wrapRes(\"result\"))",
            "option\nresult\n7\n",
            &[1, 2],
        ),
        case(
            "account-fault-during-constructor",
            "Function bad() returns Text Display \"constructor\" n=1/0 Return \"never\" End function a=Some of (\"old\") Set a to Some of (bad()) Yield 0",
            run("R002", "constructor\n"),
            &[1],
        ),
        case(
            "account-fault-during-selector",
            "Function bad() returns Option<Text> held=\"inner\" Display \"selector\" n=1/0 Return Some of (held) End function outside=\"outer\" Yield Match option bad() with Some msg then 1 None then 0 End match",
            run("R002", "selector\n"),
            &[2, 1],
        ),
        case(
            "account-fault-in-active-arm",
            "Function measure(a:Option<Text>,b:borrow Array<Int>,n:Int) returns Int Return n End function rows=[4] pending=Some of (\"first\") Display \"prior\" Yield measure(pending,rows,Match option Some of (\"binder\") with Some msg then 1/0 None then 0 End match)",
            run("R002", "prior\n"),
            &[2, 3, 1],
        ),
        case(
            "account-fault-in-error-arm",
            "Function measure(a:Result<Text>,b:borrow mutable Array<Int>,n:Int) returns Int Return n End function rows=[4] pending=Success of (\"first\") Display \"prior\" Yield measure(pending,rows,Match result Failure of Text(-5) with Ok msg then 0 Error code then 1/(code+5) End match)",
            run("R002", "prior\n"),
            &[2, 1],
        ),
        ok(
            "account-depth-128",
            format!("{depth} Yield step(128,Some of (\"once\"))"),
            "4\n",
            &[1],
        ),
        case(
            "account-depth-129",
            format!("{depth} Display \"before\" Yield step(129,Some of (\"once\"))"),
            run("R005", "before\n"),
            &[1],
        ),
    ];
    for (ordinal, drops) in [(1, &[][..]), (2, &[1]), (3, &[2, 1])] {
        let mut fixture = case(
            &format!("account-injected-ordinal-{ordinal}"),
            constructors,
            run("R006", "begin\n"),
            drops,
        );
        fixture.0.fail = ordinal;
        fixtures.push(fixture);
    }
    fixtures
}
