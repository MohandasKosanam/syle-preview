//! SYL-MEM-001, SYL-MEM-002, SYL-COMP-002, SYL-EXEC-001 and SYL-STD-003.
use std::collections::BTreeMap;

use super::project_cases::{Expected, Tree};

type Case = (Tree, Vec<u8>);

fn fixture(
    id: &str,
    source: &str,
    input: impl Into<Vec<u8>>,
    want: Expected,
    drops: &[i128],
) -> Case {
    (
        Tree {
            id: format!("interactive-{id}"),
            files: BTreeMap::from([("main.syl".into(), source.as_bytes().to_vec())]),
            want: [want.clone(), want],
            drops: drops.to_vec(),
            fail: 0,
        },
        input.into(),
    )
}

fn run(
    id: &str,
    src: &str,
    input: impl Into<Vec<u8>>,
    stdout: impl Into<String>,
    drops: &[i128],
) -> Case {
    fixture(id, src, input, Expected::Run("ok", stdout.into()), drops)
}

fn fault(
    id: &str,
    src: &str,
    input: impl Into<Vec<u8>>,
    code: &'static str,
    stdout: &str,
    drops: &[i128],
) -> Case {
    fixture(id, src, input, Expected::Run(code, stdout.into()), drops)
}

fn reject(id: &str, src: &str, code: &'static str) -> Case {
    fixture(id, src, b"", Expected::Reject("main.syl", code), &[])
}

const INT: &str = "Yield Match result Read line as Int End read with Ok number then number Error code then code End match";
const BOOL: &str = "Display Match result Read line as Bool End read with Ok answer then answer Error code then false End match Yield 0";
const INTEGER_RETRY: &str = "first=Read line as Int End read code=Match result first with Ok value then 0 Error problem then problem End match Read second as Int Display code, \"/\", second Yield second";
const TEXT_RETRY: &str = "first=Read line as Text End read code=Match result first with Ok value then 0 Error problem then problem End match Read second as Text Display code, \"/\", second Yield byteLength(second)";
const TEXT_CODE: &str = "Yield Match result Read line as Text End read with Ok value then byteLength(value) Error code then -code End match";
const TEXT_DISPLAY: &str = "Read value as Text Display \"[\", value, \"]\" Yield byteLength(value)";
const BOOL_CODE: &str = "parsed=Read line as Bool End read Yield Match result parsed with Ok answer then if answer then 100 else 200 Error code then code End match";
const RETURN_READ: &str =
    "Function request() returns Result<Text> Return Read line as Text End read End function ";

