//! SYL-STD-002, SYL-MEM-002, SYL-SEC-001. Library callers and independent
//! expected bytes, diagnostics, and resource lifetimes for both profiles.
use super::project_cases::{Expected, Tree};
use std::collections::BTreeMap;

type Fixture = (Tree, Vec<u8>);
const MATH: &str = "Import \"core/math.syl\" as m\n";
const ARRAYS: &str = "Import \"core/arrays.syl\" as a\n";
const TEXT: &str = "Import \"core/text.syl\" as t\n";
const BRIDGE: &str = "Import \"bridge.syl\" as b\n";

fn ok(stdout: impl Into<String>) -> Expected {
    Expected::Run("ok", stdout.into())
}

fn fault(code: &'static str, stdout: &str) -> Expected {
    Expected::Run(code, stdout.into())
}

fn fixture(
    id: &str,
    imports: &str,
    body: impl AsRef<str>,
    want: Expected,
    drops: &[i128],
) -> Fixture {
    let files = BTreeMap::from([
        (
            "main.syl".into(),
            format!("{imports}{}", body.as_ref()).into_bytes(),
        ),
        (
            "core/math.syl".into(),
            include_bytes!("../../library/core/math.syl").to_vec(),
        ),
        (
            "core/arrays.syl".into(),
            include_bytes!("../../library/core/arrays.syl").to_vec(),
        ),
        (
            "core/text.syl".into(),
            include_bytes!("../../library/core/text.syl").to_vec(),
        ),
    ]);
    (
        Tree {
            id: format!("lib-{id}"),
            files,
            want: [want.clone(), want],
            drops: drops.into(),
            fail: 0,
        },
        Vec::new(),
    )
}

fn bridge(case: &mut Fixture, imports: &str, body: &str) {
    case.0
        .files
        .insert("bridge.syl".into(), format!("{imports}{body}").into_bytes());
}

pub fn cases() -> Vec<Fixture> {
    let mut fixtures = Vec::new();
    math(&mut fixtures);
    arrays(&mut fixtures);
    texts(&mut fixtures);
    boundaries(&mut fixtures);
    assert!(fixtures.len() >= 80);
    differential(&mut fixtures);
    fixtures
}

