//! Independent oracles for SYL-027 (SYL-GRAM-002, SYL-COMP-002, SYL-MEM-002,
//! SYL-EXEC-001, SYL-STD-004). Allocation identities follow source evaluation order.
use std::collections::BTreeMap;

use super::project_cases::{Expected, Tree};

pub type Case = (Tree, Vec<u8>);

fn case(id: &str, source: impl AsRef<str>, want: Expected, drops: &[i128]) -> Case {
    (
        Tree {
            id: id.into(),
            files: BTreeMap::from([("main.syl".into(), source.as_ref().as_bytes().into())]),
            want: [want.clone(), want],
            drops: drops.into(),
            fail: 0,
        },
        Vec::new(),
    )
}

fn ok(id: &str, source: impl AsRef<str>, stdout: impl Into<String>, drops: &[i128]) -> Case {
    case(id, source, Expected::Run("ok", stdout.into()), drops)
}

fn fault(id: &str, source: &str, code: &'static str, stdout: &str, drops: &[i128]) -> Case {
    case(id, source, Expected::Run(code, stdout.into()), drops)
}

fn reject(id: &str, source: &str, code: &'static str) -> Case {
    case(id, source, Expected::Reject("main.syl", code), &[])
}

fn library(mut value: Case, source: impl AsRef<str>) -> Case {
    value
        .0
        .files
        .insert("rules.syl".into(), source.as_ref().as_bytes().into());
    value
}

fn using_input(mut value: Case, stdin: String) -> Case {
    value.1 = stdin.into_bytes();
    value
}

