//! SYL-GRAM-002, SYL-GRAM-003, SYL-GRAM-004, SYL-COMP-002, SYL-MEM-002.
use std::collections::BTreeMap;

use super::project_cases::{Expected, Tree};

type Case = (Tree, Vec<u8>);

const DEFINITION: &str = "Define expression squared version 1 \"the square of {value}\" using square(value) End expression ";
const USE: &str = "Use expression squared version 1 ";
const SQUARE: &str = "Function square(value:Int) returns Int Return value*value End function ";
const PAIR: &str = "Define expression pair version 1 \"the paired total of {left} with {right}\" using combine(left,right) End expression Use expression pair version 1 ";
const COMBINE: &str =
    "Function combine(left:Int,right:Int) returns Int Return left*10+right End function ";
const NOTE: &str = "Function note(value:Int) returns Int Display value Return value End function ";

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
    output: impl Into<String>,
    drops: &[i128],
) -> Case {
    case(id, source, Expected::Run("ok", output.into()), drops)
}

fn reject(id: &str, source: impl AsRef<str>, code: &'static str) -> Case {
    case(id, source, Expected::Reject("main.syl", code), &[])
}

fn module(mut candidate: Case, name: &str, source: &str) -> Case {
    candidate
        .0
        .files
        .insert(name.into(), source.as_bytes().into());
    candidate
}

pub fn differential() -> Vec<(Case, Case)> {
    let mut state = 847_321_053u32;
    (0..32)
        .map(|i| {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let left = i64::from((state >> 16) % 61) - 30;
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let right = i64::from((state >> 16) % 61) - 30;
            let output = format!("{left}\n{right}\n{}\n", left * 10 + right);
            let prefix = format!("{COMBINE}{NOTE}");
            (
                ok(
                    format!("seed-{i:02}"),
                    format!(
                        "{PAIR}{prefix}Yield the paired total of note({left}) with note({right})"
                    ),
                    &output,
                    &[],
                ),
                ok(
                    format!("seed-{i:02}-call"),
                    format!("{prefix}Yield combine(note({left}),note({right}))"),
                    output,
                    &[],
                ),
            )
        })
        .collect()
}

