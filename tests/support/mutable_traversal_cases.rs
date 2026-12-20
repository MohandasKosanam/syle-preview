//! Independent source and result oracles for SYL-028A.
//! SYL-GRAM-002, SYL-GRAM-003, SYL-COMP-002, SYL-MEM-002, SYL-EXEC-001, SYL-STD-004.
use std::{collections::BTreeMap, fmt::Write as _};

use super::project_cases::{Expected, Tree};

type Case = (Tree, Vec<u8>);

fn case(id: impl Into<String>, source: impl AsRef<str>, want: Expected, drops: &[i128]) -> Case {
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

fn ok(
    id: impl Into<String>,
    source: impl AsRef<str>,
    stdout: impl Into<String>,
    drops: &[i128],
) -> Case {
    case(id, source, Expected::Run("ok", stdout.into()), drops)
}

fn fault(id: &str, source: &str, code: &'static str, stdout: &str, drops: &[i128]) -> Case {
    case(id, source, Expected::Run(code, stdout.into()), drops)
}

fn reject(id: impl Into<String>, source: impl AsRef<str>, code: &'static str) -> Case {
    case(id, source, Expected::Reject("main.syl", code), &[])
}

const FOUNDER: &str = "values=[10,20,30,40] For each mutable value in values do Set value to value*2 End for Yield Sum of value for value in values End sum";

fn focused() -> Vec<Case> {
    let mut cases = vec![
        ok("focus-founder", FOUNDER, "200\n", &[1]),
        ok(
            "focus-empty",
            "a=newIntArray(0,9) For each mutable x in a do Set x to 1/0 End for Yield length(a)",
            "0\n",
            &[1],
        ),
        ok(
            "focus-max",
            "a=newIntArray(4096,2) For each mutable x at idx in a do Increase x by idx End for Display a[0] Display a[4095] Yield Sum of v for v in a End sum",
            "2\n4097\n8394752\n",
            &[1],
        ),
        ok(
            "focus-ordinary-name",
            "a=[2,4] For each mutable in a do Increase mutable by 1 Display mutable End for Yield a[0]+a[1]",
            "3\n5\n6\n",
            &[1],
        ),
        ok(
            "focus-ordinary-indexed-name",
            "a=[2,4] For each mutable at idx in a do Increase mutable by idx Display mutable End for Yield a[0]+a[1]",
            "2\n5\n6\n",
            &[1],
        ),
        ok(
            "focus-modifier-binder-name",
            "a=[2,4] For each mutable mutable at idx in a do Increase mutable by idx End for Yield a[0]+a[1]",
            "7\n",
            &[1],
        ),
        ok(
            "focus-index-is-copy",
            "a=[2,4,8] For each mutable x at idx in a do Set idx to 123 Increase x by the current index End for Display a[0] Display a[1] Yield a[2]",
            "125\n127\n131\n",
            &[1],
        ),
        ok(
            "focus-context-after-write",
            "a=[1,3] For each mutable x at idx in a do Set x to the current element + the current index Display the current element End for Yield a[1]",
            "1\n4\n4\n",
            &[1],
        ),
        ok(
            "focus-independent-nested",
            "a=[1,2] b=[3,4] For each mutable x in a do For each mutable y in b do Increase x by y Increase y by 1 End for End for Display a[0] Display a[1] Display b[0] Yield b[1]",
            "8\n11\n5\n6\n",
            &[2, 1],
        ),
        ok(
            "focus-outer-read-with-reservation",
            "a=[1,2] b=[3] For each mutable x in a do Set b[0] to b[0]+x End for Yield b[0]",
            "6\n",
            &[2, 1],
        ),
        ok(
            "focus-outer-write-after-expression-traversal",
            "a=[1,2] b=[3,4] For each mutable x in a do Set x to Sum of y+x for y in b End sum End for Yield a[0]+a[1]",
            "20\n",
            &[2, 1],
        ),
        ok(
            "focus-evaluate-once",
            "Function next(n:Int) returns Int Display n Return n+1 End function a=[2,5,8] For each mutable x in a do Set x to next(x) End for Yield a[0]+a[1]+a[2]",
            "2\n5\n8\n18\n",
            &[1],
        ),
        ok(
            "focus-copy-survives",
            "a=[2,5] saved=0 For each mutable x in a do Set saved to x Increase x by 100 End for Display saved Yield a[1]",
            "5\n105\n",
            &[1],
        ),
        ok(
            "focus-period",
            "a=[2,5]. For each mutable x in a do Increase x by 1. End for. Yield a[0]+a[1].",
            "9\n",
            &[1],
        ),
        ok(
            "focus-exclusive-bool",
            "Function flip(a:borrow mutable Array<Bool>) returns Int For each mutable x in a do Set x to not x End for Return length(a) End function a=[true,false] Display flip(a) Display a[0] Display a[1] Yield 0",
            "2\nfalse\ntrue\n0\n",
            &[1],
        ),
    ];
    let mut input = ok(
        "focus-input",
        "a=[2,5] For each mutable x in a do Read x Display x End for Yield a[0]+a[1]",
        "-3\n11\n8\n",
        &[1],
    );
    input.1 = b" -3\r\n+11\n".into();
    cases.push(input);
    let mut module = ok(
        "focus-cross-module",
        "Import \"rules.syl\" as rules a=[3,4] Display rules::adjust(a) Yield a[1]",
        "17\n10\n",
        &[1],
    );
    module.0.files.insert("rules.syl".into(), b"Export Function adjust(a:borrow mutable Array<Int>) returns Int For each mutable x at idx in a do Set x to x*2+idx+1 End for Return a[0]+a[1] End function".to_vec());
    cases.push(module);
    for (name, initial) in [("negative", -4), ("zero", 0), ("positive", 7)] {
        for size in [1, 2, 8, 31] {
            for (operation, body, scale, offset) in [
                ("add", "Increase x by idx", 1, 1),
                ("scale", "Set x to the current element*2-idx", 2, -1),
            ] {
                let source = format!(
                    "a=newIntArray({size},{initial}) For each mutable x at idx in a do {body} End for Display a[0] Display a[{size}-1] Yield Sum of v for v in a End sum"
                );
                let value = |i| initial * scale + i * offset;
                let total: i32 = (0..size).map(value).sum();
                let output = format!("{}\n{}\n{total}\n", value(0), value(size - 1));
                cases.push(ok(
                    format!("focus-int-{name}-{size}-{operation}"),
                    source,
                    output,
                    &[1],
                ));
            }
        }
    }
    for initial in [false, true] {
        for size in [0, 1, 5] {
            for (operation, body, count) in [
                (
                    "toggle",
                    "Set x to not the current element",
                    if initial { 0 } else { size },
                ),
                ("alternate", "Set x to idx%2==0", (size + 1) / 2),
                ("clear", "Set x to false", 0),
            ] {
                let source = format!(
                    "a=newBoolArray({size},{initial}) For each mutable x at idx in a do {body} End for Yield Count elements for v in a where v End count"
                );
                cases.push(ok(
                    format!("focus-bool-{initial}-{size}-{operation}"),
                    source,
                    format!("{count}\n"),
                    &[1],
                ));
            }
        }
    }
    cases
}

fn conflicts() -> Vec<Case> {
    let mut cases = Vec::new();
    let declarations = "Function peek(v:borrow Array<Int>) returns Int Return length(v) End function Function poke(v:borrow mutable Array<Int>) returns Int Return 0 End function Function take(v:Array<Int>) returns Int Return 0 End function";
    for (name, action, code) in [
        ("indexed-read", "Display a[0]", "G017"),
        ("indexed-set", "Set a[0] to 42", "G017"),
        ("length", "Display length(a)", "G017"),
        ("move", "moved=a", "G017"),
        ("owned-argument", "Display take(a)", "G017"),
        ("shared-argument", "Display peek(a)", "G017"),
        ("exclusive-argument", "Display poke(a)", "G017"),
        (
            "ordinary-traversal",
            "For each y in a do Display y End for",
            "G017",
        ),
        (
            "mutable-traversal",
            "For each mutable y in a do Display y End for",
            "G017",
        ),
        ("sum", "Display Sum of y for y in a End sum", "G017"),
        ("reassign", "Set a to [42]", "G017"),
    ] {
        for (route, statement) in [
            ("direct", action.to_owned()),
            ("dormant-if", format!("If false then {action} End if")),
            ("after-exit", format!("Exit loop {action}")),
            ("after-continue", format!("Continue loop {action}")),
        ] {
            let source = format!(
                "{declarations} a=[1,2] For each mutable x in a do {statement} End for Yield 0"
            );
            cases.push(reject(format!("conflict-{name}-{route}"), source, code));
        }
    }
    cases.extend([
        reject("conflict-shared-int-source", "Function f(a:borrow Array<Int>) returns Int For each mutable x in a do Set x to 42 End for Return 0 End function Yield 0", "G017"),
        reject("conflict-shared-bool-source", "Function f(a:borrow Array<Bool>) returns Int For each mutable x in a do Set x to true End for Return 0 End function Yield 0", "G017"),
        reject("conflict-shared-traversal-outer", "a=[1] For each old in a do For each mutable x in a do Display old+x End for End for Yield 0", "G017"),
        reject("conflict-escaped-element-name", "a=[1] For each mutable x in a do Increase x by 1 End for Yield x", "G001"),
        reject("conflict-escaped-current-element", "a=[1] For each mutable x in a do Increase x by 1 End for Yield the current element", "G001"),
        reject("conflict-bool-input", "a=[true] For each mutable x in a do Read x End for Yield 0", "G005"),
        reject("conflict-bool-write-int", "a=[true] For each mutable x in a do Set x to 1 End for Yield 0", "G005"),
        reject("conflict-int-write-bool", "a=[1] For each mutable x in a do Set x to false End for Yield 0", "G005"),
    ]);
    cases
}

fn cleanup() -> Vec<Case> {
    let mut cases = Vec::new();
    for (transfer, word) in [("exit", "Exit loop"), ("continue", "Continue loop")] {
        for (kind, local) in [
            ("text", "held=\"temporary\""),
            ("int-array", "held=[3,5]"),
            ("bool-array", "held=[true,false]"),
            ("option", "held=Some of (\"present\")"),
            ("result", "held=Success of (\"success\")"),
            ("rebound", "held=\"temporary\" relocated=held"),
        ] {
            for hit in 0..=3 {
                let visited = if transfer == "exit" && hit < 3 {
                    hit + 1
                } else {
                    3
                };
                let mut drops: Vec<_> = (2..2 + visited).collect();
                drops.push(1);
                let mut output = String::new();
                for i in 0..visited {
                    if i != hit {
                        writeln!(output, "{i}").unwrap();
                    }
                }
                writeln!(output, "{}", 30 + visited).unwrap();
                let source = format!(
                    "a=[5,10,15] For each mutable x at idx in a do {local} Increase x by 1 If idx=={hit} then {word} Display 1/0 End if Display idx End for Yield a[0]+a[1]+a[2]"
                );
                cases.push(ok(
                    format!("cleanup-{transfer}-{kind}-{hit}"),
                    source,
                    output,
                    &drops,
                ));
            }
        }
    }
    cases.extend([
        ok("cleanup-exclusive-exit", "Function f(a:borrow mutable Array<Int>) returns Int For each mutable x in a do held=\"inner\" Increase x by 1 Exit loop End for Set a[1] to 9 Return a[1] End function a=[4,7,8] Display f(a) Yield a[0]", "9\n5\n", &[2,1]),
        ok("cleanup-exclusive-continue", "Function f(a:borrow mutable Array<Int>) returns Int For each mutable x in a do held=\"inner\" Increase x by 1 Continue loop End for Set a[1] to 9 Return a[1] End function a=[4,7,8] Display f(a) Yield a[0]", "9\n5\n", &[2,3,4,1]),
        ok("cleanup-nested-scopes", "a=[1,2] For each mutable x in a do held=\"outer\" If true then inner=[8] Increase x by 1 Continue loop End if End for Yield a[0]+a[1]", "5\n", &[3,2,5,4,1]),
        ok("cleanup-nested-transfers", "a=[1,2] b=[3,4] For each mutable x in a do For each mutable y in b do other=\"inner\" Increase x by y Exit loop End for Continue loop End for Yield a[0]+a[1]", "9\n", &[3,4,2,1]),
        ok("cleanup-return-int", "Function f(a:borrow mutable Array<Int>) returns Int For each mutable x in a do inner=\"text\" Increase x by 1 Return x End for Return 0 End function a=[4] Display f(a) Yield a[0]", "5\n5\n", &[2,1]),
        ok("cleanup-return-owned", "Function f(a:borrow mutable Array<Int>) returns Text kept=\"chosen\" For each mutable x in a do inner=Some of (\"other\") Increase x by 1 Return kept End for Return kept End function a=[4] Display f(a) Yield a[0]", "chosen\n5\n", &[3,2,1]),
        ok("cleanup-return-tagged", "Function f(a:borrow mutable Array<Int>) returns Option<Text> For each mutable x in a do inner=[1] Increase x by 3 Return Some of (\"chosen\") End for Return None of Text End function a=[4] result=f(a) Display Match option result with Some word then word None then \"none\" End match Yield a[0]", "chosen\n7\n", &[2,3,1]),
        ok("cleanup-return-nested", "Function f() returns Int a=[4] b=[5] For each mutable x in a do For each mutable y in b do inner=\"held\" Increase x by y Return x End for End for Return 0 End function Yield f()", "9\n", &[3,2,1]),
        ok("cleanup-recursive", "Function f(n:Int) returns Int If n==0 then Return 0 End if a=[n] For each mutable x in a do Increase x by f(n-1) Return x End for Return 0 End function Yield f(4)", "10\n", &[4,3,2,1]),
        fault("cleanup-overflow", "a=[1,2] For each mutable x in a do local=\"held\" Display x Set x to x*1073741824*1073741824*8 End for Yield 0", "R001", "1\n", &[2,1]),
        fault("cleanup-exclusive-fault", "Function f(a:borrow mutable Array<Int>) returns Int For each mutable x at idx in a do local=\"held\" If idx==0 then Continue loop End if Display x Set x to x/(idx-1) End for Return 0 End function a=[5,7] Yield f(a)", "R002", "7\n", &[2,3,1]),
        fault("cleanup-input-fault", "a=[4] For each mutable x in a do local=\"held\" Display x Read x End for Yield a[0]", "R003", "4\n", &[2,1]),
    ]);
    let mut failure = fault(
        "cleanup-allocation-fault",
        "a=[5,7] For each mutable x in a do held=\"inner\" Display x Continue loop End for Yield 0",
        "R006",
        "5\n",
        &[2, 1],
    );
    failure.0.fail = 3;
    cases.push(failure);
    cases
}

pub fn differential() -> Vec<(Case, Case)> {
    let mut state = 0x028a_2027_u32;
    let mut pick = |bound| {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        i32::try_from((state >> 16) % bound).unwrap()
    };
    let mut pairs = Vec::new();
    for seed in 0..64 {
        let size = pick(14);
        let initial = pick(33) - 16;
        let stop = pick(16);
        let skip = pick(4) + 2;
        let factor = pick(5) + 1;
        let boolean = seed % 2 == 0;
        let start = if boolean {
            format!("a=newBoolArray({size},{})", initial % 2 == 0)
        } else {
            format!("a=newIntArray({size},{initial})")
        };
        let expression = if boolean {
            format!("not x or idx%{factor}==0")
        } else {
            format!("x*{factor}+idx")
        };
        let mutable = format!(
            "{start} For each mutable x at idx in a do If idx=={stop} then Exit loop End if If idx%{skip}==1 then Continue loop End if Set x to {expression} End for"
        );
        // The reference uses a conventional counter and an explicit guarded
        // indexed assignment. Rust computes the complete expected observation.
        let indexed = format!(
            "{start} idx=0 While idx<{size} do If idx<{stop} and idx%{skip}!=1 then x=a[idx] Set a[idx] to {expression} End if Increase idx by 1 End while"
        );
        let finish = "probe=0 While probe<length(a) do Display a[probe] Increase probe by 1 End while Yield length(a)";
        let mut output = String::new();
        let changed = |i| i < stop && i % skip != 1;
        for i in 0..size {
            if boolean {
                let old = initial % 2 == 0;
                let value = if changed(i) {
                    !old || i % factor == 0
                } else {
                    old
                };
                writeln!(output, "{value}").unwrap();
            } else {
                let value = if changed(i) {
                    initial * factor + i
                } else {
                    initial
                };
                writeln!(output, "{value}").unwrap();
            }
        }
        writeln!(output, "{size}").unwrap();
        pairs.push((
            ok(
                format!("seed-{seed:02}"),
                format!("{mutable} {finish}"),
                output.clone(),
                &[1],
            ),
            ok(
                format!("seed-{seed:02}-indexed"),
                format!("{indexed} {finish}"),
                output,
                &[1],
            ),
        ));
    }
    pairs
}

pub fn accounted() -> Vec<Case> {
    let mut cases = cleanup();
    cases.extend(focused().into_iter().filter(|(tree, _)| {
        matches!(
            tree.id.as_str(),
            "focus-founder"
                | "focus-empty"
                | "focus-max"
                | "focus-index-is-copy"
                | "focus-independent-nested"
                | "focus-outer-read-with-reservation"
                | "focus-input"
                | "focus-cross-module"
                | "focus-exclusive-bool"
        )
    }));
    cases
}

pub fn cases() -> Vec<Case> {
    let mut cases = focused();
    cases.extend(conflicts());
    cases.extend(cleanup());
    cases.extend(
        differential()
            .into_iter()
            .flat_map(|(left, right)| [left, right]),
    );
    cases
}