#[allow(dead_code)] // This module is also compiled in the accounting harness.
pub fn cases() -> Vec<Case> {
    let mut cases = vec![
        run(
            "required-scalars",
            "Read one as Int Read two as Bool Display one, \":\", two Yield one",
            b"\t-17 \r\ntrue\n",
            "-17:true\n-17\n",
            &[],
        ),
        run(
            "mixed-legacy-first",
            "value=0 Read value as=7 Read flag as Bool Read name as Text Read other as Int Display name, flag, as Yield value+other",
            b"9\ntrue\nx\r\n12",
            "xtrue7\n21\n",
            &[1],
        ),
        run(
            "mixed-required-first",
            "Read x as Int y=0 Read y Display x, \"/\", y Yield 0",
            b"+10\n-20\n",
            "10/-20\n0\n",
            &[],
        ),
        run(
            "contextual-call",
            "Function Read(line:Int) returns Int Return line End function line=8 read=9 Yield Read(line)+read",
            b"",
            "17\n",
            &[],
        ),
        run("bool-false-final", BOOL, b"false", "false\n0\n", &[]),
        run("bool-false-report", BOOL_CODE, b"false\r\n", "200\n", &[]),
        run("bool-case", BOOL_CODE, b"True\n", "1\n", &[]),
        run("bool-no-trim", BOOL_CODE, b" true\t\n", "1\n", &[]),
        run("bool-missing", BOOL_CODE, b"", "2\n", &[]),
        run("int-missing", INT, b"", "2\n", &[]),
        run("int-empty", INT, b"\n", "1\n", &[]),
        run("int-range-p64", INT, b"9223372036854775808\n", "3\n", &[]),
        run(
            "int-range-negative",
            INT,
            b"-9223372036854775809",
            "3\n",
            &[],
        ),
        run(
            "int-invalid-wins-range",
            INT,
            b"99999999999999999999999x\n",
            "1\n",
            &[],
        ),
        run("int-valid-nondecimal", INT, "１２\n".as_bytes(), "1\n", &[]),
        run("int-invalid-utf8", INT, b"1\xff\n", "5\n", &[]),
        run("int-bare-cr", INTEGER_RETRY, b"2\r3\n4\n", "1/4\n4\n", &[]),
        run("text-empty", TEXT_DISPLAY, b"\r\n", "[]\n0\n", &[1]),
        run(
            "text-preserve-bytes",
            TEXT_DISPLAY,
            " \té\u{301}\r\u{0}🍵 \t\r\n".as_bytes(),
            "[ \té\u{301}\r\u{0}🍵 \t]\n14\n",
            &[1],
        ),
        run(
            "text-final",
            TEXT_DISPLAY,
            "\tह😀\r".as_bytes(),
            "[\tह😀\r]\n9\n",
            &[1],
        ),
        run("text-true-eof", TEXT_CODE, b"", "-2\n", &[]),
        run(
            "text-charset-scalar-boundary",
            TEXT_DISPLAY,
            "\u{7f}\u{80}\u{7ff}\u{800}\u{d7ff}\u{e000}\u{ffff}\u{10000}\u{10ffff}\n".as_bytes(),
            "[\u{7f}\u{80}\u{7ff}\u{800}\u{d7ff}\u{e000}\u{ffff}\u{10000}\u{10ffff}]\n25\n",
            &[1],
        ),
        run(
            "text-ignore-bom-convention",
            TEXT_DISPLAY,
            "\u{feff}x\n".as_bytes(),
            "[\u{feff}x]\n4\n",
            &[1],
        ),
        run(
            "display-literals",
            "Display \"one\", \"\", \"three\". Display \"\" Yield 0",
            b"",
            "onethree\n\n0\n",
            &[],
        ),
        run(
            "display-order",
            "Function echo(n:Int) returns Int Display \"effect\", n Return n End function Display \"prefix\", echo(1), echo(2), \"done\" Yield 5",
            b"",
            "prefixeffect1\n1effect2\n2done\n5\n",
            &[],
        ),
        run(
            "display-read-after-prefix",
            "Display \"value=\", Match result Read line as Int End read with Ok n then n Error code then -code End match, \"!\" Yield 0",
            b"4\n",
            "value=4!\n0\n",
            &[],
        ),
        run(
            "lazy-read-skipped",
            "val=if false then Match result Read line as Int End read with Ok n then n Error code then -code End match else 5 Read x as Int Display val, \"/\", x Yield x",
            b"6\n",
            "5/6\n6\n",
            &[],
        ),
        run(
            "legacy-only-as-name",
            "x=0 Read x as=7 Yield x+as",
            b"3\n",
            "10\n",
            &[],
        ),
        fault(
            "required-missing",
            "Display \"before\" Read x as Text Yield 0",
            b"",
            "R003",
            "before\n",
            &[],
        ),
        fault(
            "required-utf8",
            "Read x as Text Yield 0",
            b"\xff\n",
            "R003",
            "",
            &[],
        ),
        fault(
            "required-bool",
            "Read x as Bool Display x Yield 0",
            b"TRUE\n",
            "R003",
            "",
            &[],
        ),
        fault(
            "later-operand-fault",
            "Read value as Text Display \"owner=\", value, \":\", 3/0, \"never\" Yield 0",
            b"hello\n",
            "R002",
            "owner=hello:",
            &[1],
        ),
        reject(
            "bound-duplicate",
            "Read x as Text Read x as Bool Yield 0",
            "G009",
        ),
        reject(
            "bound-shadow",
            "x=1 If true then Read x as Int End if Yield x",
            "G009",
        ),
        reject(
            "bound-scope",
            "Repeat 1 do Read x as Int End repeat Yield x",
            "G001",
        ),
        reject(
            "bound-unsupported-type",
            "Read x as Array<Int> Yield 0",
            "G006",
        ),
        reject("missing-as-type", "Read x as", "G006"),
        reject(
            "expression-unsupported-type",
            "outcome=Read line as Array<Int> End read Yield 0",
            "G006",
        ),
        reject(
            "read-expression-delimiter",
            "outcome=Read line as Int End banana Yield 0",
            "G006",
        ),
        reject("comma-missing-operand", "Display \"x\", Yield 0", "G004"),
        reject(
            "display-tagged",
            "a=Read line as Int End read Display \"tag\", a Yield 0",
            "G005",
        ),
        reject(
            "use-after-owned-match",
            "answer=Read line as Text End read size=Match result answer with Ok text then byteLength(text) Error code then 0 End match Yield Match result answer with Ok text then 0 Error code then code End match",
            "G015",
        ),
    ];
    let mut p32 = run(
        "int-profile-range",
        INT,
        b"2147483648\n",
        "2147483648\n",
        &[],
    );
    p32.0.want[0] = Expected::Run("ok", "3\n".into());
    cases.push(p32);
    let mut p32_negative = run(
        "int-profile-minimum",
        INT,
        b"-2147483648\n",
        "-2147483648\n",
        &[],
    );
    p32_negative.0.want[0] = Expected::Run("ok", "-2147483648\n".into());
    cases.push(p32_negative);
    let mut p64_min = run(
        "int-p64-minimum",
        INT,
        b"-9223372036854775808",
        "-9223372036854775808\n",
        &[],
    );
    p64_min.0.want[0] = Expected::Run("ok", "3\n".into());
    cases.push(p64_min);
    let mut p64_max = run(
        "int-p64-maximum",
        INT,
        b"9223372036854775807\n",
        "9223372036854775807\n",
        &[],
    );
    p64_max.0.want[0] = Expected::Run("ok", "3\n".into());
    cases.push(p64_max);

    for (id, bytes) in [
        ("overlong-encoding", &b"\xc0\xaf"[..]),
        ("surrogate-encoding", &b"\xed\xa0\x80"[..]),
        ("above-unicode", &b"\xf4\x90\x80\x80"[..]),
        ("stray-continuation", &b"\x80"[..]),
        ("truncated-encoding", &b"\xe2\x82"[..]),
        ("invalid-leading", &b"\xf5\x80\x80\x80"[..]),
    ] {
        let mut input = vec![b'a'; 511];
        input.extend_from_slice(bytes);
        input.extend_from_slice(b"\r\nok");
        cases.push(run(id, TEXT_RETRY, input, "5/ok\n2\n", &[1]));
    }
    cases.push(run(
        "max-int-crlf",
        INT,
        format!("{}1\r\n", " ".repeat(4095)),
        "1\n",
        &[],
    ));
    cases.push(run(
        "int-overlong-drains",
        INTEGER_RETRY,
        format!("{}7\r\n9\n", "9".repeat(4600)),
        "4/9\n9\n",
        &[],
    ));
    cases.push(run("int-overlong-eof", INT, vec![b'9'; 4097], "4\n", &[]));
    cases.push(run(
        "max-bool-invalid",
        BOOL_CODE,
        format!("true{}\r\n", " ".repeat(4092)),
        "1\n",
        &[],
    ));
    cases.push(run(
        "bool-overlong",
        BOOL_CODE,
        format!("true{}\r\n", " ".repeat(4093)),
        "4\n",
        &[],
    ));
    cases.push(run(
        "max-text-crlf",
        TEXT_CODE,
        format!("{}\r\n", "😀".repeat(16384)),
        "65536\n",
        &[1],
    ));
    cases.push(run(
        "max-text-bare-cr-eof",
        TEXT_CODE,
        format!("{}\r", "x".repeat(65535)),
        "65536\n",
        &[1],
    ));
    cases.push(run(
        "text-overlong-drains",
        TEXT_RETRY,
        format!("{}\r\nok", "a".repeat(65537)),
        "4/ok\n2\n",
        &[1],
    ));
    let mut invalid_overlong = vec![0xff];
    invalid_overlong.extend(vec![b'a'; 65536]);
    cases.push(run(
        "text-overlong-wins-encoding",
        TEXT_CODE,
        invalid_overlong,
        "-4\n",
        &[],
    ));
    cases.extend(seeded());
    cases.extend(accounted());
    cases
}