fn math(cases: &mut Vec<Fixture>) {
    for (id, call, value) in [
        ("abs-negative", "abs(-7)", 7),
        ("abs-zero", "abs(0)", 0),
        ("abs-positive", "abs(17)", 17),
        ("abs-max-p32", "abs(2147483647)", 2_147_483_647),
        ("min-ordered", "min(-3,5)", -3),
        ("min-reversed", "min(5,-3)", -3),
        ("min-equal", "min(-3,-3)", -3),
        ("max-ordered", "max(-3,5)", 5),
        ("max-reversed", "max(5,-3)", 5),
        ("max-equal", "max(-3,-3)", -3),
        ("gcd-both-zero", "gcd(0,0)", 0),
        ("gcd-first-zero", "gcd(0,-30)", 30),
        ("gcd-second-zero", "gcd(-30,0)", 30),
        ("gcd-coprime", "gcd(13,17)", 1),
        ("gcd-first-negative", "gcd(-54,24)", 6),
        ("gcd-second-negative", "gcd(54,-24)", 6),
        ("gcd-both-negative", "gcd(-54,-24)", 6),
        ("gcd-p32-min-remainder", "gcd(-2147483647-1,-1)", 1),
        ("gcd-p32-min-divisor", "gcd(9,-2147483647-1)", 1),
        ("lcm-both-zero", "lcm(0,0)", 0),
        ("lcm-first-zero", "lcm(0,-30)", 0),
        ("lcm-second-zero", "lcm(-2147483647-1,0)", 0),
        ("lcm-first-negative", "lcm(-21,6)", 42),
        ("lcm-second-negative", "lcm(21,-6)", 42),
        ("lcm-both-negative", "lcm(-21,-6)", 42),
        ("lcm-divide-first", "lcm(46341,46341)", 46_341),
        ("clamp-below", "clamp(-9,-5,3)", -5),
        ("clamp-inside", "clamp(-1,-5,3)", -1),
        ("clamp-above", "clamp(9,-5,3)", 3),
        ("clamp-lower-end", "clamp(-5,-5,3)", -5),
        ("clamp-upper-end", "clamp(3,-5,3)", 3),
        ("clamp-same-bound", "clamp(-1,5,5)", 5),
        ("clamp-reversed-below", "clamp(-9,3,-5)", -5),
        ("clamp-reversed-inside", "clamp(-1,3,-5)", -1),
        ("clamp-reversed-above", "clamp(9,3,-5)", 3),
    ] {
        cases.push(fixture(
            id,
            MATH,
            format!("Yield m::{call}"),
            ok(format!("{value}\n")),
            &[],
        ));
    }
    for (id, call, value) in [
        ("abs-p32-min", "abs(-2147483647-1)", 2_147_483_648i64),
        ("gcd-p32-min", "gcd(-2147483647-1,0)", 2_147_483_648),
        ("lcm-p32-min", "lcm(-2147483647-1,1)", 2_147_483_648),
        ("lcm-p32-multiply", "lcm(46341,46342)", 2_147_534_622),
    ] {
        let mut case = fixture(
            id,
            MATH,
            format!("Yield m::{call}"),
            ok(format!("{value}\n")),
            &[],
        );
        case.0.want[0] = fault("R001", "");
        cases.push(case);
    }
    for (id, call, want) in [
        ("abs-p64-min", "abs(value)", fault("R001", "")),
        ("gcd-p64-min", "gcd(0,value)", fault("R001", "")),
        ("gcd-p64-min-remainder", "gcd(value,-1)", ok("1\n")),
        ("gcd-p64-min-divisor", "gcd(6,value)", ok("2\n")),
        ("lcm-p64-min", "lcm(value,1)", fault("R001", "")),
        ("lcm-p64-min-zero", "lcm(value,0)", ok("0\n")),
        ("lcm-p64-multiply", "lcm(value+1,-2)", fault("R001", "")),
        ("clamp-p64-min", "clamp(value,5,-5)", ok("-5\n")),
    ] {
        let mut case = fixture(
            id,
            MATH,
            format!("value=0 Read value Yield m::{call}"),
            want,
            &[],
        );
        case.0.want[0] = fault("R003", "");
        case.1 = b"-9223372036854775808\r\n".to_vec();
        cases.push(case);
    }
}

