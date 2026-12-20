//! Independent source, output and cleanup oracles for SYL-028.
//! SYL-GRAM-002, SYL-COMP-002, SYL-MEM-002, SYL-EXEC-001, SYL-STD-004.
use std::{collections::BTreeMap, fmt::Write as _};

use super::project_cases::{Expected, Tree};

pub type Case = (Tree, Vec<u8>);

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

fn reject(id: impl Into<String>, source: impl AsRef<str>, code: &'static str) -> Case {
    case(id, source, Expected::Reject("main.syl", code), &[])
}

#[derive(Clone, Copy)]
enum Loop {
    While,
    Repeat,
    Each,
}

impl Loop {
    const ALL: [Self; 3] = [Self::While, Self::Repeat, Self::Each];

    fn name(self) -> &'static str {
        match self {
            Self::While => "while",
            Self::Repeat => "repeat",
            Self::Each => "each",
        }
    }

    fn source(self, iterations: i32, body: &str) -> String {
        match self {
            Self::While => {
                format!("step=0 While step<{iterations} do Increase step by 1 {body} End while")
            }
            Self::Repeat => {
                format!("step=0 Repeat {iterations} do Increase step by 1 {body} End repeat")
            }
            Self::Each => format!(
                "items=newIntArray({iterations},0) For each item at idx in items do step=idx+1 {body} End for"
            ),
        }
    }

    fn owns_source(self) -> bool {
        matches!(self, Self::Each)
    }
}

#[derive(Clone, Copy)]
enum Transfer {
    Exit,
    Continue,
}

impl Transfer {
    const ALL: [Self; 2] = [Self::Exit, Self::Continue];

    fn name(self) -> &'static str {
        match self {
            Self::Exit => "exit",
            Self::Continue => "continue",
        }
    }

    fn statement(self) -> &'static str {
        match self {
            Self::Exit => "Exit loop",
            Self::Continue => "Continue loop",
        }
    }
}