fn control() -> Vec<Case> {
    let mut values = vec![
        ok(
            "control-former-fn-083",
            "Function f() returns Int If true then Return 1 End if Return 2 End function Yield f()",
            "1\n",
            &[],
        ),
        ok(
            "control-former-fn-084",
            "Function f() returns Int While true do Return 1 End while Return 2 End function Yield f()",
            "1\n",
            &[],
        ),
        ok(
            "control-once",
            "Function mark(n:Int) returns Int Display n Return n+1 End function Function f() returns Int Repeat 2 do Return mark(7) Display mark(8) End repeat Return mark(9) End function Display f() Yield 0",
            "7\n8\n0\n",
            &[],
        ),
        ok(
            "control-two-terminating-arms",
            "Function f(flag:Bool) returns Int If flag then Return 4 else Return 8 End if Display 99 Return 10 End function Display f(true) Yield f(false)",
            "4\n8\n",
            &[],
        ),
        ok(
            "control-optional-periods",
            "Function f() returns Int If true then Return 7. End if. Return 8. End function. Yield f().",
            "7\n",
            &[],
        ),
        ok(
            "control-bool-return",
            "Function f(n:Int) returns Bool If n>4 then Return true End if Return false End function Display f(5) Display f(2) Yield 0",
            "true\nfalse\n0\n",
            &[],
        ),
        ok(
            "control-record-return",
            "Record Score(n:Int,valid:Bool) Function f(n:Int) returns Score If n>0 then Return New record Score(n,true) End if Return New record Score(0,false) End function a=f(8) b=f(0) Display Field named n of a Display Field named valid of b Yield 0",
            "8\nfalse\n0\n",
            &[],
        ),
        ok(
            "control-option-int-return",
            "Function f(flag:Bool) returns Option<Int> If flag then Return Some of (9) End if Return None of Int End function Display Match option f(true) with Some v then v None then 0 End match Yield Match option f(false) with Some v then v None then 0 End match",
            "9\n0\n",
            &[],
        ),
        ok(
            "control-result-bool-return",
            "Function f(flag:Bool) returns Result<Bool> If flag then Return Success of (true) End if Return Failure of Bool(9) End function Display Match result f(true) with Ok v then v Error e then false End match Yield Match result f(false) with Ok v then 0 Error e then e End match",
            "true\n9\n",
            &[],
        ),
        ok(
            "control-repeat-resume-caller",
            "Function f() returns Int Repeat 3 do Return 4 End repeat Return 0 End function n=0 Repeat 3 do Increase n by f() End repeat Yield n",
            "12\n",
            &[],
        ),
        ok(
            "control-aggregate-resume-caller",
            "Function f(n:Int) returns Int Repeat 2 do If n is at least 3 then Return n*2 End if End repeat Return n End function a=[2,3,4] Yield Sum of f(the current element) for v in a End sum",
            "16\n",
            &[1],
        ),
        ok(
            "control-index-reservation-resume-caller",
            "Function f() returns Int If true then Return 7 End if Return 0 End function a=[1] Set a[0] to f() Yield a[0]",
            "7\n",
            &[1],
        ),
        ok(
            "control-recursion-depth-128",
            "Function f(n:Int) returns Int If n==1 then Return 1 End if Repeat 1 do Return 1+f(n-1) End repeat Return 0 End function Yield f(128)",
            "128\n",
            &[],
        ),
        fault(
            "control-recursion-depth-129",
            "Function f(n:Int) returns Int If n==1 then Return 1 End if Repeat 1 do Return 1+f(n-1) End repeat Return 0 End function Display 4 Yield f(129)",
            "R005",
            "4\n",
            &[],
        ),
        fault(
            "control-fault-prefix",
            "Function f() returns Int While true do Display 4 Return 8/0 Display 2 End while Return 3 End function Display 1 Yield f()",
            "R002",
            "1\n4\n",
            &[],
        ),
        ok(
            "control-skips-fault",
            "Function f() returns Int If true then Return 1 Display 9/0 End if Return 2 End function Yield f()",
            "1\n",
            &[],
        ),
        reject("control-root-return", "Return 2 Yield 1", "G011"),
        reject(
            "control-root-nested-return",
            "Repeat 4 do Return 2 End repeat Yield 1",
            "G011",
        ),
        reject(
            "control-root-nested-yield",
            "If true then Yield 2 End if Yield 1",
            "G011",
        ),
        reject(
            "control-function-yield",
            "Function f() returns Int While true do Yield 2 End while Return 3 End function Yield 0",
            "G011",
        ),
        reject(
            "control-missing-final",
            "Function f() returns Int If true then Return 1 else Return 2 End if End function Yield 0",
            "G006",
        ),
        reject(
            "control-final-followed-by-statement",
            "Function f() returns Int Return 1 Display 2 End function Yield 0",
            "G006",
        ),
        reject(
            "control-wrong-return-type",
            "Function f() returns Int While false do Return true End while Return 2 End function Yield 0",
            "G005",
        ),
        reject(
            "control-dead-suffix-checks-types",
            "Function f() returns Int If true then Return 1 Display false+7 End if Return 3 End function Yield 0",
            "G005",
        ),
        reject(
            "control-dead-suffix-checks-names",
            "Function f() returns Int If true then Return 1 Display missing End if Return 3 End function Yield 0",
            "G001",
        ),
        reject(
            "control-dead-suffix-checks-context",
            "Function f() returns Int If true then Return 1 Display the current index End if Return 3 End function Yield 0",
            "G001",
        ),
        reject(
            "control-branch-binder-no-escape",
            "Function f() returns Int If false then x=1 Return x End if Return x End function Yield 0",
            "G001",
        ),
        reject(
            "control-branch-compute-no-escape",
            "Function f() returns Int If false then Compute 1 End compute Return the result End if Return the result End function Yield 0",
            "G006",
        ),
        reject(
            "control-inner-traversal-needs-index",
            "Function f() returns Int a=[1] For each x at i in a do For each y in a do Return the current index End for End for Return 0 End function Yield 0",
            "G001",
        ),
    ];
    // Probe first, intermediate, last and absent hits through distinct control routes.
    for target in 0..5 {
        let hit = if (1..=3).contains(&target) {
            target
        } else {
            -1
        };
        for (name, body, drops) in [
            (
                "if-chain",
                "If target==1 then Return 1 End if If target==2 then Return 2 End if If target==3 then Return 3 End if",
                &[][..],
            ),
            (
                "if-nested",
                "If target>=1 then If target<=3 then Return target End if End if",
                &[][..],
            ),
            (
                "while",
                "n=1 While n<=3 do If n==target then Return n End if Increase n by 1 End while",
                &[][..],
            ),
            (
                "repeat",
                "n=3 Repeat 3 do If n==target then Return n End if Decrease n by 1 End repeat",
                &[][..],
            ),
            (
                "each",
                "a=[1,2,3] For each v in a do If v==target then Return v End if End for",
                &[1][..],
            ),
        ] {
            values.push(ok(&format!("control-{name}-{target}"),
                format!("Function f(target:Int) returns Int {body} Return -1 End function Yield f({target})"),
                format!("{hit}\n"), drops));
        }
    }
    values
}

