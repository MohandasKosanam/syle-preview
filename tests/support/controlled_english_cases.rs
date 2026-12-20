//! SYL-LANG-003, SYL-GRAM-001, SYL-GRAM-002, SYL-COMP-002, SYL-MEM-002 and SYL-EXEC-001.
use std::collections::BTreeMap;

use super::project_cases::{Expected, Tree};

pub type Case = (Tree, Vec<u8>);

fn case(id: impl Into<String>, source: &str, want: Expected) -> Case {
    (
        Tree {
            id: id.into(),
            files: BTreeMap::from([("main.syl".into(), source.as_bytes().to_vec())]),
            want: [want.clone(), want],
            drops: Vec::new(),
            fail: 0,
        },
        Vec::new(),
    )
}

fn run(id: impl Into<String>, source: &str, stdout: impl Into<String>) -> Case {
    case(id, source, Expected::Run("ok", stdout.into()))
}

fn fault(id: &str, source: &str, code: &'static str, stdout: &str) -> Case {
    case(id, source, Expected::Run(code, stdout.into()))
}

fn reject(id: &str, source: &str, code: &'static str) -> Case {
    case(id, source, Expected::Reject("main.syl", code))
}

fn drops(mut case: Case, order: &[i128]) -> Case {
    case.0.drops = order.to_vec();
    case
}

fn input(mut case: Case, stdin: &str) -> Case {
    case.1 = stdin.as_bytes().to_vec();
    case
}

fn p32(mut case: Case, want: Expected) -> Case {
    case.0.want[0] = want;
    case
}

fn counterpart(english: &Case, source: &str) -> Case {
    let mut conventional = case(
        format!("{}-conventional", english.0.id),
        source,
        english.0.want[0].clone(),
    );
    conventional.0.want[1] = english.0.want[1].clone();
    conventional.0.drops.clone_from(&english.0.drops);
    conventional.0.fail = english.0.fail;
    conventional.1.clone_from(&english.1);
    conventional
}

const RELATIONS: [(&str, &str, &str, [bool; 3]); 6] = [
    ("eq", "is equal to", "==", [false, true, false]),
    ("ne", "is not equal to", "!=", [true, false, true]),
    ("gt", "is greater than", ">", [false, false, true]),
    ("lt", "is less than", "<", [true, false, false]),
    ("ge", "is at least", ">=", [false, true, true]),
    ("le", "is at most", "<=", [true, true, false]),
];

pub fn canonical_pairs() -> Vec<(Case, Case)> {
    let mut pairs = Vec::new();
    for (name, words, symbol, expected) in RELATIONS {
        for ((order, left), want) in [("less", -2), ("same", 0), ("greater", 2)]
            .into_iter()
            .zip(expected)
        {
            let english = run(
                format!("compare-{name}-{order}"),
                &format!("Display {left} {words} 0 Yield 0"),
                format!("{want}\n0\n"),
            );
            let conventional = counterpart(&english, &format!("Display {left}{symbol}0 Yield 0"));
            pairs.push((english, conventional));
        }
    }
    for (id, english, conventional, stdout) in [
        (
            "compare-pair-boolean",
            "Display 1+2 is greater than 2 and 4<=4 or false Yield 0",
            "Display 1+2>2 and 4<=4 or false Yield 0",
            "true\n0\n",
        ),
        (
            "compare-pair-function",
            "Function qualifies(n:Int) returns Bool Return n is at least 8 End function Display qualifies(8) Yield 0",
            "Function qualifies(n:Int) returns Bool Return n>=8 End function Display qualifies(8) Yield 0",
            "true\n0\n",
        ),
        (
            "mutate-pair-group-add",
            "total=4 Increase total by 3-2 Yield total",
            "total=4 Set total to total+(3-2) Yield total",
            "5\n",
        ),
        (
            "mutate-pair-group-sub",
            "total=4 Decrease total by 3-2 Yield total",
            "total=4 Set total to total-(3-2) Yield total",
            "3\n",
        ),
        (
            "mutate-pair-effects",
            "Function step() returns Int Display 9 Return 2 End function x=10 Increase x by step() Decrease x by step() Yield x",
            "Function step() returns Int Display 9 Return 2 End function x=10 Set x to x+step() Set x to x-step() Yield x",
            "9\n9\n10\n",
        ),
        (
            "mutate-pair-function",
            "Function scale(n:Int) returns Int Increase n by n*2 Decrease n by 1 Return n End function Yield scale(4)",
            "Function scale(n:Int) returns Int Set n to n+(n*2) Set n to n-1 Return n End function Yield scale(4)",
            "11\n",
        ),
    ] {
        let english = run(id, english, stdout);
        let conventional = counterpart(&english, conventional);
        pairs.push((english, conventional));
    }
    pairs
}