fn focused() -> Vec<Case> {
    let mut cases = Vec::new();
    for transfer in Transfer::ALL {
        let statement = transfer.statement();
        for kind in Loop::ALL {
            for (arm, route) in ["then", "else", "nested"].into_iter().enumerate() {
                // No iterations, before first, first, middle, last, and after last.
                for (limit, hit) in [(0, 1), (5, 0), (5, 1), (5, 3), (5, 5), (5, 6)] {
                    let gate = match route {
                        "then" => format!("If step=={hit} then {statement} Display 1/0 End if"),
                        "else" => {
                            format!("If step!={hit} then else {statement} Display 1/0 End if")
                        }
                        "nested" => format!(
                            "If step>0 then If step=={hit} then {statement}. Display 1/0 End if End if"
                        ),
                        _ => unreachable!(),
                    };
                    let loop_body = format!("Display step {gate} Display step*10");
                    let source = kind.source(limit, &loop_body);
                    let visited = match transfer {
                        Transfer::Exit if (1..=limit).contains(&hit) => hit,
                        _ => limit,
                    };
                    let mut expected = String::new();
                    for step in 1..=visited {
                        writeln!(expected, "{step}").unwrap();
                        if step != hit {
                            writeln!(expected, "{}", step * 10).unwrap();
                        }
                    }
                    expected.push_str("97\n");
                    let drops: &[i128] = if kind.owns_source() { &[1] } else { &[] };
                    cases.push(ok(
                        format!("{}-{}-{arm}-{limit}-{hit}", transfer.name(), kind.name()),
                        format!("{source} Yield 97"),
                        expected,
                        drops,
                    ));
                }
            }
        }
    }
    cases.extend([
        ok("exit-founder", "values=[1,2,3,4,5,6] total=0 For each value in values do If value is greater than 4 then Exit loop End if If value % 2 is not equal to 0 then Continue loop End if Increase total by value End for Yield total", "6\n", &[1]),
        ok("exit-first-match", "values=[3,8,8,2] found=-1 For each value at idx in values do If value==8 then Set found to the current index Exit loop End if End for Yield found", "1\n", &[1]),
        ok("exit-nearest-mixed", "a=[2,3] For each x in a do n=0 While n<3 do Repeat 4 do Display x Exit loop End repeat Increase n by 1 End while Display n End for Yield 0", "2\n2\n2\n3\n3\n3\n3\n3\n0\n", &[1]),
        ok("exit-nearest-each", "a=[4,9] Repeat 2 do For each x in a do Display x Exit loop End for Display 6 End repeat Yield 0", "4\n6\n4\n6\n0\n", &[1]),
        ok("exit-early-return", "Function f(n:Int) returns Int Repeat 2 do If n==1 then Exit loop else Return n End if Display 1/0 End repeat Return 7 End function Display f(1) Yield f(2)", "7\n2\n", &[]),
        ok("exit-context-after-inner-loop", "a=[7,9] For each value at idx in a do Compute the current element + the current index End compute Repeat 2 do Compute 31 End compute Exit loop End repeat Display the result Display the current element End for Yield 0", "7\n7\n10\n9\n0\n", &[1]),
        reject("exit-root", "Exit loop Yield 0", "G011"),
        reject("exit-conditional-without-loop", "If true then Exit loop End if Yield 0", "G011"),
        reject("exit-function-without-loop", "Function f() returns Int Exit loop Return 0 End function Repeat 1 do Display f() End repeat Yield 0", "G011"),
        reject("exit-dormant-type", "Repeat 1 do Exit loop Display true+1 End repeat Yield 0", "G005"),
        reject("exit-dormant-name", "Repeat 1 do Exit loop Display absent End repeat Yield 0", "G001"),
        ok("continue-filter-invalid", "values=[-8,7,-1,0,5] total=0 For each value in values do If value<0 then Continue loop End if Increase total by value End for Yield total", "12\n", &[1]),
        ok("continue-nearest-mixed", "a=[3,7] For each x in a do Repeat 2 do Display x Continue loop Display 1/0 End repeat Display 9 End for Yield 0", "3\n3\n9\n7\n7\n9\n0\n", &[1]),
        ok("continue-while-rechecks-guard", "Function test(x:Int) returns Bool Display x Return x<3 End function n=0 While test(n) do Increase n by 1 Continue loop Display 1/0 End while Yield n", "0\n1\n2\n3\n3\n", &[]),
        ok("continue-context-fresh", "a=[10,20,30] For each value at idx in a do Compute the current element + the current index End compute If the current index==1 then Continue loop End if Display the result End for Yield 0", "10\n32\n0\n", &[1]),
        ok("continue-recursive-return", "Function f(n:Int) returns Int If n==0 then Return 1 End if j=0 Repeat 3 do Increase j by 1 If j==1 then Continue loop End if Return n+f(n-1) End repeat Return -1 End function Yield f(5)", "16\n", &[]),
        reject("continue-root", "Continue loop Yield 0", "G011"),
        reject("continue-conditional-without-loop", "If true then Continue loop End if Yield 0", "G011"),
        reject("continue-function-without-loop", "Function f() returns Int Continue loop Return 0 End function Repeat 1 do Display f() End repeat Yield 0", "G011"),
        reject("continue-dormant-context", "Repeat 1 do Continue loop Display the current element End repeat Yield 0", "G001"),
        reject("continue-context-no-escape", "Repeat 1 do Compute 1 End compute Continue loop End repeat Yield the result", "G006"),
    ]);
    let mut transaction = ok(
        "continue-cross-module",
        "Import \"rules.syl\" as rules values=[10,-7,25,80,5] Yield rules::charge(values)",
        "33\n",
        &[1],
    );
    transaction.0.files.insert(
        "rules.syl".into(),
        b"Export Function charge(values:borrow Array<Int>) returns Int total=0 For each v in values do If v<0 then Continue loop End if If v>50 then Exit loop End if Compute v-1 End compute Increase total by the result End for Return total End function".to_vec(),
    );
    cases.push(transaction);
    cases
}