pub fn ownership() -> Vec<Case> {
    let mut values = Vec::new();
    for (kind, ty, early, final_value, display, stdout, owns_payload) in [
        (
            "text",
            "Text",
            "\"é🙂\"",
            "\"fallback\"",
            "Display answer",
            "é🙂\n0\n",
            true,
        ),
        (
            "int-array",
            "Array<Int>",
            "[3,5]",
            "[0]",
            "Display answer[1]",
            "5\n0\n",
            true,
        ),
        (
            "bool-array",
            "Array<Bool>",
            "newBoolArray(2,true)",
            "[false]",
            "Display answer[1]",
            "true\n0\n",
            true,
        ),
        (
            "option-present",
            "Option<Text>",
            "Some of (\"present\")",
            "None of Text",
            "Display Match option answer with Some v then v None then \"absent\" End match",
            "present\n0\n",
            true,
        ),
        (
            "option-absent",
            "Option<Text>",
            "None of Text",
            "Some of (\"fallback\")",
            "Display Match option answer with Some v then byteLength(v) None then -1 End match",
            "-1\n0\n",
            false,
        ),
        (
            "result-success",
            "Result<Text>",
            "Success of (\"chosen\")",
            "Failure of Text(9)",
            "Display Match result answer with Ok v then v Error e then \"failure\" End match",
            "chosen\n0\n",
            true,
        ),
        (
            "result-failure",
            "Result<Text>",
            "Failure of Text(-6)",
            "Success of (\"fallback\")",
            "Display Match result answer with Ok v then byteLength(v) Error e then e End match",
            "-6\n0\n",
            false,
        ),
    ] {
        for (route, prelude, start, end, count) in [
            ("then", "", "If true then", "End if", 0),
            ("else", "", "If false then Display 99 else", "End if", 0),
            ("while", "", "While true do", "End while", 0),
            ("repeat", "", "Repeat 2 do", "End repeat", 0),
            ("each", "src=[8]", "For each v in src do", "End for", 1),
            (
                "nested-each",
                "left=[8] right=[9]",
                "For each a in left do Repeat 2 do For each b in right do",
                "End for End repeat End for",
                2,
            ),
        ] {
            let source = format!(
                "Function f() returns {ty} outer=\"outer\" {prelude} {start} inside=\"inner\" answer={early} Return answer Display \"dead\" {end} Return {final_value} End function answer=f() {display} Yield 0"
            );
            let mut drops: Vec<i128> = (1..=count + 2).rev().collect();
            if owns_payload {
                drops.push(count + 3);
            }
            values.push(ok(
                &format!("ownership-{kind}-{route}"),
                source,
                stdout,
                &drops,
            ));
        }
    }
    values.extend([
        ok("ownership-keep-remaining-branch", "Function f(flag:Bool) returns Text held=\"original\" If flag then Return held else Display held End if Return held End function Display f(true) Display f(false) Yield 0", "original\noriginal\noriginal\n0\n", &[1, 2]),
        ok("ownership-keep-implicit-else", "Function f(flag:Bool) returns Text a=\"kept\" If flag then Return a End if Return a End function Display f(true) Display f(false) Yield 0", "kept\nkept\n0\n", &[1, 2]),
        ok("ownership-keep-while-exit", "Function f(flag:Bool) returns Text a=\"kept\" While flag do Return a End while Return a End function Display f(true) Display f(false) Yield 0", "kept\nkept\n0\n", &[1, 2]),
        ok("ownership-keep-repeat-exit", "Function f(n:Int) returns Text a=\"kept\" Repeat n do Return a End repeat Return a End function Display f(1) Display f(0) Yield 0", "kept\nkept\n0\n", &[1, 2]),
        ok("ownership-keep-each-exit", "Function f(n:Int) returns Text a=\"kept\" b=newBoolArray(n,true) For each v in b do Return a End for Return a End function Display f(1) Display f(0) Yield 0", "kept\nkept\n0\n", &[2, 1, 4, 3]),
        ok("ownership-dead-move-does-not-join", "Function consume(a:Text) returns Int Return 0 End function Function f(flag:Bool) returns Text a=\"keep\" While flag do Return \"early\" unused=consume(a) End while Return a End function Display f(false) Display f(true) Yield 0", "keep\nearly\n0\n", &[1, 2, 3]),
        ok("ownership-shared-parameter", "Function f(a:borrow Array<Int>,text:borrow Text) returns Text For each v in a do Display text Return clone(text) End for Return \"empty\" End function a=[2] text=\"café\" Display f(a,text) Display text Yield a[0]", "café\ncafé\ncafé\n2\n", &[3, 2, 1]),
        ok("ownership-exclusive-parameter", "Function f(a:borrow mutable Array<Int>) returns Text If true then Set a[0] to a[0]+1 Return \"saved\" End if Return \"late\" End function a=[4] Display f(a) Set a[0] to a[0]+2 Yield a[0]", "saved\n7\n", &[2, 1]),
        ok("ownership-exclusive-reborrow-after-each", "Function f(a:borrow mutable Array<Int>) returns Int For each v in a do Return v End for Return 0 End function a=[8] Display f(a) Set a[0] to 9 Yield a[0]", "8\n9\n", &[1]),
        ok("ownership-caller-traversal-survives", "Function f(a:borrow Array<Int>) returns Int For each v in a do Return v End for Return 0 End function a=[4,5] b=[7,8] For each v in a do Display v+f(b) End for Set a[0] to 9 Yield a[0]", "11\n12\n9\n", &[2, 1]),
        ok("ownership-earlier-prepared-loan-survives", "Function f() returns Int a=[7] For each v in a do Return v End for Return 0 End function Function join(a:borrow mutable Array<Int>,n:Int) returns Int Set a[0] to n Return n End function a=[1] Display join(a,f()) Yield a[0]", "7\n7\n", &[2, 1]),
        ok("ownership-recursive-owner", "Function f(n:Int,a:Text) returns Text held=\"scratch\" If n==0 then Return a End if Repeat 1 do Return f(n-1,a) End repeat Return a End function Display f(2,\"kept\") Yield 0", "kept\n0\n", &[4, 3, 2, 1]),
        library(ok("ownership-imported-owner", "Import \"rules.syl\" as rules a=[5] Display rules::choose(a) Set a[0] to 7 Yield a[0]", "selected\n7\n", &[2, 3, 1]), "Export Function choose(a:borrow Array<Int>) returns Text other=\"scratch\" For each v in a do If v>0 then Return \"selected\" End if End for Return \"empty\" End function"),
        fault("ownership-expression-divides-by-zero", "Function keep(n:Int,text:Text) returns Text Return text End function Function f(a:borrow Array<Int>) returns Text b=[0] text=\"inner\" For each v in a do For each z in b do Display v Return keep(1/z,text) End for End for Return text End function a=[9] Display f(a) Yield 0", "R002", "9\n", &[3, 2, 1]),
        fault("ownership-expression-later-argument-fault", "Function second(t:Text,n:Int) returns Text Return t End function Function f(a:borrow Array<Int>) returns Text held=\"outer\" For each v in a do staged=\"staged\" Return second(staged,2/v) End for Return held End function a=[0] Display f(a) Yield 0", "R002", "", &[3, 2, 1]),
        fault("ownership-expression-array-partial-fault", "Function f() returns Array<Int> a=[0] For each v in a do Return [7,9/v] End for Return [0] End function a=f() Yield a[0]", "R002", "", &[2, 1]),
        reject("ownership-return-borrowed-text", "Function f(a:borrow Text) returns Text If true then Return a End if Return \"final\" End function Yield 0", "G017"),
        reject("ownership-return-borrowed-array", "Function f(a:borrow Array<Int>) returns Array<Int> If true then Return a End if Return [0] End function Yield 0", "G017"),
        reject("ownership-return-exclusive-array", "Function f(a:borrow mutable Array<Bool>) returns Array<Bool> Repeat 1 do Return a End repeat Return [false] End function Yield 0", "G017"),
        reject("ownership-return-own-active-source", "Function f() returns Array<Int> a=[1] For each v in a do Return a End for Return [0] End function Yield 0", "G017"),
        reject("ownership-return-own-outer-active-source", "Function f() returns Array<Int> a=[1] b=[2] For each u in a do For each v in b do Return a End for End for Return [0] End function Yield 0", "G017"),
        reject("ownership-return-previously-moved", "Function f() returns Text a=\"first\" b=a If true then Return a End if Return b End function Yield 0", "G015"),
        reject("ownership-dead-read-after-move", "Function f() returns Text a=\"first\" If true then Return a Display a End if Return \"final\" End function Yield 0", "G015"),
        reject("ownership-dead-return-twice", "Function f() returns Text a=\"first\" If true then Return a Return a End if Return \"final\" End function Yield 0", "G015"),
        reject("ownership-dead-branch-join-remains-conservative", "Function f(flag:Bool) returns Text a=\"first\" If flag then Return a else Return \"other\" End if Return a End function Yield 0", "G015"),
    ]);
    let mut allocation_fault = fault(
        "ownership-return-allocation-failure",
        "Function f(a:borrow Array<Int>) returns Text text=\"local\" For each v in a do Return \"result\" End for Return text End function a=[9] Display f(a) Yield 0",
        "R006",
        "",
        &[2, 1],
    );
    allocation_fault.0.fail = 3;
    values.push(allocation_fault);
    values
}