fn comparison() -> Vec<Case> {
    let mut cases = vec![
        drops(
            run(
                "compare-palindrome",
                "word=\"aba\" Display whether word is a palindrome is equal to true Yield 0",
                "true\n0\n",
            ),
            &[1],
        ),
        drops(
            run(
                "compare-array-filter",
                "src=[1,3,5] out=Collect of item+1 for item in src where item is greater than 2 End collect Display out[0] Yield length(out)",
                "4\n2\n",
            ),
            &[2, 1],
        ),
        drops(
            run(
                "compare-array-projection",
                "src=[1,3,5] out=Collect of item is less than 5 for item in src End collect Display out[0] Display out[2] Yield length(out)",
                "true\nfalse\n3\n",
            ),
            &[2, 1],
        ),
        drops(
            run(
                "compare-count",
                "src=[1,3,5] Yield Count elements for item at pos in src where item is at least 3 and pos!=0 End count",
                "2\n",
            ),
            &[1],
        ),
        drops(
            run(
                "compare-sum",
                "src=[1,3,5] Yield Sum of item for item in src where item is at most 3 End sum",
                "4\n",
            ),
            &[1],
        ),
        drops(
            run(
                "compare-while-length",
                "values=[9,8] index=0 While index is less than length(values) do Display values[index] Set index to index+1 End while Yield index",
                "9\n8\n2\n",
            ),
            &[1],
        ),
        reject(
            "compare-array-types",
            "a=[1] b=[1] Display a is equal to b Yield 0",
            "G005",
        ),
        run(
            "compare-if-else",
            "balance=499 If balance is at least 500 then Display 0 else Display balance End if Yield 0",
            "499\n0\n",
        ),
        run(
            "compare-bool-eq",
            "Display true is equal to false Yield 0",
            "false\n0\n",
        ),
        run(
            "compare-bool-ne",
            "Display true is not equal to false Yield 0",
            "true\n0\n",
        ),
        run(
            "compare-argument",
            "Function flag(b:Bool) returns Bool Return b End function Display flag(2*3 is equal to 5+1) Yield 0",
            "true\n0\n",
        ),
        run(
            "compare-match-arm",
            "item=Some of (8) Display Match option item with Some value then value is greater than 5 None then false End match Yield 0",
            "true\n0\n",
        ),
        run(
            "compare-multiplicative",
            "Display 2 plus 3 times 4 is equal to 14 Yield 0",
            "true\n0\n",
        ),
        run(
            "compare-parenthesized",
            "Display (1 is less than 2) is equal to (2 is at least 1) Yield 0",
            "true\n0\n",
        ),
        run(
            "compare-negation-precedence",
            "Display not 3 is at most 2 and true Yield 0",
            "true\n0\n",
        ),
        run(
            "compare-short-circuit-and",
            "Display false and 1/0 is equal to 0 Yield 0",
            "false\n0\n",
        ),
        run(
            "compare-short-circuit-or",
            "Display true or 1/0 is equal to 0 Yield 0",
            "true\n0\n",
        ),
        run(
            "compare-contextual-names",
            "is=4 equal=5 least=1 Display is is less than equal Yield is+least",
            "true\n5\n",
        ),
        run(
            "compare-infix-boundaries",
            "Display 2 is at most 2. Display 4 is not equal to 5. Yield 0.",
            "true\ntrue\n0\n",
        ),
        run(
            "compare-cond-math",
            "Yield 3*(if 8 is greater than 1 then 2 else 0)+1",
            "7\n",
        ),
        run(
            "compare-left-to-right",
            "Function mark(x:Int) returns Int Display x Return x End function Display mark(3) is greater than mark(2) Yield 0",
            "3\n2\ntrue\n0\n",
        ),
        fault(
            "compare-left-fault",
            "Function mark(x:Int) returns Int Display x Return 1/x End function Display mark(0) is equal to mark(2) Yield 0",
            "R002",
            "0\n",
        ),
        fault(
            "compare-right-fault",
            "Function mark(x:Int) returns Int Display x Return 1/x End function Display mark(2) is equal to mark(0) Yield 0",
            "R002",
            "2\n0\n",
        ),
        fault(
            "compare-live-boolean-fault",
            "Display true and 1/0 is equal to 0 Yield 0",
            "R002",
            "",
        ),
        reject(
            "compare-mixed-types",
            "Display 1 is equal to true Yield 0",
            "G005",
        ),
        reject(
            "compare-bool-order",
            "Display true is greater than false Yield 0",
            "G005",
        ),
        reject(
            "compare-double-english",
            "Yield if 1 is less than 2 is less than 3 then 1 else 0",
            "G006",
        ),
        reject(
            "compare-double-mixed",
            "Yield if 1<2 is less than 3 then 1 else 0",
            "G006",
        ),
        reject("compare-prefix-truncation", "Yield 3 is at", "G006"),
        reject("compare-missing-right", "Yield 1 is equal to", "G004"),
    ];
    let mut module = run(
        "compare-module",
        "Import \"rules.syl\" as rules Display rules::qualifies(5) Yield 0",
        "true\n0\n",
    );
    module.0.files.insert(
        "rules.syl".into(),
        b"Export Function qualifies(score:Int) returns Bool Return score is at least 5 End function".to_vec(),
    );
    cases.push(module);
    cases
}