fn arrays(cases: &mut Vec<Fixture>) {
    for (id, values, call, output) in [
        ("sum-empty", "newIntArray(0,0)", "sum(values)", "0"),
        ("sum-negative", "[-8,-3,1]", "sum(values)", "-10"),
        ("sum-duplicates", "[9,-2,9,0]", "sum(values)", "16"),
        (
            "sum-max-size",
            "newIntArray(4096,-2)",
            "sum(values)",
            "-8192",
        ),
        (
            "squares-empty",
            "newIntArray(0,17)",
            "sumOfSquares(values)",
            "0",
        ),
        (
            "squares-negative",
            "[-3,4,-3]",
            "sumOfSquares(values)",
            "34",
        ),
        ("squares-zero", "[0]", "sumOfSquares(values)", "0"),
        (
            "contains-empty",
            "newIntArray(0,0)",
            "contains(values,0)",
            "false",
        ),
        ("contains-found", "[4,-5,4]", "contains(values,-5)", "true"),
        (
            "contains-missing",
            "[4,-5,4]",
            "contains(values,0)",
            "false",
        ),
        ("index-empty", "newIntArray(0,1)", "indexOf(values,1)", "-1"),
        ("index-first", "[-5,4,-5]", "indexOf(values,-5)", "0"),
        (
            "index-interior-first",
            "[5,4,4,0]",
            "indexOf(values,4)",
            "1",
        ),
        ("index-last", "[4,4,-5]", "indexOf(values,-5)", "2"),
        ("index-missing", "[4,-5,4]", "indexOf(values,8)", "-1"),
        ("count-empty", "newIntArray(0,1)", "count(values,1)", "0"),
        ("count-duplicates", "[4,-5,4,4]", "count(values,4)", "3"),
        ("count-missing", "[4,-5,4]", "count(values,8)", "0"),
        (
            "min-empty",
            "newIntArray(0,1)",
            "minimumOr(values,-19)",
            "-19",
        ),
        (
            "min-real-not-fallback",
            "[9,-5,1]",
            "minimumOr(values,-19)",
            "-5",
        ),
        (
            "max-empty",
            "newIntArray(0,1)",
            "maximumOr(values,19)",
            "19",
        ),
        (
            "max-real-not-fallback",
            "[9,-5,1]",
            "maximumOr(values,19)",
            "9",
        ),
        (
            "sorted-empty",
            "newIntArray(0,0)",
            "isSorted(values)",
            "true",
        ),
        ("sorted-single", "[-9]", "isSorted(values)", "true"),
        ("sorted-equal", "[-5,-5,4,4]", "isSorted(values)", "true"),
        (
            "sorted-descending-tail",
            "[-5,4,3]",
            "isSorted(values)",
            "false",
        ),
        (
            "count-true-empty",
            "newBoolArray(0,true)",
            "countTrue(values)",
            "0",
        ),
        (
            "count-true-mixed",
            "[true,false,true]",
            "countTrue(values)",
            "2",
        ),
        (
            "count-true-max-size",
            "newBoolArray(4096,true)",
            "countTrue(values)",
            "4096",
        ),
        (
            "any-true-empty",
            "newBoolArray(0,true)",
            "anyTrue(values)",
            "false",
        ),
        (
            "any-true-mixed",
            "[false,false,true]",
            "anyTrue(values)",
            "true",
        ),
        ("any-true-none", "[false,false]", "anyTrue(values)", "false"),
        (
            "all-true-empty",
            "newBoolArray(0,false)",
            "allTrue(values)",
            "true",
        ),
        (
            "all-true-mixed",
            "[true,true,false]",
            "allTrue(values)",
            "false",
        ),
        ("all-true-all", "[true,true]", "allTrue(values)", "true"),
    ] {
        cases.push(fixture(
            id,
            ARRAYS,
            format!("values={values} Display a::{call} Yield 0"),
            ok(format!("{output}\n0\n")),
            &[1],
        ));
    }
    for (id, fun, values, output) in [
        (
            "reverse-empty",
            "reverseInPlace",
            "newIntArray(0,0)",
            "0\n0\n",
        ),
        ("reverse-single", "reverseInPlace", "[-8]", "1\n-8\n0\n"),
        (
            "reverse-even",
            "reverseInPlace",
            "[-2,4,4,1]",
            "4\n1\n4\n4\n-2\n0\n",
        ),
        (
            "reverse-odd",
            "reverseInPlace",
            "[1,2,-3]",
            "3\n-3\n2\n1\n0\n",
        ),
        ("sort-empty", "sortInPlace", "newIntArray(0,0)", "0\n0\n"),
        ("sort-single", "sortInPlace", "[-8]", "1\n-8\n0\n"),
        (
            "sort-descending",
            "sortInPlace",
            "[8,3,1,-4]",
            "4\n-4\n1\n3\n8\n0\n",
        ),
        (
            "sort-duplicates",
            "sortInPlace",
            "[4,-2,1,-2]",
            "4\n-2\n-2\n1\n4\n0\n",
        ),
        (
            "sort-already-sorted",
            "sortInPlace",
            "[-8,0,7]",
            "3\n-8\n0\n7\n0\n",
        ),
    ] {
        cases.push(fixture(
            id,
            ARRAYS,
            format!("values={values} Display a::{fun}(values) For each value in values do Display value End for Yield 0"),
            ok(output),
            &[1],
        ));
    }
    for (id, body, wide) in [
        (
            "sum-overflow-before-cancellation",
            "v=[2147483647,1,-1] Yield a::sum(v)",
            "2147483647\n",
        ),
        (
            "squares-projection-overflow",
            "v=[-46341] Yield a::sumOfSquares(v)",
            "2147488281\n",
        ),
        (
            "squares-accumulation-overflow",
            "v=[40000,40000] Yield a::sumOfSquares(v)",
            "3200000000\n",
        ),
    ] {
        let mut case = fixture(id, ARRAYS, body, ok(wide), &[1]);
        case.0.want[0] = fault("R001", "");
        cases.push(case);
    }
}

