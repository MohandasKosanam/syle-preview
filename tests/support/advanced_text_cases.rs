//! SYL-LANG-003, SYL-GRAM-001, SYL-GRAM-002, SYL-COMP-002, SYL-MEM-002 and SYL-EXEC-001.
//! Case outcomes and cleanup order are specified before source compilation.
use super::project_cases::{Expected, Tree};
use std::collections::BTreeMap;

pub type Case = (Tree, Vec<u8>);

fn case(
    id: impl Into<String>,
    source: impl AsRef<[u8]>,
    expected: Expected,
    drops: &[i128],
) -> Case {
    (
        Tree {
            id: id.into(),
            files: BTreeMap::from([("main.syl".into(), source.as_ref().to_vec())]),
            want: [expected.clone(), expected],
            drops: drops.to_vec(),
            fail: 0,
        },
        Vec::new(),
    )
}

fn run(
    id: impl Into<String>,
    source: impl AsRef<[u8]>,
    stdout: impl Into<String>,
    drops: &[i128],
) -> Case {
    case(id, source, Expected::Run("ok", stdout.into()), drops)
}

fn reject(id: impl Into<String>, source: impl AsRef<[u8]>, code: &'static str) -> Case {
    case(id, source, Expected::Reject("main.syl", code), &[])
}

fn fault(
    id: &str,
    source: impl AsRef<[u8]>,
    code: &'static str,
    stdout: &str,
    drops: &[i128],
    fail: usize,
) -> Case {
    let mut fixture = case(id, source, Expected::Run(code, stdout.into()), drops);
    fixture.0.fail = fail;
    fixture
}

fn module(mut fixture: Case, lib: &str) -> Case {
    fixture
        .0
        .files
        .insert("lib.syl".into(), lib.as_bytes().to_vec());
    fixture
}

// Encode Syle literal syntax independently of the compiler lexer.
fn literal(value: &str) -> String {
    let mut source = String::from("\"");
    for scalar in value.chars() {
        match scalar {
            '"' => source.push_str("\\\""),
            '\\' => source.push_str("\\\\"),
            '\n' => source.push_str("\\n"),
            '\t' => source.push_str("\\t"),
            _ => source.push(scalar),
        }
    }
    source.push('"');
    source
}

const PICK: &str = "Match option position with Some index then index None then -1 End match";
const PICK_OTHER: &str = "Match option other with Some index then index None then -1 End match";