fn seeded() -> Vec<Case> {
    const SOURCE: &str = "whole=Read line as Int End read number=Match result whole with Ok value then value Error code then -code End match flag=Read line as Bool End read truth=Match result flag with Ok value then if value then 8 else 9 Error code then -code End match Read text as Text Display number, \"/\", truth, \":\", text Yield scalarLength(text)";
    let mut word = 0x6484_e7a1u32;
    (0..64)
        .map(|i| {
            word = word.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let value = (word % 2_000_001) as i64 - 1_000_000;
            let end = if word & 0x10000 != 0 { "\r\n" } else { "\n" };
            let (number, expected_number) = match i % 4 {
                0 => (format!("\t{value:+} "), value),
                1 => (format!("{value}x"), -1),
                2 => ("18446744073709551616".into(), -3),
                _ => (String::new(), -1),
            };
            let (boolean, expected_bool) = match (word >> 24) % 4 {
                0 => ("true", 8),
                1 => ("false", 9),
                2 => (" true", -1),
                _ => ("FALSE", -1),
            };
            let text = format!(" {i}:λ\t🍵{}\r!", if i % 2 == 0 { "e\u{301}" } else { "é" });
            let final_end = if word & 0x40000 != 0 { end } else { "" };
            let input = format!("{number}{end}{boolean}{end}{text}{final_end}");
            let output = format!(
                "{expected_number}/{expected_bool}:{text}\n{}\n",
                text.chars().count()
            );
            run(&format!("seed-{i:02}"), SOURCE, input, output, &[1])
        })
        .collect()
}