fn texts(cases: &mut Vec<Fixture>) {
    for (id, body, stdout, drops) in [
        (
            "text-empty",
            "v=\"\" Display t::isEmpty(v) Yield byteLength(v)",
            "true\n0\n",
            &[1][..],
        ),
        (
            "text-utf8-not-empty",
            "v=\"雪\" Display t::isEmpty(v) Yield byteLength(v)",
            "false\n3\n",
            &[1],
        ),
        (
            "text-first-equals",
            "v=\"雪\" f=\"雪\" s=\"x\" Display t::equalsEither(v,f,s) Yield 0",
            "true\n0\n",
            &[3, 2, 1],
        ),
        (
            "text-second-equals",
            "v=\"雪\" f=\"x\" s=\"雪\" Display t::equalsEither(v,f,s) Yield 0",
            "true\n0\n",
            &[3, 2, 1],
        ),
        (
            "text-bytewise-distinct",
            "v=\"é\" f=\"é\" s=\"É\" Display t::equalsEither(v,f,s) Yield 0",
            "false\n0\n",
            &[3, 2, 1],
        ),
        (
            "text-repeated-shared",
            "v=\"雪\" Display t::equalsEither(v,v,v) Yield byteLength(v)",
            "true\n3\n",
            &[1],
        ),
        (
            "join-empty-tail",
            "f=\"ab\" m1=\"cd\" l=\"\" r=t::join3(f,m1,l) Display r Yield byteLength(r)",
            "abcd\n4\n",
            &[4, 3, 2, 1],
        ),
        (
            "join-all-empty",
            "f=\"\" m1=\"\" l=\"\" r=t::join3(f,m1,l) Display t::isEmpty(r) Yield byteLength(r)",
            "true\n0\n",
            &[4, 3, 2, 1],
        ),
        (
            "join-nonempty-tail",
            "f=\"雪\" m1=\"-\" l=\"é\" r=t::join3(f,m1,l) Display r Display f Display m1 Display l Yield byteLength(r)",
            "雪-é\n雪\n-\né\n6\n",
            &[4, 5, 3, 2, 1],
        ),
        (
            "join-repeated-shared",
            "v=\"雪\" r=t::join3(v,v,v) Display r Yield byteLength(v)",
            "雪雪雪\n3\n",
            &[2, 3, 1],
        ),
    ] {
        cases.push(fixture(id, TEXT, body, ok(stdout), drops));
    }
    let prefix = "界".repeat(21_845);
    for (id, middle, last, want, drops) in [
        (
            "join-text-max",
            "",
            "!",
            ok("before\n65536\n"),
            &[4, 5, 3, 2, 1][..],
        ),
        (
            "join-text-prefix-too-big",
            "!!",
            "",
            fault("R008", "before\n"),
            &[3, 2, 1],
        ),
        (
            "join-text-tail-too-big",
            "!",
            "!",
            fault("R008", "before\n"),
            &[4, 3, 2, 1],
        ),
    ] {
        cases.push(fixture(id, TEXT, format!("f=\"{prefix}\" m1=\"{middle}\" l=\"{last}\" Display \"before\" r=t::join3(f,m1,l) Yield byteLength(r)"), want, drops));
    }
    for (id, attempt, drops) in [
        ("join-first-allocation-fault", 4, &[3, 2, 1][..]),
        ("join-last-allocation-fault", 5, &[4, 3, 2, 1][..]),
    ] {
        let mut case = fixture(
            id,
            TEXT,
            "f=\"雪\" m1=\"-\" l=\"é\" Display \"before\" r=t::join3(f,m1,l) Yield byteLength(r)",
            fault("R006", "before\n"),
            drops,
        );
        case.0.fail = attempt;
        cases.push(case);
    }
}