#[allow(dead_code)]
fn text_values(cases: &mut Vec<Case>) {
    for (id, value, count, bytes) in [
        ("empty", "", 0, 0),
        ("ascii", "Hello", 5, 5),
        ("two-byte", "é", 1, 2),
        ("three-byte", "界", 1, 3),
        ("four-byte", "🧪", 1, 4),
        ("decomposed", "e\u{301}", 2, 3),
        ("zwj", "👩\u{200d}🚀", 3, 11),
        ("flag", "🇮🇳", 2, 8),
        ("mixed", "aé界🧪", 4, 10),
        ("escaped", "\n\t\"\\", 4, 4),
    ] {
        cases.push(run(
            format!("text-length-{id}"),
            format!(
                "item={} Display scalarLength(item) Yield byteLength(item)",
                literal(value)
            ),
            format!("{count}\n{bytes}\n"),
            &[1],
        ));
    }
    for (id, value, index, answer) in [
        ("empty", "", 0, -1),
        ("ascii-last", "ab", 1, 98),
        ("ascii-max", "~", 0, 126),
        ("two-byte-min-noncontrol", "a\u{a0}", 1, 160),
        ("two-byte-max", "\u{7ff}", 0, 2047),
        ("three-byte-min", "\u{800}", 0, 2048),
        ("before-surrogates", "\u{d7ff}", 0, 55295),
        ("after-surrogates", "\u{e000}", 0, 57344),
        ("three-byte-max", "\u{ffff}", 0, 65535),
        ("four-byte-min", "\u{10000}", 0, 65536),
        ("max-scalar", "\u{10ffff}", 0, 1114111),
        ("combining", "e\u{301}", 1, 769),
        ("emoji-last", "aé界🧪", 3, 129514),
        ("past-end", "é🧪", 2, -1),
        ("negative", "x", -1, -1),
        ("target-min", "x", -2147483648, -1),
        ("common-max", "x", 2147483647, -1),
        ("escaped-tab", "\t", 0, 9),
    ] {
        cases.push(run(
            format!("text-point-{id}"),
            format!(
                "item={} position=codePointAt(item,{index}) Yield {PICK}",
                literal(value)
            ),
            format!("{answer}\n"),
            &[1],
        ));
    }
    for (id, index) in [("target-wide-min", i64::MIN), ("target-wide-max", i64::MAX)] {
        let mut fixture = run(
            format!("text-point-{id}"),
            format!("item=\"x\" position=codePointAt(item,{index}) Yield {PICK}"),
            "-1\n",
            &[1],
        );
        fixture.0.want[0] = Expected::Reject("main.syl", "G008");
        cases.push(fixture);
    }
    for (id, value, reversed) in [
        ("empty", "", ""),
        ("ascii", "abc", "cba"),
        ("mixed", "aé界🧪", "🧪界éa"),
        ("combining", "e\u{301}", "\u{301}e"),
        ("zwj", "👩\u{200d}🚀", "🚀\u{200d}👩"),
        ("flag", "🇮🇳", "🇳🇮"),
        ("escapes", "\t\n\"\\", "\\\"\n\t"),
    ] {
        cases.push(run(
            format!("text-reverse-{id}"),
            format!(
                "item={} other=reverseText(item) Display other Display item Yield 0",
                literal(value)
            ),
            format!("{reversed}\n{value}\n0\n"),
            &[2, 1],
        ));
    }
    for (id, value, answer) in [
        ("empty", "", true),
        ("single", "界", true),
        ("odd-ascii", "MADAM", true),
        ("even-ascii", "ABBA", true),
        ("multibyte", "été", true),
        ("supplementary", "🧪界🧪", true),
        ("nonpalindrome", "Hello", false),
        ("no-case-fold", "Aa", false),
        ("no-normalization", "ée\u{301}", false),
        ("no-trimming", " aba", false),
        ("no-punctuation-filter", "a!?a", false),
    ] {
        cases.push(run(
            format!("text-palindrome-{id}"),
            format!(
                "item={} Display isPalindrome(item) Yield scalarLength(item)",
                literal(value)
            ),
            format!("{answer}\n{}\n", value.chars().count()),
            &[1],
        ));
    }
    for (id, hay, needle, answer) in [
        ("ascii", "Hello World", "World", 6),
        ("multibyte-prefix", "aé界", "界", 2),
        ("supplementary-prefix", "🧪é界", "é界", 1),
        ("empty-pattern", "éa", "", 0),
        ("both-empty", "", "", 0),
        ("empty-haystack", "", "é", -1),
        ("missing", "hello", "bye", -1),
        ("long-pattern", "é", "éé", -1),
        ("overlap-first", "abababa", "ababa", 0),
        ("fallback", "aaaaba", "aaba", 2),
        ("multibyte-fallback", "ééé界é", "éé界", 1),
        ("start-inside-grapheme", "e\u{301}", "\u{301}", 1),
        ("no-normalization", "é", "e\u{301}", -1),
        ("no-case-fold", "A", "a", -1),
        ("no-trimming", "abc", "bc ", -1),
    ] {
        cases.push(run(
            format!("text-search-{id}"),
            format!(
                "hay={} needle={} position=textIndexOf(hay,needle) Yield {PICK}",
                literal(hay),
                literal(needle)
            ),
            format!("{answer}\n"),
            &[2, 1],
        ));
    }
    cases.push(run(
        "text-equality-unchanged",
        "left=\"é\" right=\"e\u{301}\" Display textEquals(left,right) Display byteLength(left) Yield byteLength(right)",
        "false\n2\n3\n",
        &[2, 1],
    ));
    cases.push(run(
        "text-option-copy-survives-next-call",
        format!("item=\"é\" position=codePointAt(item,0) other=codePointAt(item,1) Display {PICK_OTHER} Yield {PICK}"),
        "-1\n233\n",
        &[1],
    ));
    cases.push(run(
        "text-option-result-survives-search",
        format!("hay=\"aé\" needle=\"é\" position=textIndexOf(hay,needle) other=codePointAt(hay,0) Display {PICK_OTHER} Yield {PICK}"),
        "97\n1\n",
        &[2, 1],
    ));
}