fn mutation() -> Vec<Case> {
    vec![
        run("mutate-add", "x=5 Increase x by 3 Yield x", "8\n"),
        run("mutate-sub", "x=5 Decrease x by 3 Yield x", "2\n"),
        run("mutate-negative-add", "x=5 Increase x by -3 Yield x", "2\n"),
        run("mutate-negative-sub", "x=5 Decrease x by -3 Yield x", "8\n"),
        run(
            "mutate-zero",
            "x=9 Increase x by 0 Decrease x by 0 Yield x",
            "9\n",
        ),
        run("mutate-old-value", "x=5 Increase x by x+1 Yield x", "11\n"),
        run(
            "mutate-prior-update",
            "x=5 Increase x by 1 Decrease x by x-1 Yield x",
            "1\n",
        ),
        run(
            "mutate-branch",
            "x=7 If x is greater than 1 then Decrease x by 6 else Increase x by 6 End if Yield x",
            "1\n",
        ),
        run(
            "mutate-period",
            "x=1. Increase x by 2. Decrease x by 1. Yield x.",
            "2\n",
        ),
        run(
            "mutate-inner-scope",
            "x=3 If true then y=4 Increase y by x Decrease x by y End if Yield x",
            "-4\n",
        ),
        run(
            "mutate-conditional-amount",
            "x=1 Increase x by if 2 is at most 3 then 5 else 1/0 Yield x",
            "6\n",
        ),
        run(
            "mutate-contextual-opener",
            "Increase=5 Decrease=9 Increase Increase by Decrease Decrease Decrease by 1 Display Increase Yield Decrease",
            "14\n8\n",
        ),
        run(
            "mutate-contextual-function",
            "Function Decrease(v:Int) returns Int Return v*2 End function x=30 Decrease x by Decrease(2) Yield x",
            "26\n",
        ),
        drops(
            run(
                "mutate-borrowed-amount",
                "Function fee(v:borrow Array<Int>) returns Int Display v[0] Return v[0]+1 End function a=[2] x=10 Decrease x by fee(a) Yield x",
                "2\n7\n",
            ),
            &[1],
        ),
        run(
            "mutate-function-scalar-copy",
            "Function grow(v:Int) returns Int Increase v by 1 Return v End function x=5 Display grow(x) Yield x",
            "6\n5\n",
        ),
        input(
            run(
                "mutate-read-once",
                "Function readMore() returns Int n=0 Read n Return n End function x=1 Increase x by readMore() other=0 Read other Yield x+other",
                "8\n",
            ),
            "3\n4\n",
        ),
        fault(
            "mutate-amount-fault",
            "Function amount() returns Int Display 12 Return 1/0 End function x=9 Display x Increase x by amount() Display 99 Yield x",
            "R002",
            "9\n12\n",
        ),
        drops(
            fault(
                "mutate-amount-cleanup",
                "Function amount(v:borrow Array<Int>) returns Int work=[v[0]] Display work[0] Return 1/0 End function a=[6] x=9 Decrease x by amount(a) Yield x",
                "R002",
                "6\n",
            ),
            &[2, 1],
        ),
        p32(
            input(
                run(
                    "mutate-overflow-add-p32",
                    "x=0 Read x Display x Increase x by 1 Display 99 Yield x",
                    "2147483647\n99\n2147483648\n",
                ),
                "2147483647\n",
            ),
            Expected::Run("R001", "2147483647\n".into()),
        ),
        p32(
            input(
                run(
                    "mutate-overflow-sub-p32",
                    "x=0 Read x Display x Decrease x by 1 Display 99 Yield x",
                    "-2147483648\n99\n-2147483649\n",
                ),
                "-2147483648\n",
            ),
            Expected::Run("R001", "-2147483648\n".into()),
        ),
        p32(
            input(
                fault(
                    "mutate-overflow-add-p64",
                    "x=0 Read x Display x Increase x by 1 Display 99 Yield x",
                    "R001",
                    "9223372036854775807\n",
                ),
                "9223372036854775807\n",
            ),
            Expected::Run("R003", String::new()),
        ),
        p32(
            input(
                fault(
                    "mutate-overflow-sub-p64",
                    "x=0 Read x Display x Decrease x by 1 Display 99 Yield x",
                    "R001",
                    "-9223372036854775808\n",
                ),
                "-9223372036854775808\n",
            ),
            Expected::Run("R003", String::new()),
        ),
        reject(
            "mutate-unknown-target",
            "Increase missing by 1 Yield 0",
            "G001",
        ),
        reject(
            "mutate-check-target-first",
            "Increase missing by unknown() Yield 0",
            "G001",
        ),
        reject(
            "mutate-bool-target",
            "a=true Decrease a by 1 Yield 0",
            "G005",
        ),
        reject(
            "mutate-array-target",
            "a=[1] Increase a by 1 Yield 0",
            "G005",
        ),
        reject(
            "mutate-bool-amount",
            "a=1 Increase a by (2 is equal to 2) Yield 0",
            "G005",
        ),
        reject(
            "mutate-amount-unknown",
            "a=1 Decrease a by missing Yield 0",
            "G001",
        ),
        reject(
            "mutate-index-target",
            "a=[1] Increase a[0] by 3 Yield 0",
            "G002",
        ),
        reject("mutate-missing-by", "a=1 Increase a 3 Yield 0", "G002"),
        reject("mutate-missing-amount", "a=1 Increase a by", "G004"),
        reject(
            "mutate-invisible-local",
            "If true then local=1 End if Decrease local by 1 Yield 0",
            "G001",
        ),
    ]
}