fn boundaries(cases: &mut Vec<Fixture>) {
    use Expected::Reject;
    for (id, imports, body, code) in [
        ("no-implicit-discovery", "", "Yield gcd(16,24)", "G001"),
        (
            "refuse-parent-import",
            "Import \"../core/math.syl\" as m\n",
            "Yield 0",
            "M001",
        ),
        (
            "private-helper-hidden",
            MATH,
            "Yield m::signedGcd(16,24)",
            "G001",
        ),
        (
            "sum-bool-array-rejected",
            ARRAYS,
            "v=[false] Yield a::sum(v)",
            "G005",
        ),
        (
            "bool-count-int-array-rejected",
            ARRAYS,
            "v=[1] Yield a::countTrue(v)",
            "G005",
        ),
        (
            "sum-array-temporary-rejected",
            ARRAYS,
            "Yield a::sum(newIntArray(1,2))",
            "G017",
        ),
        (
            "text-temporary-rejected",
            TEXT,
            "Display t::isEmpty(\"\") Yield 0",
            "G017",
        ),
        (
            "reverse-after-move-rejected",
            ARRAYS,
            "v=[1] w=v Yield a::reverseInPlace(v)",
            "G017",
        ),
        (
            "reserve-blocks-mutation",
            ARRAYS,
            "v=[1] Set v[0] to a::sortInPlace(v) Yield 0",
            "G017",
        ),
    ] {
        cases.push(fixture(id, imports, body, Reject("main.syl", code), &[]));
    }
    let mut case = fixture(
        "shared-cannot-forward-exclusive",
        BRIDGE,
        "Yield 0",
        Reject("bridge.syl", "G017"),
        &[],
    );
    bridge(
        &mut case,
        ARRAYS,
        "Export Function f(values:borrow Array<Int>) returns Int Return a::reverseInPlace(values) End function",
    );
    cases.push(case);

    let mut case = fixture(
        "exclusive-reborrow-then-read",
        BRIDGE,
        "v=[8,-1,2] Display b::f(v) Yield v[0]",
        ok("9\n-1\n"),
        &[1],
    );
    bridge(
        &mut case,
        ARRAYS,
        "Export Function f(values:borrow mutable Array<Int>) returns Int ignored=a::sortInPlace(values) Return a::sum(values) End function",
    );
    cases.push(case);

    // The replaced prefix is destroyed before the join returns its result.
    let mut case = fixture(
        "input-and-effect-order",
        &format!("{ARRAYS}{MATH}{TEXT}"),
        "v=[2,4,-2] f=\"a\" m1=\"b\" l=\"c\" r=t::join3(f,m1,l) total=a::sum(v) n=0 Read n Display r Yield m::gcd(total,n)",
        ok("abc\n2\n"),
        &[5, 6, 4, 3, 2, 1],
    );
    case.1 = b"+6\n999\n".to_vec();
    cases.push(case);

    let mut case = fixture(
        "shared-and-exclusive-unwind",
        BRIDGE,
        "v=[2147483647,1] t1=\"owned\" Display \"before\" Display b::f(v,t1) Yield 0",
        fault("R001", "before\n"),
        &[2, 1],
    );
    bridge(
        &mut case,
        ARRAYS,
        "Export Function f(values:borrow mutable Array<Int>, note:borrow Text) returns Int ignored=a::reverseInPlace(values) Return a::sumOfSquares(values) End function",
    );
    // The second square after reversal overflows on P32, while P64 can
    // represent both the projection and the total.
    case.0.want[1] = ok("before\n4611686014132420610\n0\n");
    cases.push(case);

    // Read a wide operand via stdin so the same source is accepted in both
    // frontends. The two earlier allocations must be freed on each profile.
    let mut case = fixture(
        "native-fault-during-exclusive-reborrow",
        BRIDGE,
        "v=[1,1] note=\"live\" n=0 Read n Set v[0] to n Display \"before\" ignored=b::f(v,note) Yield 0",
        fault("R001", "before\n"),
        &[2, 1],
    );
    bridge(
        &mut case,
        ARRAYS,
        "Export Function f(values:borrow mutable Array<Int>, note:borrow Text) returns Int moved=a::reverseInPlace(values) Return a::sumOfSquares(values) End function",
    );
    case.0.want[0] = fault("R003", "");
    case.1 = b"3037000500\n".to_vec();
    cases.push(case);
}