#[allow(dead_code)]
fn text_boundaries(cases: &mut Vec<Case>) {
    let maximum = format!("{}界🧪", "a".repeat(65_529));
    cases.push(run(
        "text-max-scalar-indexes",
        format!("item={} position=codePointAt(item,65530) other=codePointAt(item,65531) Display {PICK_OTHER} Display {PICK} Display scalarLength(item) Yield byteLength(item)", literal(&maximum)),
        "-1\n129514\n65531\n65536\n",
        &[1],
    ));
    let wide = "🧪".repeat(16_384);
    cases.push(run(
        "text-max-reversal",
        format!("item={} other=reverseText(item) Display textEquals(item,other) Display isPalindrome(other) Display scalarLength(other) Yield byteLength(item)", literal(&wide)),
        "true\ntrue\n16384\n65536\n",
        &[2, 1],
    ));
    cases.push(reject(
        "text-oversize-literal",
        format!(
            "item={} Yield scalarLength(item)",
            literal(&(maximum + "x"))
        ),
        "C001",
    ));
    cases.push(reject(
        "text-surrogate-utf8",
        b"item=\"\xed\xa0\x80\" Yield scalarLength(item)",
        "G007",
    ));
    cases.push(reject(
        "text-above-maximum-scalar-utf8",
        b"item=\"\xf4\x90\x80\x80\" Yield scalarLength(item)",
        "G007",
    ));
    cases.push(reject(
        "text-raw-c1-control",
        "item=\"\u{80}\" Yield scalarLength(item)",
        "G014",
    ));
    for (id, source, code) in [
        ("length-type", "Yield scalarLength(3)", "G005"),
        ("length-arity", "Yield scalarLength()", "G005"),
        ("length-temporary", "Yield scalarLength(\"tmp\")", "G017"),
        (
            "point-index-type",
            "item=\"x\" position=codePointAt(item,true) Yield 0",
            "G005",
        ),
        (
            "point-arity",
            "item=\"x\" position=codePointAt(item) Yield 0",
            "G005",
        ),
        (
            "point-cannot-yield-option",
            "item=\"x\" Yield codePointAt(item,0)",
            "G005",
        ),
        (
            "reverse-temporary",
            "copy=reverseText(\"tmp\") Yield 0",
            "G017",
        ),
        (
            "reverse-computed-temporary",
            "item=\"x\" copy=reverseText(clone(item)) Yield 0",
            "G017",
        ),
        (
            "search-temporary-pattern",
            "hay=\"x\" position=textIndexOf(hay,\"x\") Yield 0",
            "G017",
        ),
        (
            "search-temporary-haystack",
            "needle=\"x\" position=textIndexOf(\"x\",needle) Yield 0",
            "G017",
        ),
        (
            "search-wrong-argument",
            "hay=\"x\" position=textIndexOf(hay,4) Yield 0",
            "G005",
        ),
        (
            "palindrome-type",
            "Display isPalindrome(42) Yield 0",
            "G005",
        ),
        (
            "palindrome-temporary",
            "Display isPalindrome(\"x\") Yield 0",
            "G017",
        ),
        (
            "palindrome-moved",
            "item=\"x\" moved=item Display isPalindrome(item) Yield 0",
            "G017",
        ),
        (
            "conditional-move",
            "item=\"x\" If false then moved=item End if Yield scalarLength(item)",
            "G017",
        ),
    ] {
        cases.push(reject(format!("text-reject-{id}"), source, code));
    }
    let parameters = (1..64)
        .map(|index| format!("p{index}:Int"))
        .collect::<Vec<_>>()
        .join(",");
    let zeroes = vec!["0"; 63].join(",");
    cases.push(run(
        "text-abi-64-parameters",
        format!("Function wide(item:borrow Text,{parameters}) returns Option<Int> Return codePointAt(item,p63) End function value=\"é\" position=wide(value,{zeroes}) Yield {PICK}"),
        "233\n",
        &[1],
    ));
    cases.push(reject(
        "text-abi-65-parameters",
        format!("Function wide(item:borrow Text,{parameters},p64:Int) returns Option<Int> Return codePointAt(item,p64) End function Yield 0"),
        "C001",
    ));
}