pub fn ownership() -> Vec<Case> {
    let mut cases = Vec::new();
    for transfer in Transfer::ALL {
        for kind in Loop::ALL {
            for (name, value, cleanup) in [
                ("text", "held=\"temporary\"", &[1][..]),
                ("int-array", "held=[3,5]", &[1][..]),
                ("bool-array", "held=newBoolArray(2,true)", &[1][..]),
                ("optional-text", "held=Some of (\"present\")", &[1][..]),
                ("result-text", "held=Success of (\"chosen\")", &[1][..]),
                ("multiple-scopes", "held=\"first\"", &[2, 1][..]),
                ("moved-local", "held=\"moved\" current=held", &[1][..]),
            ] {
                let nested = if name == "multiple-scopes" {
                    "other=[8]"
                } else {
                    ""
                };
                let body = format!(
                    "{value} If true then {nested} {} Display \"dead\" End if",
                    transfer.statement()
                );
                let visits = match transfer {
                    Transfer::Exit => 1,
                    Transfer::Continue => 3,
                };
                let mut allocation = i128::from(kind.owns_source());
                let mut drops = Vec::new();
                for _ in 0..visits {
                    drops.extend(cleanup.iter().map(|&id| id + allocation));
                    allocation += i128::try_from(cleanup.len()).unwrap();
                }
                if kind.owns_source() {
                    drops.push(1);
                }
                cases.push(ok(
                    format!("ownership-{}-{}-{name}", transfer.name(), kind.name()),
                    format!("{} Yield 0", kind.source(3, &body)),
                    "0\n",
                    &drops,
                ));
            }
        }
    }
    cases.extend([
        ok("ownership-exit-joins-after-set", "held=\"initial\" Repeat 1 do moved=held Exit loop End repeat Set held to \"again\" Display held Yield 0", "again\n0\n", &[1,2]),
        ok("ownership-exit-joins-moved-entry-after-set", "held=\"initial\" saved=held Repeat 1 do Set held to \"again\" Exit loop End repeat Set held to \"final\" Display saved Display held Yield 0", "initial\nfinal\n0\n", &[2,3,1]),
        ok("ownership-exit-dead-nested-transfer-does-not-join", "held=\"keep\" Repeat 1 do Exit loop If true then moved=held Exit loop End if End repeat Display held Yield 0", "keep\n0\n", &[1]),
        ok("ownership-continue-dead-nested-transfer-does-not-join", "held=\"keep\" Repeat 1 do Continue loop If true then moved=held Continue loop End if End repeat Display held Yield 0", "keep\n0\n", &[1]),
        ok("ownership-continue-reinitializes", "held=\"old\" Repeat 3 do moved=held Set held to \"new\" Continue loop End repeat Display held Yield 0", "new\n0\n", &[1,2,3,4]),
        ok("ownership-continue-exact-each-progression", "a=[5,7,11,13] For each x at idx in a do step=\"held\" If the current index<2 then Continue loop End if Display the current element End for Yield 0", "11\n13\n0\n", &[2,3,4,5,1]),
        ok("ownership-exit-nested-loan-keeps-outer", "a=[4,7] For each x in a do b=[5,8] For each y in b do held=\"inner\" Display x+y Exit loop End for Display length(b) End for Yield a[0]", "9\n2\n12\n2\n4\n", &[3,2,5,4,1]),
        ok("ownership-continue-outer-cleans-nested-loan", "a=[4,7] For each x in a do b=[5,8] For each y in b do held=\"inner\" Display x+y Exit loop End for Continue loop Display 1/0 End for Yield a[0]", "9\n12\n4\n", &[3,2,5,4,1]),
        ok("ownership-exit-shared-loan", "Function f(a:borrow Array<Int>) returns Int For each x in a do held=\"inner\" Exit loop End for Return a[1] End function a=[4,7,8] Display f(a) Set a[0] to 9 Yield a[0]", "7\n9\n", &[2,1]),
        ok("ownership-exit-exclusive-restoration", "Function f(a:borrow mutable Array<Int>) returns Int For each x in a do held=\"inner\" Exit loop End for Set a[0] to 9 Return a[0] End function a=[4,7,8] Display f(a) Yield a[0]", "9\n9\n", &[2,1]),
        ok("ownership-continue-exclusive-restoration", "Function f(a:borrow mutable Array<Int>) returns Int For each x in a do held=\"inner\" Continue loop End for Set a[0] to 9 Return a[0] End function a=[4,7,8] Display f(a) Yield a[0]", "9\n9\n", &[2,3,4,1]),
        ok("ownership-continue-preserves-outer-owner-on-return", "Function f(a:borrow Array<Int>) returns Text kept=\"final\" For each x in a do step=[x] If x==4 then Continue loop End if Return kept End for Return kept End function a=[4,7] Display f(a) Yield a[0]", "final\n4\n", &[3,4,2,1]),
        reject("ownership-exit-reject-maybe-text", "held=\"old\" Repeat 1 do moved=held Exit loop End repeat Display held Yield 0", "G015"),
        reject("ownership-exit-reject-maybe-array-borrow", "a=[8] Repeat 1 do moved=a Exit loop End repeat Yield a[0]", "G017"),
        reject("ownership-exit-reject-maybe-array-move", "a=[8] Repeat 1 do moved=a Exit loop End repeat result=a Yield 0", "G015"),
        reject("ownership-exit-reject-active-source-move", "a=[8] For each x in a do moved=a Exit loop End for Yield 0", "G017"),
        reject("ownership-continue-reject-while-guard-move", "Function test(t:Text) returns Bool Return true End function held=\"old\" While test(held) do Continue loop End while Yield 0", "G016"),
        reject("ownership-continue-reject-live-moved-repeat", "held=\"old\" Repeat 1 do moved=held Continue loop End repeat Yield 0", "G016"),
        reject("ownership-continue-reject-live-moved-each", "held=\"old\" a=[8] For each x in a do moved=held Continue loop End for Yield 0", "G016"),
        reject("ownership-continue-reject-moved-live", "held=\"old\" saved=held Repeat 1 do Set held to \"new\" Continue loop End repeat Yield 0", "G016"),
        reject("ownership-continue-reject-active-source-mutation", "a=[8] For each x in a do Set a[0] to 9 Continue loop End for Yield 0", "G017"),
        reject("ownership-exit-reject-dormant-move-use", "held=\"old\" Repeat 1 do moved=held Exit loop Display held End repeat Yield 0", "G015"),
        reject("ownership-continue-reject-dormant-move-use", "held=\"old\" Repeat 1 do Continue loop moved=held Display held End repeat Yield 0", "G015"),
        case("ownership-continue-then-fault", "a=[5,7] For each x in a do held=\"inner\" If x==5 then Continue loop End if Display x Display 1/0 End for Yield 0", Expected::Run("R002", "7\n".into()), &[2,3,1]),
    ]);
    let mut failure = case(
        "ownership-allocation-failure-after-continue",
        "a=[5,7,9] For each x in a do held=\"inner\" Display x Continue loop End for Yield 0",
        Expected::Run("R006", "5\n".into()),
        &[2, 1],
    );
    failure.0.fail = 3;
    cases.push(failure);
    cases
}

