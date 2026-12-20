//! Repeatable inputs for the SYL-034 differential check.
use std::fmt::Write as _;

#[derive(Clone, Copy)]
pub enum Expectation {
    Production,
    Observe(&'static str),
    RangeError,
}

pub struct SourceCase {
    pub id: String,
    pub category: &'static str,
    pub source: String,
    pub expect: [Expectation; 2],
}

fn word(state: &mut u64) -> u64 {
    *state ^= *state << 13;
    *state ^= *state >> 7;
    *state ^= *state << 17;
    *state
}

fn expression(state: &mut u64, bindings: usize, depth: usize) -> String {
    let choice = word(state);
    if depth == 0 || choice.is_multiple_of(5) {
        if bindings > 0 && choice.is_multiple_of(3) {
            return format!("b{}", word(state) % u64::try_from(bindings).unwrap());
        }
        return (i64::try_from(word(state) % 43).unwrap() - 21).to_string();
    }
    let operator = ["+", " plus ", "/"][usize::try_from(choice % 3).unwrap()];
    let left = expression(state, bindings, depth - 1);
    let right = expression(state, bindings, depth - 1);
    format!("({left}{operator}{right})")
}

pub fn source_cases() -> Vec<SourceCase> {
    use Expectation::{Observe as O, Production as P, RangeError as G008};

    let mut state = 0x9e37_79b9_7f4a_7c15;
    let mut cases = Vec::new();
    for index in 0..64 {
        let count = usize::try_from(word(&mut state) % 5).unwrap();
        let mut source = String::new();
        for binding in 0..count {
            let initializer = expression(&mut state, binding, 2);
            match word(&mut state) % 3 {
                0 => write!(source, "b{binding}={initializer} ").unwrap(),
                1 => write!(source, "Let b{binding} = {initializer}.\r\n").unwrap(),
                _ => write!(source, "Let b{binding} be {initializer}\t").unwrap(),
            }
        }
        let result = expression(&mut state, count, 3);
        write!(source, "Yield {index} plus {result}.").unwrap();
        cases.push(SourceCase {
            id: format!("seed-{index:02}"),
            category: "seed",
            source,
            expect: [P, P],
        });
    }

    for (id, source, p32, p64) in [
        ("protocol-base", "a=(-1). Yield (a+7/3).", O("1"), O("1")),
        (
            "nested-origins",
            "Let a be ((-0))\r\nYield (((a)) plus ((-7/3))).",
            O("-2"),
            O("-2"),
        ),
        ("left-associative-div", "a=24 Yield (a/3/2)", O("4"), O("4")),
        (
            "p32-minimum",
            "Yield -2147483648",
            O("-2147483648"),
            O("-2147483648"),
        ),
        (
            "p32-maximum",
            "Yield 2147483647",
            O("2147483647"),
            O("2147483647"),
        ),
        (
            "p64-minimum",
            "Yield -9223372036854775808",
            G008,
            O("-9223372036854775808"),
        ),
        (
            "p64-maximum",
            "Yield 9223372036854775807",
            G008,
            O("9223372036854775807"),
        ),
        ("below-p32", "Yield -2147483649", G008, O("-2147483649")),
        ("above-p32", "Yield 2147483648", G008, O("2147483648")),
        ("below-p64", "Yield -9223372036854775809", G008, G008),
        ("above-p64", "Yield 9223372036854775808", G008, G008),
        (
            "p32-add-overflow",
            "Yield 2147483647+1",
            O("R001"),
            O("2147483648"),
        ),
        (
            "p32-add-underflow",
            "Yield -2147483648 plus -1",
            O("R001"),
            O("-2147483649"),
        ),
        (
            "p64-add-overflow",
            "Yield 9223372036854775807+1",
            G008,
            O("R001"),
        ),
        (
            "p64-add-underflow",
            "Yield -9223372036854775808+-1",
            G008,
            O("R001"),
        ),
        (
            "p32-min-div-minus-one",
            "Yield -2147483648/-1",
            O("R001"),
            O("2147483648"),
        ),
        (
            "p64-min-div-minus-one",
            "Yield -9223372036854775808/-1",
            G008,
            O("R001"),
        ),
        ("zero-divisor", "Yield 1/(1+-1)", O("R002"), O("R002")),
        (
            "left-overflow-first",
            "Yield (2147483647+1)+(1/0)",
            O("R001"),
            O("R002"),
        ),
        (
            "left-div-zero-first",
            "Yield (1/0)+(2147483647+1)",
            O("R002"),
            O("R002"),
        ),
        (
            "binding-overflow-first",
            "a=9223372036854775807+1 Yield 1/0",
            G008,
            O("R001"),
        ),
        (
            "binding-div-zero-first",
            "a=1/0 Yield 9223372036854775807+1",
            G008,
            O("R002"),
        ),
    ] {
        cases.push(SourceCase {
            id: id.into(),
            category: "focused",
            source: source.into(),
            expect: [p32, p64],
        });
    }

    for (id, source, value) in [
        ("source-2048-nodes-510", addition_source(2048, 255), "255"),
        ("bindings-169", binding_source(169), "1"),
    ] {
        cases.push(SourceCase {
            id: id.into(),
            category: "limit",
            source,
            expect: [O(value), O(value)],
        });
    }
    cases
}

pub fn addition_source(size: usize, terms: usize) -> String {
    let suffix = format!("Yield 1{}.", "+1".repeat(terms - 1));
    " ".repeat(size - suffix.len()) + &suffix
}

pub fn binding_source(count: usize) -> String {
    let mut source = String::new();
    for binding in 0..count {
        write!(source, "b{binding}=1 ").unwrap();
    }
    write!(source, "Yield b{}", count - 1).unwrap();
    source
}