fn repetition() -> Vec<Case> {
    const WALK: &str = "Function walk(n:Int) returns Int result=1 Repeat if n>1 then 1 else 0 do Set result to 1+walk(n-1) End repeat Return result End function";
    let mut cases = vec![
        run(
            "repeat-zero",
            "Repeat 0 do Display 99 End repeat Yield 7",
            "7\n",
        ),
        run(
            "repeat-negative",
            "Repeat -3 do Display 99 End repeat Yield 7",
            "7\n",
        ),
        run(
            "repeat-minimum",
            "Repeat -2147483648 do Display 99 End repeat Yield 7",
            "7\n",
        ),
        run(
            "repeat-one",
            "Repeat 1 do Display 99 End repeat Yield 7",
            "99\n7\n",
        ),
        run("repeat-empty-zero", "Repeat 0 do End repeat Yield 7", "7\n"),
        run(
            "repeat-empty-positive",
            "Repeat 3 do End repeat Yield 7",
            "7\n",
        ),
        run(
            "repeat-period",
            "x=0. Repeat 3 do Increase x by 2. End repeat. Yield x.",
            "6\n",
        ),
        run(
            "repeat-multiline",
            "x=0\nRepeat 3 do\n  Increase x by 2\nEnd repeat\nYield x",
            "6\n",
        ),
        run(
            "repeat-captures-count",
            "n=3 x=0 Repeat n do Increase x by 1 Set n to 0 End repeat Yield x",
            "3\n",
        ),
        run(
            "repeat-math-count",
            "Repeat 2 times (1+1) do Display 4 End repeat Yield 7",
            "4\n4\n4\n4\n7\n",
        ),
        run(
            "repeat-conditional-count",
            "Repeat if 3 is at least 3 then 2 else 1/0 do Display 3 End repeat Yield 0",
            "3\n3\n0\n",
        ),
        run(
            "repeat-contextual-count-name",
            "Repeat=3 repeat=5 Repeat Repeat do Display repeat End repeat Yield Repeat",
            "5\n5\n5\n3\n",
        ),
        run(
            "repeat-contextual-function-name",
            "Function Repeat(v:Int) returns Int Return v+1 End function Repeat Repeat(1) do Display Repeat(9) End repeat Yield 0",
            "10\n10\n0\n",
        ),
        run(
            "repeat-no-user-counter",
            "remaining=7 counter=5 Repeat 2 do Increase counter by 1 Display remaining End repeat Display counter Yield remaining",
            "7\n7\n7\n7\n",
        ),
        run(
            "repeat-nested",
            "total=0 Repeat 3 do Repeat 2 do Increase total by 1 End repeat Increase total by 1 End repeat Yield total",
            "9\n",
        ),
        run(
            "repeat-nested-zero",
            "x=0 Repeat 3 do Repeat 0 do Increase x by 1 End repeat Increase x by 2 End repeat Yield x",
            "6\n",
        ),
        run(
            "repeat-count-side-effect",
            "Function countIt() returns Int Display 9 Return 3 End function Repeat countIt() do Display 4 End repeat Yield 0",
            "9\n4\n4\n4\n0\n",
        ),
        run(
            "repeat-zero-count-effect",
            "Function countIt() returns Int Display 9 Return 0 End function Repeat countIt() do Display 4 End repeat Yield 0",
            "9\n0\n",
        ),
        run(
            "repeat-negative-count-effect",
            "Function countIt() returns Int Display 9 Return -1 End function Repeat countIt() do Display 4 End repeat Yield 0",
            "9\n0\n",
        ),
        run(
            "repeat-nested-count-effects",
            "Function mark(v:Int) returns Int Display v Return v End function Repeat mark(2) do Repeat mark(1) do Display 8 End repeat End repeat Yield 0",
            "2\n1\n8\n1\n8\n0\n",
        ),
        run(
            "repeat-local-fresh",
            "x=0 Repeat 3 do item=x+10 Increase item by 2 Display item Increase x by 1 End repeat Yield x",
            "12\n13\n14\n3\n",
        ),
        run(
            "repeat-both-loop-kinds",
            "x=0 Repeat 3 do inner=0 While inner<2 do Increase inner by 1 Increase x by inner End while End repeat Yield x",
            "9\n",
        ),
        run(
            "repeat-inside-while",
            "x=0 y=0 While x<3 do Repeat 2 do Increase y by x End repeat Increase x by 1 End while Yield y",
            "6\n",
        ),
        run(
            "repeat-callee",
            "Function compute(v:Int) returns Int total=0 Repeat v do Increase total by v End repeat Return total End function Repeat 2 do Display compute(3) End repeat Yield 0",
            "9\n9\n0\n",
        ),
        run(
            "repeat-call-depth-at-limit",
            &format!("{WALK} Display walk(128) Yield 0"),
            "128\n0\n",
        ),
        fault(
            "repeat-call-depth-over-limit",
            &format!("{WALK} Display 7 Display walk(129) Yield 0"),
            "R005",
            "7\n",
        ),
        run(
            "repeat-block-depth-at-limit",
            &format!(
                "{}Display 7 {}Yield 0",
                "Repeat 1 do ".repeat(48),
                "End repeat ".repeat(48)
            ),
            "7\n0\n",
        ),
        reject(
            "repeat-block-depth-over-limit",
            &format!(
                "{}Display 7 {}Yield 0",
                "Repeat 1 do ".repeat(49),
                "End repeat ".repeat(49)
            ),
            "C001",
        ),
        input(
            run(
                "repeat-input-count-once",
                "Function obtain() returns Int n=0 Read n Return n End function Repeat obtain() do Display 4 End repeat x=0 Read x Yield x",
                "4\n4\n7\n",
            ),
            "2\n7\n",
        ),
        input(
            run(
                "repeat-input-body",
                "n=0 total=0 Repeat 3 do Read n Increase total by n End repeat Yield total",
                "6\n",
            ),
            "1\n2\n3\n",
        ),
        drops(
            run(
                "repeat-each-nesting",
                "values=[1,2,3] total=0 For each value in values do Repeat value do Increase total by value End repeat End for Yield total",
                "14\n",
            ),
            &[1],
        ),
        drops(
            run(
                "repeat-collect-count",
                "values=[1,2,3] total=0 Repeat Count elements for value in values where value is greater than 1 End count do Increase total by 5 End repeat Yield total",
                "10\n",
            ),
            &[1],
        ),
        drops(
            run(
                "repeat-local-ownership",
                "Repeat 3 do word=\"body\" values=[2] Display word Display values[0] End repeat Yield 7",
                "body\n2\nbody\n2\nbody\n2\n7\n",
            ),
            &[2, 1, 4, 3, 6, 5],
        ),
        drops(
            run(
                "repeat-local-continues-after-move",
                "Function consume(v:Text) returns Int Return scalarLength(v) End function Repeat 3 do word=\"local\" Display consume(word) End repeat Yield 0",
                "5\n5\n5\n0\n",
            ),
            &[1, 2, 3],
        ),
        drops(
            run(
                "repeat-restores-outer-ownership",
                "Function consume(v:Text) returns Int Return scalarLength(v) End function outer=\"abc\" Repeat 2 do Display consume(outer) Set outer to \"xy\" End repeat Display outer Yield 0",
                "3\n2\nxy\n0\n",
            ),
            &[1, 2, 3],
        ),
        drops(
            run(
                "repeat-exclusive-loan",
                "Function increment(values:borrow mutable Array<Int>) returns Int Set values[0] to values[0]+1 Return values[0] End function values=[1] Repeat 3 do Display increment(values) End repeat Yield values[0]",
                "2\n3\n4\n4\n",
            ),
            &[1],
        ),
        drops(
            run(
                "repeat-count-consumes-owner",
                "Function countIt(value:Text) returns Int Display value Return 2 End function word=\"count\" Repeat countIt(word) do Display 4 End repeat Yield 0",
                "count\n4\n4\n0\n",
            ),
            &[1],
        ),
        drops(
            fault(
                "repeat-count-fault",
                "Function countIt(value:borrow Text) returns Int Display value Return 1/0 End function word=\"before\" Repeat countIt(word) do Display 99 End repeat Yield 0",
                "R002",
                "before\n",
            ),
            &[1],
        ),
        fault(
            "repeat-body-fault",
            "i=2 Repeat 4 do Display i x=4/i Decrease i by 1 End repeat Yield 99",
            "R002",
            "2\n1\n0\n",
        ),
        fault(
            "repeat-max-p32-first-fault",
            "Repeat 2147483647 do Display 1 x=1/0 End repeat Yield 99",
            "R002",
            "1\n",
        ),
        p32(
            fault(
                "repeat-max-p64-first-fault",
                "Repeat 9223372036854775807 do Display 1 x=1/0 End repeat Yield 99",
                "R002",
                "1\n",
            ),
            Expected::Reject("main.syl", "G008"),
        ),
        drops(
            fault(
                "repeat-rank-on-second-fault",
                "Function ratio(items:borrow Array<Int>, n:Int) returns Int temp=\"inner\" Return items[0]/n End function outer=\"root\" count=1 Repeat 3 do a=[8] b=\"local\" Display b Display ratio(a,count) Decrease count by 1 End repeat Yield 9",
                "R002",
                "local\n8\nlocal\n",
            ),
            &[4, 3, 2, 7, 6, 5, 1],
        ),
        reject(
            "repeat-bool-count",
            "Repeat true do Display 9 End repeat Yield 0",
            "G005",
        ),
        reject(
            "repeat-local-escapes",
            "Repeat 1 do local=3 End repeat Yield local",
            "G001",
        ),
        reject(
            "repeat-static-zero",
            "Repeat 0 do Display absent End repeat Yield 0",
            "G001",
        ),
        reject(
            "repeat-static-negative",
            "Repeat -1 do Increase missing by 2 End repeat Yield 0",
            "G001",
        ),
        reject(
            "repeat-missing-do",
            "Repeat 2 Display 9 End repeat Yield 0",
            "G006",
        ),
        reject(
            "repeat-missing-count",
            "Repeat do Display 9 End repeat Yield 0",
            "G006",
        ),
        reject(
            "repeat-wrong-closer",
            "Repeat 2 do Display 9 End while Yield 0",
            "G006",
        ),
        reject("repeat-open-block", "Repeat 1 do Display 9", "G006"),
        reject(
            "repeat-loses-outer-owner",
            "Function consume(v:Text) returns Int Return scalarLength(v) End function outer=\"abc\" Repeat 2 do Display consume(outer) End repeat Yield 0",
            "G016",
        ),
        reject(
            "repeat-count-moved-owner",
            "Function countIt(value:Text) returns Int Return 0 End function word=\"count\" Repeat countIt(word) do End repeat Yield scalarLength(word)",
            "G017",
        ),
    ];
    let mut module = run(
        "repeat-module",
        "Import \"rules.syl\" as rules Yield rules::charge(4)",
        "12\n",
    );
    module.0.files.insert(
        "rules.syl".into(),
        b"Export Function charge(n:Int) returns Int total=0 Repeat n do Increase total by 3 End repeat Return total End function".to_vec(),
    );
    cases.push(module);
    let mut injected = drops(
        fault(
            "repeat-injected-allocation",
            "outer=[4] Repeat 3 do Display outer[0] scratch=[2] Display scratch[0] End repeat Yield 99",
            "R006",
            "4\n2\n4\n",
        ),
        &[2, 1],
    );
    injected.0.fail = 3;
    cases.push(injected);
    cases
}