pub fn accounted() -> Vec<Case> {
    let mut fixtures = vec![
        run(
            "text-account-read-only",
            format!(
                "src=\"aéa\" pat=\"é\" Display scalarLength(src) position=codePointAt(src,1) Display {PICK} Display isPalindrome(src) other=textIndexOf(src,pat) Display {PICK_OTHER} Display textEquals(src,src) Yield byteLength(src)"
            ),
            "3\n233\ntrue\n1\ntrue\n4\n",
            &[2, 1],
        ),
        run(
            "text-account-reverse-independent",
            "item=\"aé\" other=reverseText(item) Set item to \"gone\" Display other Display item Yield 0",
            "éa\ngone\n0\n",
            &[1, 3, 2],
        ),
        run(
            "text-account-reverse-self-update",
            "item=\"aé\" Set item to reverseText(item) Display item Yield scalarLength(item)",
            "éa\n2\n",
            &[1, 2],
        ),
        run(
            "text-account-repeat-reversal",
            "item=\"aé\" firstCopy=reverseText(item) secondCopy=reverseText(firstCopy) Display textEquals(item,secondCopy) Yield byteLength(item)",
            "true\n3\n",
            &[3, 2, 1],
        ),
        fault(
            "text-account-fail-reverse",
            "item=\"aé\" Display item other=reverseText(item) Yield 0",
            "R006",
            "aé\n",
            &[1],
            2,
        ),
        fault(
            "text-account-fail-empty-reverse",
            "item=\"\" other=reverseText(item) Yield 0",
            "R006",
            "",
            &[1],
            2,
        ),
        fault(
            "text-account-fail-forwarded-reverse",
            "Function flip(item:borrow Text) returns Text Return reverseText(item) End function item=\"aé\" Display item other=flip(item) Yield 0",
            "R006",
            "aé\n",
            &[1],
            2,
        ),
        fault(
            "text-account-fail-while-owner-pending",
            "Function test(left:Text,right:Text) returns Int Return scalarLength(left)+scalarLength(right) End function first=\"aé\" second=\"界🧪\" Display first Yield test(reverseText(first),reverseText(second))",
            "R006",
            "aé\n",
            &[3, 2, 1],
            4,
        ),
        fault(
            "text-account-fault-while-loan-pending",
            "item=\"aé\" Display item position=codePointAt(item,1/0) Yield 0",
            "R002",
            "aé\n",
            &[1],
            0,
        ),
        fault(
            "text-account-fault-after-reverse",
            "item=\"aé\" other=reverseText(item) Display other Yield 1/0",
            "R002",
            "éa\n",
            &[2, 1],
            0,
        ),
        module(
            run(
                "text-account-cross-module",
                format!(
                    "Import \"lib.syl\" as lib item=\"aé界\" needle=\"界\" position=lib::locate(item,needle) other=lib::flip(item) Display other Display item Yield {PICK}"
                ),
                "界éa\naé界\n2\n",
                &[3, 2, 1],
            ),
            "Export Function locate(hay:borrow Text,needle:borrow Text) returns Option<Int> Return textIndexOf(hay,needle) End function Export Function flip(item:borrow Text) returns Text Return reverseText(item) End function",
        ),
        run(
            "text-account-empty-and-alias-search",
            format!(
                "item=\"界\" empty=\"\" position=textIndexOf(item,item) other=textIndexOf(item,empty) Display {PICK_OTHER} Yield {PICK}"
            ),
            "0\n0\n",
            &[2, 1],
        ),
    ];
    for (id, pattern, expected) in [
        (
            "text-account-max-repetitive-match",
            "a".repeat(65_536),
            "0\n",
        ),
        (
            "text-account-max-repetitive-miss",
            format!("{}b", "a".repeat(65_535)),
            "-1\n",
        ),
    ] {
        fixtures.push(run(
            id,
            format!(
                "hay=\"{}\" needle=\"{pattern}\" position=textIndexOf(hay,needle) Yield {PICK}",
                "a".repeat(65_536)
            ),
            expected,
            &[2, 1],
        ));
    }
    let recur = "Function recur(item:borrow Text,n:Int) returns Option<Int> Return if n==0 then codePointAt(item,0) else recur(item,n-1) End function item=\"🧪\" Display \"before\"";
    fixtures.push(run(
        "text-account-depth-128",
        format!("{recur} position=recur(item,127) Yield {PICK}"),
        "before\n129514\n",
        &[1],
    ));
    fixtures.push(fault(
        "text-account-depth-129",
        format!("{recur} position=recur(item,128) Yield {PICK}"),
        "R005",
        "before\n",
        &[1],
        0,
    ));
    fixtures
}