// Independent reference: divisibility over the full positive bounded range.
// This deliberately avoids Euclid, the algorithm the library uses.
fn gcd(first: i64, second: i64) -> i64 {
    (1..=first.abs().max(second.abs()))
        .rev()
        .find(|&factor| first % factor == 0 && second % factor == 0)
        .unwrap_or(0)
}

fn lines(values: impl IntoIterator<Item = i64>) -> String {
    values
        .into_iter()
        .map(|value| format!("{value}\n"))
        .collect()
}

// Seed 20020, wrapping LCG. Each caller invokes at least two checked-in
// sources through ordinary imports, and compares with Rust computations
// over independently generated inputs and expected bytes.
fn differential(cases: &mut Vec<Fixture>) {
    let mut state = 20020u32;
    let mut next = || {
        state = state.wrapping_mul(1664525).wrapping_add(1013904223);
        i64::from(state >> 16)
    };
    for number in 0..64 {
        let id = format!("seed-{number:02}");
        let length = 1 + next() % 7;
        let values = (0..length).map(|_| next() % 13 - 6).collect::<Vec<_>>();
        let target = next() % 13 - 6;
        let other = next() % 23 - 11;
        let sum: i64 = values.iter().sum();
        let mut sorted = values.clone();
        sorted.sort_unstable();
        let mut case = match number % 8 {
            0 => {
                let clamped = sum.clamp(target.min(other), target.max(other));
                fixture(
                    &id,
                    BRIDGE,
                    format!("v={values:?} Yield b::stat(v,{target},{other})"),
                    ok(lines([clamped])),
                    &[1],
                )
            }
            1 => {
                let first = sorted
                    .iter()
                    .position(|&value| value == target)
                    .map_or(-1, |i| i as i64);
                let count = sorted.iter().filter(|&&value| value == target).count() as i64;
                fixture(
                    &id,
                    &format!("{BRIDGE}{ARRAYS}"),
                    format!(
                        "v={values:?} Display b::sortSearch(v,{target}) For each value in v do Display value End for Yield a::count(v,{target})"
                    ),
                    ok(lines([first].into_iter().chain(sorted).chain([count]))),
                    &[1],
                )
            }
            2 => {
                let max = *values.iter().max().unwrap();
                let min = *values.iter().min().unwrap();
                fixture(
                    &id,
                    BRIDGE,
                    format!(
                        "v={values:?} Display b::reverseSpan(v) For each value in v do Display value End for Yield 0"
                    ),
                    ok(lines(
                        [max - min]
                            .into_iter()
                            .chain(values.iter().rev().copied())
                            .chain([0]),
                    )),
                    &[1],
                )
            }
            3 => {
                let first = if target % 2 == 0 { "雪" } else { "é" };
                let middle = format!("{target}");
                let last = if other % 3 == 0 { "" } else { "!" };
                let out = format!("{first}{middle}{last}");
                let drops = if last.is_empty() {
                    vec![4, 3, 2, 1]
                } else {
                    vec![4, 5, 3, 2, 1]
                };
                fixture(
                    &id,
                    &format!("{BRIDGE}{TEXT}"),
                    format!(
                        "first=\"{first}\" middle=\"{middle}\" last=\"{last}\" result=b::join(first,middle,last) Display result Display t::isEmpty(last) Yield b::boundedLength(result)"
                    ),
                    ok(format!(
                        "{out}\n{}\n{}\n",
                        last.is_empty(),
                        out.len().min(5)
                    )),
                    &drops,
                )
            }
            4 => {
                let flags = values.iter().map(|&value| value >= 0).collect::<Vec<_>>();
                let count = flags.iter().filter(|&&value| value).count() as i64;
                fixture(
                    &id,
                    &format!("{BRIDGE}{ARRAYS}"),
                    format!(
                        "v={flags:?} Display a::anyTrue(v) Display a::allTrue(v) Yield b::countGap(v,{target})"
                    ),
                    ok(format!(
                        "{}\n{}\n{}\n",
                        count != 0,
                        count == length,
                        (count - target).abs()
                    )),
                    &[1],
                )
            }
            5 => {
                let large = 50_000 + target;
                let expected = large * large + other * other;
                let mut case = fixture(
                    &id,
                    BRIDGE,
                    format!("v=[{large},{other}] Display {sum} Yield b::squareTotal(v)"),
                    ok(lines([sum, expected])),
                    &[1],
                );
                case.0.want[0] = fault("R001", &lines([sum]));
                case
            }
            6 => {
                let common = gcd(target, other);
                let multiple = if common == 0 {
                    0
                } else {
                    (target * other).abs() / common
                };
                fixture(
                    &id,
                    BRIDGE,
                    format!("v=[{target},{other}] Display b::common(v) Yield b::multiple(v)"),
                    ok(lines([common, multiple])),
                    &[1],
                )
            }
            _ => {
                let missing = number % 16 == 15;
                let first = values
                    .iter()
                    .position(|&value| value == target)
                    .map_or(-1, |i| i as i64);
                let want = if missing {
                    fault("R003", "reading\n")
                } else {
                    ok(format!("reading\n{first}\n"))
                };
                let mut case = fixture(
                    &id,
                    BRIDGE,
                    format!("v={values:?} Display \"reading\" n=0 Read n Yield b::find(v,n)"),
                    want,
                    &[1],
                );
                case.1 = if missing {
                    b"+\r\n".to_vec()
                } else {
                    format!("{target}\r\n").into_bytes()
                };
                case
            }
        };
        let bridge_source = match number % 8 {
            0 => {
                "Export Function stat(v:borrow Array<Int>,lo:Int,hi:Int) returns Int Return m::clamp(a::sum(v),hi,lo) End function"
            }
            1 => {
                "Export Function sortSearch(v:borrow mutable Array<Int>,n:Int) returns Int size=a::sortInPlace(v) Return a::indexOf(v,m::clamp(n,n,n)) End function"
            }
            2 => {
                "Export Function reverseSpan(v:borrow mutable Array<Int>) returns Int size=a::reverseInPlace(v) Return m::abs(a::maximumOr(v,0)-a::minimumOr(v,0)) End function"
            }
            3 => {
                "Export Function join(f:borrow Text,c:borrow Text,l:borrow Text) returns Text Return t::join3(f,c,l) End function Export Function boundedLength(v:borrow Text) returns Int Return m::min(5,byteLength(v)) End function"
            }
            4 => {
                "Export Function countGap(v:borrow Array<Bool>,n:Int) returns Int Return m::abs(a::countTrue(v)-n) End function"
            }
            5 => {
                "Export Function squareTotal(v:borrow Array<Int>) returns Int Return m::abs(a::sumOfSquares(v)) End function"
            }
            6 => {
                "Export Function common(v:borrow Array<Int>) returns Int Return m::gcd(a::minimumOr(v,0),a::maximumOr(v,0)) End function Export Function multiple(v:borrow Array<Int>) returns Int Return m::lcm(a::minimumOr(v,0),a::maximumOr(v,0)) End function"
            }
            _ => {
                "Export Function find(v:borrow Array<Int>,n:Int) returns Int Return a::indexOf(v,m::clamp(n,6,-6)) End function"
            }
        };
        let support = if number % 8 == 3 { TEXT } else { ARRAYS };
        bridge(&mut case, &format!("{support}{MATH}"), bridge_source);
        cases.push(case);
    }
}