fn observable_pairs() -> Vec<(Case, Case)> {
    [
        (
            run("repeat-pair-snapshot", "Function countIt() returns Int Display 9 Return 3 End function total=2 Repeat countIt() do Increase total by 2 Display total End repeat Yield total", "9\n4\n6\n8\n8\n"),
            "Function countIt() returns Int Display 9 Return 3 End function total=2 remaining=countIt() While remaining>0 do Set total to total+2 Display total Set remaining to remaining-1 End while Yield total",
        ),
        (
            fault("repeat-pair-fault", "n=1 Repeat 3 do Display n x=8/n Decrease n by 1 End repeat Yield 99", "R002", "1\n0\n"),
            "n=1 remaining=3 While remaining>0 do Display n x=8/n Set n to n-1 Set remaining to remaining-1 End while Yield 99",
        ),
        (
            drops(run("repeat-pair-cleanup", "Repeat 2 do word=\"cycle\" Display word End repeat Yield 0", "cycle\ncycle\n0\n"), &[1,2]),
            "remaining=2 While remaining>0 do word=\"cycle\" Display word Set remaining to remaining-1 End while Yield 0",
        ),
    ]
    .into_iter()
    .map(|(english, source)| {
        let conventional = counterpart(&english, source);
        (english, conventional)
    })
    .collect()
}