fn composition() -> Vec<Case> {
    let mut values = Vec::new();
    let finance = "Function discount(amount:Int) returns Int If amount is less than 500 then Return 0 End if Compute amount*10/100 End compute Return the result End function";
    values.push(ok(
        "composition-founder-discount",
        format!("{finance} Display discount(1000) Display discount(300) Yield 0"),
        "100\n0\n0\n",
        &[],
    ));
    for (index, amount) in [0, 499, 500, 731, 1000].into_iter().enumerate() {
        let expected = if amount < 500 { 0 } else { amount / 10 };
        values.push(ok(
            &format!("composition-finance-{index}"),
            format!("{finance} Yield discount({amount})"),
            format!("{expected}\n"),
            &[],
        ));
    }

    let validate = "Function validate() returns Result<Int> score=0 Read score If score is less than 0 or score is greater than 100 then Return Failure of Int(9) End if Return Success of (score) End function";
    let classify = "Record Mark(points:Int,passed:Bool) Function classify(score:Int) returns Mark If score is less than 40 then Return New record Mark(score,false) End if Return New record Mark(score,true) End function";
    for (index, input) in [-1, 0, 39, 40, 101].into_iter().enumerate() {
        let stdout = match input {
            -1 | 101 => "9\n0\n".into(),
            _ => format!("{input}\n{}\n0\n", input >= 40),
        };
        values.push(using_input(
            ok(&format!("composition-student-{index}"), format!("{classify} {validate} code=Match result validate() with Ok score then score Error problem then -problem End match If code<0 then Display -code else mark=classify(code) Display Field named points of mark Display Field named passed of mark End if Yield 0"), stdout, &[]),
            format!("{input}\n"),
        ));
    }

    let locate = "Function locate(hay:borrow Text,needle:borrow Text) returns Int pos=textIndexOf(hay,needle) Compute Match option pos with Some i then i None then -1 End match End compute If the result is at least 0 then Return the result End if Return -1 End function";
    for (index, (hay, needle, position)) in [
        ("é東", "東", 1),
        ("a🙂🙂b", "🙂b", 2),
        ("e\u{301}é", "é", 2),
        ("नमस्ते", "ते", 4),
        ("café", "x", -1),
    ]
    .into_iter()
    .enumerate()
    {
        values.push(ok(
            &format!("composition-unicode-{index}"),
            format!("{locate} hay=\"{hay}\" needle=\"{needle}\" Yield locate(hay,needle)"),
            format!("{position}\n"),
            &[2, 1],
        ));
    }

    let summarize = "Export Function packed(a:borrow Array<Int>,cut:Int) returns Array<Int> selected=Collect of the current element+the current index for v at p in a where the current element is at least cut End collect For each x in selected do If the current element is greater than cut then Return cloneValues(selected) End if End for Return selected End function Function cloneValues(a:borrow Array<Int>) returns Array<Int> Return Collect of the current element for v in a End collect End function";
    for (index, cut) in [0, 2, 3, 4, 8].into_iter().enumerate() {
        let selected: Vec<_> = [1, 3, 2, 5]
            .into_iter()
            .enumerate()
            .filter(|&(_, v)| v >= cut)
            .map(|(i, v)| v + i as i32)
            .collect();
        let total: i32 = selected.iter().sum();
        let drops: &[i128] = if selected.iter().any(|&v| v > cut) {
            &[2, 3, 1]
        } else {
            &[2, 1]
        };
        values.push(library(ok(&format!("composition-module-collect-{index}"),
            format!("Import \"rules.syl\" as rules a=[1,3,2,5] b=rules::packed(a,{cut}) Display Count elements for v in b where the current element is at least {cut} End count Yield Sum of the current element for v in b End sum"),
            format!("{}\n{total}\n", selected.len()), drops), summarize));
    }

    let factorial = "Function fact(n:Int) returns Int If n is at most 1 then Return 1 End if Compute fact(n-1) End compute Repeat 1 do Return n*the result End repeat Return 0 End function";
    for n in 0..5 {
        let expected: i32 = (1..=n).product();
        values.push(ok(
            &format!("composition-factorial-{n}"),
            format!("{factorial} Yield fact({n})"),
            format!("{expected}\n"),
            &[],
        ));
    }

    let search = "Function choose<T>(take:Bool,a:T,b:T) returns T If take then Return a End if Return b End function Function find(a:borrow Array<Int>,needle:Int) returns Option<Int> For each v at p in a do Compute the current element is equal to needle End compute If the result then Return Some of (the current index) End if End for Return None of Int End function";
    for (index, needle) in [6, -1, 7, 9, 2].into_iter().enumerate() {
        let found = [6, -1, 6, 7, 9]
            .iter()
            .position(|&v| v == needle)
            .map_or(-9, |i| i as i32);
        values.push(ok(&format!("composition-search-generic-{index}"),
            format!("{search} a=[6,-1,6,7,9] p=find(a,{needle}) position=Match option p with Some i then i None then -9 End match Display choose(false,true,false) Yield choose(position>=0,position,-9)"),
            format!("false\n{found}\n"), &[1]));
    }
    values
}