#[allow(dead_code)]
pub fn pairs() -> Vec<(Case, Case)> {
    let pair = |id: &str,
                template: &str,
                english: &str,
                conventional: &str,
                stdout: &str,
                drops: &[i128]| {
        (
            run(
                format!("english-{id}"),
                template.replace('$', english),
                stdout,
                drops,
            ),
            run(
                format!("equivalent-{id}"),
                template.replace('$', conventional),
                stdout,
                drops,
            ),
        )
    };
    let unary = |id: &str, template: &str, stdout: &str, drops: &[i128]| {
        pair(
            id,
            template,
            "whether item is a palindrome",
            "isPalindrome(item)",
            stdout,
            drops,
        )
    };
    let binary = |id: &str, template: &str, stdout: &str, drops: &[i128]| {
        pair(
            id,
            template,
            "Find first occurrence of needle in hay End find",
            "textIndexOf(hay,needle)",
            stdout,
            drops,
        )
    };
    let search_binding = |prefix: &str| format!("{prefix} position=$ Yield {PICK}");
    let mut fixtures = vec![
        unary(
            "palindrome-ascii",
            "item=\"MADAM\" Display $ Yield 0",
            "true\n0\n",
            &[1],
        ),
        unary(
            "palindrome-unicode",
            "item=\"été\" Display $ Yield 0",
            "true\n0\n",
            &[1],
        ),
        unary(
            "palindrome-negative",
            "item=\"Hello\" Display $ Yield 0",
            "false\n0\n",
            &[1],
        ),
        unary(
            "palindrome-empty",
            "item=\"\" Display $ Yield 0",
            "true\n0\n",
            &[1],
        ),
        unary(
            "palindrome-short-circuited",
            "item=\"🧪\" Display false and $ Yield scalarLength(item)",
            "false\n1\n",
            &[1],
        ),
        unary(
            "palindrome-supplementary-guard",
            "item=\"🧪é🧪\" Yield if $ then 17 else 9",
            "17\n",
            &[1],
        ),
        unary(
            "palindrome-paragraph",
            "item=\"ëxë\"\n\nDisplay\t$\n\nYield 4",
            "true\n4\n",
            &[1],
        ),
        unary(
            "palindrome-forwarded",
            "Function check(item:borrow Text) returns Bool Return $ End function item=\"aba\" Display check(item) Yield scalarLength(item)",
            "true\n3\n",
            &[1],
        ),
        unary(
            "palindrome-operator-boundary",
            "item=\"abc\" Display not $ and true Yield 0",
            "true\n0\n",
            &[1],
        ),
        unary(
            "palindrome-multiline-operand",
            "item=\"aba\" ok=($) Display ok Yield 0",
            "true\n0\n",
            &[1],
        ),
        unary(
            "palindrome-local-binding",
            "isPalindrome=4 item=\"aba\" Display $ Yield isPalindrome",
            "true\n4\n",
            &[1],
        ),
        pair(
            "palindrome-contextual-operand",
            "whether=\"aba\" Display $ Yield 0",
            "whether whether is a palindrome",
            "isPalindrome(whether)",
            "true\n0\n",
            &[1],
        ),
        binary(
            "search-ascii",
            &search_binding("hay=\"Hello World\" needle=\"World\""),
            "6\n",
            &[2, 1],
        ),
        binary(
            "search-unicode",
            &search_binding("hay=\"aé界\" needle=\"界\""),
            "2\n",
            &[2, 1],
        ),
        binary(
            "search-empty",
            &search_binding("hay=\"é\" needle=\"\""),
            "0\n",
            &[2, 1],
        ),
        binary(
            "search-missing",
            &search_binding("hay=\"é\" needle=\"e\u{301}\""),
            "-1\n",
            &[2, 1],
        ),
        binary(
            "search-forwarded",
            &format!(
                "Function locate(hay:borrow Text,needle:borrow Text) returns Option<Int> Return $ End function hay=\"aéé界\" needle=\"é界\" position=locate(hay,needle) Yield {PICK}"
            ),
            "2\n",
            &[2, 1],
        ),
        binary(
            "search-match-selector",
            "hay=\"aé界\" needle=\"界\" Yield Match option $ with Some value then value None then -1 End match",
            "2\n",
            &[2, 1],
        ),
        binary(
            "search-chosen-branch",
            &format!(
                "hay=\"aé界\" needle=\"界\" position=if true then $ else None of Int Yield {PICK}"
            ),
            "2\n",
            &[2, 1],
        ),
        binary(
            "search-local-binding",
            &format!(
                "textIndexOf=3 hay=\"é\" needle=\"é\" position=($) Display {PICK} Yield textIndexOf"
            ),
            "0\n3\n",
            &[2, 1],
        ),
        binary(
            "search-punctuation-free-lines",
            &search_binding("hay=\"ababa\"\nneedle=\"aba\"\n\n"),
            "0\n",
            &[2, 1],
        ),
        pair(
            "search-same-owner",
            &search_binding("hay=\"é\""),
            "Find first occurrence of hay in hay End find",
            "textIndexOf(hay,hay)",
            "0\n",
            &[1],
        ),
        pair(
            "search-contextual-operands",
            &search_binding("Find=\"🧪é\" first=\"é\""),
            "Find first occurrence of first in Find End find",
            "textIndexOf(Find,first)",
            "1\n",
            &[2, 1],
        ),
    ];
    let (english, conventional) = binary(
        "search-qualified-call-coexists",
        &search_binding(
            "Import \"lib.syl\" as lib hay=\"aé\" needle=\"é\" Display lib::textIndexOf(9)",
        ),
        "10\n1\n",
        &[2, 1],
    );
    let lib = "Export Function textIndexOf(n:Int) returns Int Return n+1 End function";
    fixtures.push((module(english, lib), module(conventional, lib)));
    fixtures
}