pub fn differential() -> Vec<(Case, Case)> {
    let mut seed = 0x0280_7e57_u32;
    let mut pick = |bound| {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        i32::try_from((seed >> 16) % bound).unwrap()
    };
    let mut pairs = Vec::new();
    for i in 0..64 {
        let kind = Loop::ALL[i % Loop::ALL.len()];
        let limit = pick(9);
        let stop = pick(11);
        let modulus = 2 + pick(4);
        let weight = 1 + pick(5);
        let start = -11 + pick(23);
        let common = format!("total={start}");
        let effect =
            format!("Display step Compute step*{weight} End compute Increase total by the result");
        let structured = format!(
            "If step=={stop} then Exit loop End if If step%{modulus}==0 then Continue loop End if {effect}"
        );
        // Explicit version traverses the full source but restricts effects to
        // the prefix that precedes the stop position. A zero stop never hits.
        let explicit =
            format!("If (step<{stop} or {stop}==0) and step%{modulus}!=0 then {effect} End if");
        let before_stop = if stop == 0 {
            limit
        } else {
            limit.min(stop - 1)
        };
        let selected = (1..=before_stop).filter(|step| step % modulus != 0);
        let mut expected = String::new();
        let mut total = start;
        for step in selected {
            writeln!(expected, "{step}").unwrap();
            total += step * weight;
        }
        writeln!(expected, "{total}").unwrap();
        let drops: &[i128] = if kind.owns_source() { &[1] } else { &[] };
        pairs.push((
            ok(
                format!("seed-{i:02}"),
                format!("{common} {} Yield total", kind.source(limit, &structured)),
                expected.clone(),
                drops,
            ),
            ok(
                format!("seed-{i:02}-explicit"),
                format!("{common} {} Yield total", kind.source(limit, &explicit)),
                expected,
                drops,
            ),
        ));
    }
    pairs
}

pub fn cases() -> Vec<Case> {
    let mut entries = focused();
    entries.extend(ownership());
    entries.extend(
        differential()
            .into_iter()
            .flat_map(|(left, right)| [left, right]),
    );
    entries
}