pub fn accounted() -> Vec<Case> {
    let mut scenarios = vec![
        run(
            "account-drop-order",
            "Read first as Text Read second as Text Display first, second, first Yield 0",
            b"a\nb\n",
            "aba\n0\n",
            &[2, 1],
        ),
        run(
            "account-borrow",
            "Function see(value:borrow Text) returns Int Display \"inside=\", value, \":\", value Return byteLength(value) End function Read line as Text Display see(line), \"/\", line Yield 0",
            b"ok\n",
            "inside=ok:ok\n2/ok\n0\n",
            &[1],
        ),
        run(
            "account-match-owner",
            "outcome=Read line as Text End read size=Match result outcome with Ok text then scalarLength(text) Error code then -code End match Display \"length=\", size Yield size",
            "é😀\n".as_bytes(),
            "length=2\n2\n",
            &[1],
        ),
        run(
            "account-return-owner",
            &format!(
                "{RETURN_READ}item=request() Yield Match result item with Ok text then byteLength(text) Error code then -code End match"
            ),
            b"x\r\n",
            "1\n",
            &[1],
        ),
        run(
            "account-return-error",
            &format!(
                "{RETURN_READ}item=request() Yield Match result item with Ok text then byteLength(text) Error code then -code End match"
            ),
            b"\xff\n",
            "-5\n",
            &[],
        ),
        run(
            "account-discard-owner",
            "value=Read line as Text End read Yield 0",
            b"a\n",
            "0\n",
            &[1],
        ),
        run(
            "account-discard-error",
            "value=Read line as Text End read Yield 0",
            b"",
            "0\n",
            &[],
        ),
        run(
            "account-loop-owner",
            "Repeat 2 do Read value as Text Display \"=>\", value Continue loop End repeat Yield 0",
            b"a\nb\n",
            "=>a\n=>b\n0\n",
            &[1, 2],
        ),
        run(
            "account-temp-fragment",
            "Read value as Text Display reverseText(value), \"/\", value Yield 0",
            "\u{1f363}a\n".as_bytes(),
            "a🍣/🍣a\n0\n",
            &[2, 1],
        ),
        run(
            "account-array-context",
            "items=[Match result Read line as Int End read with Ok n then n Error code then -code End match] Display \"item=\", items[0] Yield length(items)",
            b"+4\n",
            "item=4\n1\n",
            &[1],
        ),
        fault(
            "account-prior-owner-fault",
            "Read first as Text Display first, \"=\" Read second as Int Yield second",
            b"keep\nbad\n",
            "R003",
            "keep=\n",
            &[1],
        ),
        fault(
            "account-temp-fragment-fault",
            "Read value as Text Display reverseText(value), 3/0 Yield 0",
            b"abc\n",
            "R002",
            "cba",
            &[2, 1],
        ),
    ];
    for (id, source) in [
        (
            "plain",
            "Read earlier as Text Display \"input\", earlier Read next as Text Yield byteLength(next)",
        ),
        (
            "result",
            "Read earlier as Text Display \"input\", earlier result=Read line as Text End read Yield Match result result with Ok text then byteLength(text) Error code then -code End match",
        ),
    ] {
        let mut item = fault(
            &format!("account-allocation-{id}"),
            source,
            b"!\nnext\n",
            "R006",
            "input!\n",
            &[1],
        );
        item.0.fail = 2;
        scenarios.push(item);
    }
    let mut loan = fault(
        "account-active-loan-failure",
        "Function take(prior:borrow Text, outcome:Result<Text>) returns Int Return byteLength(prior) End function Read earlier as Text Display \"ready\" Yield take(earlier, Read line as Text End read)",
        b"!\nnext\n",
        "R006",
        "ready\n",
        &[1],
    );
    loan.0.fail = 2;
    scenarios.push(loan);
    scenarios
}