#[allow(dead_code)]
fn english_cases(cases: &mut Vec<Case>) {
    for (id, source, output) in [
        (
            "bare-contextual-words",
            "whether=1 is=2 a=3 palindrome=4 Find=5 first=6 occurrence=7 find=8 Yield whether+is+a+palindrome+Find+first+occurrence+find",
            "36\n",
        ),
        (
            "contextual-call-names",
            "Function Find(first:Int) returns Int Return first+1 End function Function whether(palindrome:Int) returns Int Return Find(palindrome)+2 End function Yield whether(4)",
            "7\n",
        ),
        (
            "contextual-words-next-to-statements",
            "first=1 whether=2 Find=3 palindrome=4 Display Find Display whether Yield first+palindrome",
            "3\n2\n5\n",
        ),
        (
            "fall-back-standalone-whether",
            "whether=1 Yield whether",
            "1\n",
        ),
        ("fall-back-standalone-find", "Find=1 Yield Find", "1\n"),
        (
            "conventional-shadow-palindrome",
            "Function isPalindrome(x:Int) returns Bool Return x==4 End function Display isPalindrome(4) Yield 0",
            "true\n0\n",
        ),
        (
            "conventional-shadow-search",
            "Function textIndexOf(x:Int) returns Int Return x+1 End function Yield textIndexOf(4)",
            "5\n",
        ),
    ] {
        cases.push(run(format!("english-{id}"), source, output, &[]));
    }
    for (id, source, code) in [
        (
            "palindrome-incomplete",
            "item=\"aba\" Yield whether item is a",
            "G006",
        ),
        (
            "palindrome-article-required",
            "item=\"aba\" Yield whether item is palindrome",
            "G006",
        ),
        (
            "palindrome-no-literal-operand",
            "Display whether \"aba\" is a palindrome Yield 0",
            "G006",
        ),
        (
            "palindrome-no-grouped-operand",
            "item=\"aba\" Display whether (item) is a palindrome Yield 0",
            "G002",
        ),
        (
            "palindrome-no-qualified-operand",
            "item=\"aba\" Display whether item::value is a palindrome Yield 0",
            "G002",
        ),
        (
            "palindrome-case-sensitive-intro",
            "item=\"aba\" Yield Whether item is a palindrome",
            "G006",
        ),
        (
            "palindrome-case-sensitive-tail",
            "item=\"aba\" Yield whether item is a Palindrome",
            "G006",
        ),
        (
            "palindrome-unknown-name",
            "Display whether item is a palindrome Yield 0",
            "G001",
        ),
        (
            "palindrome-wrong-type-int",
            "item=4 Display whether item is a palindrome Yield 0",
            "G005",
        ),
        (
            "palindrome-wrong-type-bool",
            "item=true Display whether item is a palindrome Yield 0",
            "G005",
        ),
        (
            "palindrome-use-after-move",
            "item=\"aba\" moved=item Display whether item is a palindrome Yield 0",
            "G017",
        ),
        (
            "palindrome-callable-collision",
            "Function isPalindrome(item:borrow Text) returns Bool Return false End function item=\"aba\" Display whether item is a palindrome Yield 0",
            "G009",
        ),
        (
            "search-missing-of",
            "hay=\"aba\" needle=\"a\" position=Find first occurrence needle in hay End find Yield 0",
            "G006",
        ),
        (
            "search-missing-pattern",
            "hay=\"aba\" position=Find first occurrence of in hay End find Yield 0",
            "G006",
        ),
        (
            "search-no-literal-pattern",
            "hay=\"aba\" position=Find first occurrence of \"a\" in hay End find Yield 0",
            "G006",
        ),
        (
            "search-no-literal-haystack",
            "needle=\"a\" position=Find first occurrence of needle in \"aba\" End find Yield 0",
            "G006",
        ),
        (
            "search-missing-in",
            "hay=\"aba\" needle=\"a\" position=Find first occurrence of needle hay End find Yield 0",
            "G006",
        ),
        (
            "search-missing-haystack",
            "needle=\"a\" position=Find first occurrence of needle in End find Yield 0",
            "G006",
        ),
        (
            "search-missing-end",
            "hay=\"aba\" needle=\"a\" position=Find first occurrence of needle in hay find Yield 0",
            "G006",
        ),
        (
            "search-missing-find",
            "hay=\"aba\" needle=\"a\" position=Find first occurrence of needle in hay End Yield 0",
            "G006",
        ),
        (
            "search-no-incomplete-tail",
            "Yield Find first occurrence",
            "G006",
        ),
        (
            "search-case-sensitive-intro",
            "Yield find first occurrence of needle in hay End find",
            "G006",
        ),
        (
            "search-case-sensitive-terminator",
            "hay=\"aba\" needle=\"a\" position=Find first occurrence of needle in hay End Find Yield 0",
            "G006",
        ),
        (
            "search-unknown-name",
            "hay=\"aba\" position=Find first occurrence of needle in hay End find Yield 0",
            "G001",
        ),
        (
            "search-wrong-pattern-type",
            "hay=\"aba\" needle=4 position=Find first occurrence of needle in hay End find Yield 0",
            "G005",
        ),
        (
            "search-wrong-haystack-type",
            "hay=false needle=\"a\" position=Find first occurrence of needle in hay End find Yield 0",
            "G005",
        ),
        (
            "search-use-after-move",
            "hay=\"aba\" needle=\"a\" moved=needle position=Find first occurrence of needle in hay End find Yield 0",
            "G017",
        ),
        (
            "search-callable-collision",
            "Function textIndexOf(hay:borrow Text,needle:borrow Text) returns Int Return 0 End function hay=\"aba\" needle=\"a\" position=Find first occurrence of needle in hay End find Yield 0",
            "G009",
        ),
    ] {
        cases.push(reject(format!("english-reject-{id}"), source, code));
    }
}