fn seeded_pairs() -> Vec<(Case, Case)> {
    fn next(state: &mut u32, max: u32) -> i32 {
        *state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        ((*state >> 16) % max) as i32
    }
    let mut state = 0x2513_FD87;
    (0..64)
        .map(|seed| {
            let candidate = next(&mut state, 15) - 7;
            let amount = next(&mut state, 11) - 5;
            let count = next(&mut state, 10) - 2;
            let pivot = next(&mut state, 15) - 7;
            let offset = next(&mut state, 7) - 3;
            let (_, words, symbol, truth) = RELATIONS[seed % RELATIONS.len()];
            let test = truth[match candidate.cmp(&pivot) {
                std::cmp::Ordering::Less => 0,
                std::cmp::Ordering::Equal => 1,
                std::cmp::Ordering::Greater => 2,
            }];
            let include = (test && amount != 0) || offset > 1;
            let result = candidate
                + count.max(0) * if include { amount + offset } else { -amount };
            let english = run(
                format!("mixed-seed-{seed:02}"),
                &format!(
                    "total={candidate} amount={amount} offset={offset} chosen=({candidate}) {words} ({pivot}) and amount!=0 or offset>1 Display chosen Repeat {count} do If chosen then Increase total by amount+offset else Decrease total by amount End if End repeat Yield total"
                ),
                format!("{include}\n{result}\n"),
            );
            let conventional = counterpart(
                &english,
                &format!(
                    "total={candidate} amount={amount} offset={offset} chosen=({candidate}){symbol}({pivot}) and amount!=0 or offset>1 Display chosen remaining={count} While remaining>0 do If chosen then Set total to total+(amount+offset) else Set total to total-amount End if Set remaining to remaining-1 End while Yield total"
                ),
            );
            (english, conventional)
        })
        .collect()
}

pub fn cases() -> Vec<Case> {
    comparison()
        .into_iter()
        .chain(mutation())
        .chain(repetition())
        .chain(
            canonical_pairs()
                .into_iter()
                .chain(observable_pairs())
                .chain(seeded_pairs())
                .flat_map(|(english, conventional)| [english, conventional]),
        )
        .collect()
}

pub fn accounted() -> Vec<Case> {
    cases()
        .into_iter()
        .filter(|(case, _)| {
            case.id.starts_with("repeat-") && !case.drops.is_empty()
                || matches!(
                    case.id.as_str(),
                    "mutate-amount-cleanup" | "mutate-borrowed-amount" | "compare-palindrome"
                )
        })
        .collect()
}