/// Each pair compares structured early return with an explicit accumulator,
/// plus an independent host-side result computed from the generated inputs.
pub fn differential() -> Vec<(Case, Case)> {
    let mut state = 0x27A4_56E1u32;
    let mut draw = |max: i32| {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        ((state >> 16) as i32) % max
    };
    (0..64).map(|index| {
        let a = draw(23) - 11;
        let b = draw(23) - 11;
        let c = draw(23) - 11;
        let threshold = draw(23) - 11;
        let width = draw(9);
        let data = [a,b,c];
        let (early, explicit, result, drops) = match index % 4 {
            0 => {
                let result = data.iter().enumerate().find(|&(i, v)| v+i as i32 >= threshold)
                    .map_or(-1, |(i, _)| i as i32);
                let root = format!("values=[{a},{b},{c}] Yield find(values,{threshold})");
                (
                    format!("Function find(values:borrow Array<Int>,cut:Int) returns Int For each v at i in values do If the current element+the current index is at least cut then Return the current index End if End for Return -1 End function {root}"),
                    format!("Function find(values:borrow Array<Int>,cut:Int) returns Int matchIndex=-1 n=0 While n<length(values) and matchIndex<0 do If values[n]+n>=cut then Set matchIndex to n End if Set n to n+1 End while Return matchIndex End function {root}"),
                    result,
                    &[1][..],
                )
            }
            1 => {
                let position = (0..width).find(|&i| a+i*b >= threshold);
                let result = position.map_or(c, |i| a+i*b);
                let root = format!("Yield search({width},{a},{b},{threshold},{c})");
                (
                    format!("Function search(limit:Int,first:Int,step:Int,cut:Int,fallback:Int) returns Int n=0 Repeat limit do Compute first+n*step End compute If the result is at least cut then Return the result End if Increase n by 1 End repeat Return fallback End function {root}"),
                    format!("Function search(limit:Int,first:Int,step:Int,cut:Int,fallback:Int) returns Int n=0 output=fallback found=false While n<limit and not found do value=first+n*step If value>=cut then Set output to value Set found to true End if Set n to n+1 End while Return output End function {root}"),
                    result,
                    &[][..],
                )
            }
            2 => {
                let result = b + (1..=width).map(|n| a*n).sum::<i32>();
                let root = format!("Yield add({width},{a},{b})");
                (
                    format!("Function add(n:Int,step:Int,start:Int) returns Int If n==0 then Return start End if While n>0 do Return n*step+add(n-1,step,start) End while Return 0 End function {root}"),
                    format!("Function add(n:Int,step:Int,start:Int) returns Int total=start ForDummy=1 While n>=ForDummy do Set total to total+n*step Set n to n-1 End while Return total End function {root}"),
                    result,
                    &[][..],
                )
            }
            _ => {
                let result = data.iter().find(|&&v| v <= threshold).copied().unwrap_or(width);
                let root = format!("values=[{a},{b},{c}] Yield seek(values,{threshold},{width})");
                (
                    format!("Function seek(values:borrow Array<Int>,cut:Int,fallback:Int) returns Int For each v in values do Repeat 1 do If the current element is at most cut then Return the current element End if End repeat End for Return fallback End function {root}"),
                    format!("Function seek(values:borrow Array<Int>,cut:Int,fallback:Int) returns Int selected=fallback found=false For each v in values do If not found and v<=cut then Set found to true Set selected to v End if End for Return selected End function {root}"),
                    result,
                    &[1][..],
                )
            }
        };
        let id = format!("seed-{index:02}");
        let out = format!("{result}\n");
        (ok(&id, early, out.clone(), drops), ok(&format!("{id}-explicit"), explicit, out, drops))
    }).collect()
}

pub fn cases() -> Vec<Case> {
    control()
        .into_iter()
        .chain(ownership())
        .chain(composition())
        .chain(
            differential()
                .into_iter()
                .flat_map(|(early, explicit)| [early, explicit]),
        )
        .collect()
}