#[allow(dead_code)]
fn seeded(cases: &mut Vec<Case>) {
    let alphabet = [
        'a',
        'B',
        'é',
        '界',
        '🧪',
        '\u{301}',
        '\u{200d}',
        '\t',
        '\\',
        '"',
        '\u{10ffff}',
    ];
    let mut state = 0x90c9_7d8e_1b26_cf43_u64;
    let mut next = |bound: usize| {
        state = state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((state >> 32) as usize) % bound
    };
    for seed in 0..64 {
        let mut hay: Vec<_> = (0..next(24))
            .map(|_| alphabet[next(alphabet.len())])
            .collect();
        if seed % 4 == 1 {
            let mirror: Vec<_> = hay.iter().rev().copied().collect();
            hay.extend(mirror);
        }
        let needle = match seed % 4 {
            0 => Vec::new(),
            1 | 2 if !hay.is_empty() => {
                let start = next(hay.len());
                let width = 1 + next((hay.len() - start).min(6));
                hay[start..start + width].to_vec()
            }
            _ => (0..1 + next(6))
                .map(|_| alphabet[next(alphabet.len())])
                .collect(),
        };
        let index = match seed % 4 {
            0 => -1,
            1 if !hay.is_empty() => next(hay.len()) as i32,
            2 => hay.len() as i32,
            _ => next(30) as i32,
        };
        // A bounded scalar model serves as an oracle even when both engines
        // return the same wrong result. Neither UTF-8 search implementation is used.
        let found = if needle.is_empty() {
            0
        } else {
            hay.windows(needle.len())
                .position(|window| window == needle)
                .map_or(-1, |at| at as i32)
        };
        let point = usize::try_from(index)
            .ok()
            .and_then(|at| hay.get(at))
            .map_or(-1, |ch| *ch as i32);
        let palindrome = (0..hay.len() / 2).all(|at| hay[at] == hay[hay.len() - 1 - at]);
        let hay_text: String = hay.iter().copied().collect();
        let pattern: String = needle.into_iter().collect();
        let reversed: String = hay.iter().rev().copied().collect();
        let (palindrome_expr, search_expr) = if seed % 2 == 0 {
            (
                "whether hay is a palindrome",
                "Find first occurrence of needle in hay End find",
            )
        } else {
            ("isPalindrome(hay)", "textIndexOf(hay,needle)")
        };
        cases.push(run(
            format!("seed-text-{seed:02}"),
            format!("hay={} needle={} Display {palindrome_expr} position={search_expr} other=codePointAt(hay,{index}) reversed=reverseText(hay) Display {PICK} Display {PICK_OTHER} Display reversed Display scalarLength(reversed) Yield byteLength(hay)", literal(&hay_text), literal(&pattern)),
            format!("{palindrome}\n{found}\n{point}\n{reversed}\n{}\n{}\n", hay.len(), hay_text.len()),
            &[3, 2, 1],
        ));
    }
}

#[allow(dead_code)]
pub fn cases() -> Vec<Case> {
    let mut fixtures = Vec::new();
    text_values(&mut fixtures);
    text_boundaries(&mut fixtures);
    assert!(fixtures.len() >= 50);
    let start = fixtures.len();
    english_cases(&mut fixtures);
    let pairs = pairs();
    assert!(fixtures.len() - start + pairs.len() >= 40);
    fixtures.extend(
        pairs
            .into_iter()
            .flat_map(|(english, conventional)| [english, conventional]),
    );
    seeded(&mut fixtures);
    fixtures.extend(accounted());
    fixtures
}
