use std::fmt::Write as _;

pub struct Fixture {
    pub id: String,
    pub source: Vec<u8>,
    pub native: bool,
}

pub fn corpus() -> Vec<Fixture> {
    let original = include_str!("../../examples/evolution/bootstrap/scan-tape.syl");
    let start = original.find("Function isDigit").unwrap();
    let end = original.find("Function wordEnd").unwrap();
    let helpers = format!(
        "{}\nYield if isDigit(55) and isWordStart(95) and not isWordStart(55) then 1 else 0",
        &original[start..end]
    );

    let focused = [
        ("actual-scanner-helpers", helpers.as_str()),
        (
            "forward-recursion",
            "Function first(n: Int) returns Int Return second(n) End function\nFunction second(n: Int) returns Int Return if n <= 0 then 1 else n * first(n - 1) End function\nYield first(5)",
        ),
        (
            "recursion-limit",
            "Function again() returns Int Return again() End function Yield again()",
        ),
        (
            "mutation",
            "Function flag(n: Int, b: Bool) returns Int x=n Set x to x*3 Return if b then (x) else -x End function. Yield flag(4, false)",
        ),
        (
            "lazy-other-fault",
            "Function bad() returns Int Return 1/0 End function Yield if true || (bad() == 1) then 7 else 1/0",
        ),
        (
            "argument-order",
            "Function keep(a: Int,b: Int) returns Int Return a End function Yield keep(1/0, 9223372036854775807+1)",
        ),
        ("p64-minimum", "Yield -9223372036854775808"),
        ("p32-minimum", "Yield -2147483648"),
        ("negated-limit", "Yield -(-2147483648)"),
        (
            "boolean-equality",
            "Function same(a: Bool,b: Bool) returns Bool Return a == b End function Yield if same(false,false) && !false then 9 else 8",
        ),
        ("symbolic-division", "Yield (40/-5) / 2 + -7%2"),
        (
            "line-endings",
            "Function pick(x: Int) returns Int\r\n\tReturn (x plus 1)\r\nEnd function.\r\nLet n be pick(40). Yield n",
        ),
        (
            "zero-arg-branch",
            "Function choice() returns Bool Return if false then (4/0 == 0) else true End function. Yield if choice() then 6 else 0",
        ),
        ("p32-overflow", "Yield 2147483647 + 1"),
    ];
    let mut cases: Vec<_> = focused
        .into_iter()
        .map(|(id, source)| Fixture {
            id: id.into(),
            source: source.as_bytes().to_vec(),
            native: true,
        })
        .collect();
    let mut state = 0x35a9_1d70u32;
    for index in 0..64 {
        let mut next = || {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            state >> 12
        };
        let a = i64::from(next() % 201) - 100;
        let b = i64::from(next() % 201) - 100;
        let factor = next() % 7 + 1;
        let div = next() % 9;
        let pred = ["<", "<=", ">", ">=", "==", "!="][next() as usize % 6];
        let bool_word = ["and", "or", "&&", "||"][next() as usize % 4];
        let arithmetic = ["+", "-", "*", "/", "%"][next() as usize % 5];
        let mut source = "Function predicate(left: Int, right: Int) returns Bool\n".to_owned();
        writeln!(
            source,
            "Return (left {pred} right) {bool_word} not ((left + right) == 11) End function"
        )
        .unwrap();
        writeln!(source, "Function compute(value: Int, divisor: Int) returns Int local = (value * {factor}) Set local to local {arithmetic} divisor Return local End function").unwrap();
        writeln!(source, "Let left = {a}. Let right be {b}. Yield if predicate(left,right) then compute(left, {div}) else compute(right, {div})").unwrap();
        cases.push(Fixture {
            id: format!("seed-{index:02}"),
            source: source.into_bytes(),
            native: false,
        });
    }
    cases
}