#[allow(dead_code)] // This module is also compiled in the accounting harness.
pub fn demonstrations() -> Vec<Case> {
    let mut data = vec![
        run(
            "demo-match",
            include_str!("../../examples/evolution/interactive/text-match.syl"),
            "été marks\r\nmarks\n",
            "Enter a line, then a search term\nFirst scalar index: 4\nExact match: false\n0\n",
            &[2, 1],
        ),
        run(
            "demo-palindrome",
            include_str!("../../examples/evolution/interactive/palindrome.syl"),
            "été\n",
            "Enter text to test\nété is a palindrome: true\n0\n",
            &[1],
        ),
        run(
            "demo-calculator",
            include_str!("../../examples/evolution/interactive/calculator.syl"),
            b"-7\n*\n6\n",
            "Enter an integer, an operator (+ - * /), and an integer\n-7 * 6 = -42\n0\n",
            &[5, 4, 3, 2, 1],
        ),
        run(
            "demo-boolean",
            include_str!("../../examples/evolution/interactive/boolean.syl"),
            b"true\r\n",
            "Enter true or false\nAccepted: true\n0\n",
            &[],
        ),
        run(
            "demo-boolean-invalid",
            include_str!("../../examples/evolution/interactive/boolean.syl"),
            b"yes\n",
            "Enter true or false\nInvalid Boolean input (code 1)\n1\n",
            &[],
        ),
        run(
            "demo-reverse",
            include_str!("../../examples/evolution/interactive/reverse.syl"),
            "a😀é",
            "Enter text to reverse\nOriginal: a😀é\nReversed by Unicode scalar: é😀a\n3\n",
            &[2, 1],
        ),
        run(
            "demo-retry",
            include_str!("../../examples/evolution/interactive/retry.syl"),
            b"oops\n99999999999999999999999\n-42\n",
            "Enter an integer\nInvalid integer (code 1). Try again\nInvalid integer (code 3). Try again\nAccepted: -42\n0\n",
            &[],
        ),
    ];
    let array = |id, input, stdout, drops: &[i128]| {
        let mut case = run(
            id,
            include_str!("../../examples/evolution/modules/interactive-array.syl"),
            input,
            stdout,
            drops,
        );
        for (name, source) in [
            (
                "sort.syl",
                include_str!("../../examples/evolution/modules/sort.syl"),
            ),
            (
                "search.syl",
                include_str!("../../examples/evolution/modules/search.syl"),
            ),
        ] {
            case.0.files.insert(name.into(), source.as_bytes().to_vec());
        }
        case
    };
    data.push(array("demo-array", &b"5\n3\n-1\n3\n2\n0\n3\n"[..],
        "Enter a count from 0 to 4096\nEnter 5 integers, one per line, then the search target\nSorted count: 5\n0: -1\n1: 0\n2: 2\n3: 3\n4: 3\nFirst matching index: 3\n0\n", &[1]));
    data.push(array(
        "demo-array-bound",
        &b"4097\n"[..],
        "Enter a count from 0 to 4096\nInvalid array length\n1\n",
        &[],
    ));
    let mut mission = run(
        "demo-mission",
        include_str!("../../examples/evolution/declarative/mission/interactive.syl"),
        "été\ntrue\n42\n75\n84\n",
        "Enter the course name, merit flag, and three marks\nCourse été (palindrome: true)\nPassing: 2 of 3; points: 159\nAward: 15; settled cost: 181\n355\n",
        &[4, 3, 2, 1],
    );
    for (name, source) in [
        (
            "rules.syl",
            include_str!("../../examples/evolution/declarative/mission/rules.syl"),
        ),
        (
            "structured-rules.syl",
            include_str!("../../examples/evolution/declarative/mission/structured-rules.syl"),
        ),
        (
            "mutable-rules.syl",
            include_str!("../../examples/evolution/declarative/mission/mutable-rules.syl"),
        ),
    ] {
        mission
            .0
            .files
            .insert(name.into(), source.as_bytes().to_vec());
    }
    data.push(mission);
    data
}