pub fn cases() -> Vec<Case> {
    let mut cases = vec![
        ok(
            "focus-founder",
            format!("{DEFINITION}{USE}{SQUARE}Yield the square of 12"),
            "144\n",
            &[],
        ),
        ok(
            "focus-precedence",
            format!(
                "{DEFINITION}{USE}{SQUARE} Display the square of 3 + 1 Yield the square of (3 + 1)"
            ),
            "10\n16\n",
            &[],
        ),
        ok(
            "focus-nested",
            format!("{DEFINITION}{USE}{SQUARE}Yield the square of the square of -2"),
            "16\n",
            &[],
        ),
        ok(
            "focus-fixed-in-other-layout",
            format!("{DEFINITION}{USE}{SQUARE}Yield the\r\n square\t of (3+2)"),
            "25\n",
            &[],
        ),
        ok(
            "focus-core-comparison",
            format!(
                "{DEFINITION}{USE}{SQUARE}the=4 Yield if the is greater than 3 then the square of the else 0"
            ),
            "16\n",
            &[],
        ),
        ok(
            "focus-names",
            "Define=1 expression=2 Use=3 version=4 using=5 Yield Define+expression+Use+version+using",
            "15\n",
            &[],
        ),
        ok(
            "focus-assignment-boundary",
            format!("{DEFINITION}{USE}{SQUARE}the=5 Display the square=6 of=7 Yield square+of"),
            "5\n13\n",
            &[],
        ),
        ok(
            "focus-unselected",
            format!("{DEFINITION}{SQUARE}the=7 Yield the"),
            "7\n",
            &[],
        ),
        ok(
            "focus-inactive-overlap",
            format!(
                "{DEFINITION}Define expression other version 1 \"the square of {{x}}\" using square(x) End expression {USE}{SQUARE}Yield the square of 4"
            ),
            "16\n",
            &[],
        ),
        ok(
            "focus-inactive-other-version",
            format!(
                "{DEFINITION}Define expression squared version 2 \"the square of {{x}}\" using twice(x) End expression Use expression squared version 2 {SQUARE}Function twice(x:Int) returns Int Return 2*x End function Yield the square of 4"
            ),
            "8\n",
            &[],
        ),
        ok(
            "focus-target-generic",
            "Define expression generic version 1 \"the same value of {x}\" using identity(x) End expression Use expression generic version 1 Function identity<T>(x:T) returns T Return x End function Display the same value of true Yield the same value of 7",
            "true\n7\n",
            &[],
        ),
        ok(
            "focus-root-and-functions",
            format!(
                "{DEFINITION}{USE}{SQUARE} Function fourth(x:Int) returns Int Return the square of (the square of x) End function Yield fourth(3)"
            ),
            "81\n",
            &[],
        ),
        ok(
            "focus-mutable-place",
            format!(
                "{DEFINITION}{USE}{SQUARE}values=[2,3,4] For each mutable value in values do Set value to the square of the current element End for Yield Sum of v for v in values End sum"
            ),
            "29\n",
            &[1],
        ),
        ok(
            "focus-ordinary-context",
            format!(
                "{DEFINITION}{USE}{SQUARE}Compute 4 End compute Yield the square of the result"
            ),
            "16\n",
            &[],
        ),
        ok(
            "focus-intrinsic-literal-pool",
            "Define expression bytes version 1 \"the byte count of {x}\" using byteLength(x) End expression Use expression bytes version 1 text=\"é\" Display \"hello\" Yield the byte count of text",
            "hello\n2\n",
            &[1],
        ),
        ok(
            "focus-own-once",
            "Define expression ownership version 1 \"the consumed text of {x}\" using consume(x) End expression Use expression ownership version 1 Function consume(x:Text) returns Int Return byteLength(x) End function text=\"owned\" Yield the consumed text of text",
            "5\n",
            &[1],
        ),
        ok(
            "focus-exclusive",
            "Define expression update version 1 \"the revised array of {x} with {y}\" using change(x,y) End expression Use expression update version 1 Function change(x:borrow mutable Array<Int>,y:borrow Array<Int>) returns Int Set x[0] to x[0]+y[0] Return x[0] End function a=[5] b=[4] Display the revised array of a with b Yield a[0]",
            "9\n9\n",
            &[2, 1],
        ),
        case(
            "fault-first-operand",
            format!("{PAIR}{COMBINE}{NOTE}Display 7 Yield the paired total of (1/0) with note(2)"),
            Expected::Run("R002", "7\n".into()),
            &[],
        ),
        reject(
            "reject-inactive",
            format!("{DEFINITION}{SQUARE}Yield the square of 12"),
            "G006",
        ),
        reject(
            "reject-no-definition",
            "Use expression missing version 1 Yield 0",
            "G019",
        ),
        reject(
            "reject-unknown-version",
            format!("{DEFINITION}Use expression squared version 2 {SQUARE}Yield 0"),
            "G019",
        ),
        reject(
            "reject-zero-version",
            "Use expression missing version 0 Yield 0",
            "G018",
        ),
        reject(
            "reject-too-large-version",
            "Use expression missing version 65536 Yield 0",
            "G018",
        ),
        reject(
            "reject-duplicate-definition",
            format!("{DEFINITION}{DEFINITION}{SQUARE}Yield 0"),
            "G009",
        ),
        reject(
            "reject-duplicate-activation",
            format!("{DEFINITION}{USE}{USE}{SQUARE}Yield 0"),
            "G009",
        ),
        reject(
            "reject-active-equal",
            format!(
                "{DEFINITION}Define expression other version 1 \"the square of {{x}}\" using square(x) End expression {USE}Use expression other version 1 {SQUARE}Yield 0"
            ),
            "G003",
        ),
        reject(
            "reject-active-prefix",
            format!(
                "{DEFINITION}Define expression other version 1 \"the square of values {{x}}\" using square(x) End expression {USE}Use expression other version 1 {SQUARE}Yield 0"
            ),
            "G003",
        ),
        reject(
            "reject-two-versions",
            format!(
                "{DEFINITION}Define expression squared version 2 \"the new square of {{x}}\" using square(x) End expression {USE}Use expression squared version 2 {SQUARE}Yield 0"
            ),
            "G003",
        ),
        reject(
            "reject-core",
            "Define expression core version 1 \"the current element {x}\" using square(x) End expression Yield 0",
            "G003",
        ),
        reject(
            "reject-infix",
            "Define expression core version 1 \"the is greater than {x}\" using square(x) End expression Yield 0",
            "G003",
        ),
        reject(
            "reject-bad-mapping",
            "Define expression p version 1 \"the number of {x} with {y}\" using combine(y,x) End expression Yield 0",
            "G018",
        ),
        reject(
            "reject-repeated-hole",
            "Define expression p version 1 \"the number of {x} with {x}\" using combine(x,x) End expression Yield 0",
            "G018",
        ),
        reject(
            "reject-adjacent-holes",
            "Define expression p version 1 \"the number of {x} {y}\" using combine(x,y) End expression Yield 0",
            "G018",
        ),
        reject(
            "reject-literal-spacing",
            "Define expression p version 1 \"the  number of {x}\" using square(x) End expression Yield 0",
            "G018",
        ),
        reject(
            "reject-target-arity",
            "Define expression p version 1 \"the number of {x}\" using concat(x) End expression Yield 0",
            "G018",
        ),
        reject(
            "reject-target-missing",
            "Define expression p version 1 \"the number of {x}\" using unknown(x) End expression Yield 0",
            "G001",
        ),
        reject(
            "reject-delimiter",
            format!("{PAIR}{COMBINE}Yield the paired total of 2 without 3"),
            "G018",
        ),
        reject(
            "reject-argument-type",
            format!("{DEFINITION}{USE}{SQUARE}Yield the square of true"),
            "G005",
        ),
        reject(
            "reject-recursion-budget",
            format!(
                "{DEFINITION}{USE}{SQUARE}Yield {}1",
                "the square of ".repeat(60)
            ),
            "C001",
        ),
        reject(
            "reject-borrow-temporary",
            "Define expression bytes version 1 \"the byte count of {x}\" using byteLength(x) End expression Use expression bytes version 1 Yield the byte count of \"a\"",
            "G017",
        ),
        reject(
            "reject-move-twice",
            "Define expression own version 1 \"the consumed text of {x}\" using consume(x) End expression Use expression own version 1 Function consume(x:Text) returns Int Return byteLength(x) End function text=\"owned\" Display the consumed text of text Yield the consumed text of text",
            "G015",
        ),
        reject(
            "reject-exclusive-alias",
            "Define expression update version 1 \"the revised array of {x} with {y}\" using change(x,y) End expression Use expression update version 1 Function change(x:borrow mutable Array<Int>,y:borrow Array<Int>) returns Int Return 0 End function a=[5] Yield the revised array of a with a",
            "G017",
        ),
    ];
    cases.push(module(
        ok("scope-direct-export", "Import \"tools.syl\" as tools Define expression square version 1 \"the square of {x}\" using tools::square(x) End expression Use expression square version 1 Yield the square of 9", "81\n", &[]),
        "tools.syl", "Export Function square(x:Int) returns Int Return x*x End function",
    ));
    cases.push(module(
        reject("scope-private-target", "Import \"tools.syl\" as tools Define expression square version 1 \"the square of {x}\" using tools::square(x) End expression Yield 0", "G001"),
        "tools.syl", "Function square(x:Int) returns Int Return x*x End function",
    ));
    cases.push(module(
        reject("scope-no-imported-activation", "Import \"tools.syl\" as tools Yield the square of 9", "G006"),
        "tools.syl", &format!("{DEFINITION}{USE}{SQUARE} Export Function local(x:Int) returns Int Return the square of x End function"),
    ));
    cases.push(module(
        ok("scope-local-library", "Import \"tools.syl\" as tools the=4 Yield tools::local(the)", "16\n", &[]),
        "tools.syl", &format!("{DEFINITION}{USE}{SQUARE} Export Function local(x:Int) returns Int Return the square of x End function"),
    ));
    cases.extend(differential().into_iter().flat_map(|(a, b)| [a, b]));
    cases
}
