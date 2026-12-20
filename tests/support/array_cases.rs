use super::cases::{Case, fixtures, hex};

fn case(id: impl Into<String>, src: String, tag: &str, output: String, drops: Vec<i128>) -> Case {
    let result = format!("{tag}:{}", hex(output.as_bytes()));
    Case {
        id: id.into(),
        edition: "evolution".into(),
        src,
        input: vec![],
        want: [result.clone(), result],
        drops,
        fail: 0,
    }
}

pub fn cases() -> Vec<Case> {
    let mut cases = fixtures(include_str!("../data/arrays.tsv"));
    let large = "0,".repeat(4095) + "3";
    cases.push(case(
        "AS-max-int",
        format!("a=[{large}] Set a[4095] to a[4095]+4 Display a[4095] Yield length(a)"),
        "ok",
        "7\n4096\n".into(),
        vec![1],
    ));
    let flags = "false,".repeat(4095) + "true";
    cases.push(case(
        "AS-max-bool",
        format!("a=[{flags}] Display a[4095] Set a[4095] to false Display a[4095] Yield length(a)"),
        "ok",
        "true\nfalse\n4096\n".into(),
        vec![1],
    ));
    let prefix = format!("a=[{large},");
    let at = prefix.len();
    let mut limit = case(
        "AS-over-limit",
        format!("{prefix}1] Yield 0"),
        "ok",
        String::new(),
        vec![],
    );
    let expected = format!("C001@{at}..{}", at + 1);
    limit.want = [expected.clone(), expected];
    cases.push(limit);

    for (depth, tag, expected) in [(127, "ok", "256\n"), (128, "R005", "")] {
        cases.push(case(
            format!("AS-borrow-{depth}"),
            format!("Function visit(a:borrow Array<Int>,n:Int) returns Int Return if n==0 then a[0] else a[0]+visit(a,n-1) End function a=[2] Yield visit(a,{depth})"),
            tag,
            expected.into(),
            vec![1],
        ));
    }
    for (depth, tag, expected) in [(127, "ok", "128\n"), (128, "R005", "")] {
        cases.push(case(
            format!("AS-own-{depth}"),
            format!("Function move(a:Array<Int>,n:Int) returns Array<Int> Set a[0] to a[0]+1 If n>0 then Set a to move(a,n-1) End if Return a End function a=[0] b=move(a,{depth}) Yield b[0]"),
            tag,
            expected.into(),
            vec![1],
        ));
    }
    let params = (0..61)
        .map(|i| format!("a{i}:borrow Array<Int>"))
        .collect::<Vec<_>>()
        .join(",");
    let args = (0..61)
        .map(|i| format!("a{i}"))
        .collect::<Vec<_>>()
        .join(",");
    let root = ["first"; 60].join(",");
    cases.push(case(
        "AS-wide",
        format!("Function f(n:Int, flags:borrow Array<Bool>, label:borrow Text,{params}) returns Int If n==0 then Display flags[0] Display label Display a60[0] End if Return if n==0 then a0[0] else f(n-1,flags,label,{args}) End function flags=[true] label=\"bottom\" first=[3] last=[7] Yield f(127,flags,label,{root},last)"),
        "ok",
        "true\nbottom\n7\n3\n".into(),
        vec![4,3,2,1],
    ));
    generate(&mut cases);
    cases
}

fn generate(cases: &mut Vec<Case>) {
    let mut seed = 0x0150_2026u32;
    let mut sample = || {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (seed >> 16) as usize
    };
    for id in 0..64 {
        let n = sample() % 7 + 2;
        let mut numbers: Vec<i64> = (0..n).map(|_| (sample() % 21) as i64 - 10).collect();
        let choice = sample() % n;
        let list = numbers
            .iter()
            .map(i64::to_string)
            .collect::<Vec<_>>()
            .join(",");
        let (src, tag, out, drops) = match id % 8 {
            0 => (
                format!(
                    "a=[{list}] i=0 total=0 While i<length(a) do Set total to total+a[i] Set i to i+1 End while Yield total"
                ),
                "ok",
                format!("{}\n", numbers.iter().sum::<i64>()),
                vec![1],
            ),
            1 => (
                format!("a=[{list}] b=a Set b[{choice}] to b[{choice}]+11 Yield b[{choice}]"),
                "ok",
                format!("{}\n", numbers[choice] + 11),
                vec![1],
            ),
            2 => {
                let needle = if id < 32 { numbers[choice] } else { 100 };
                let answer = numbers
                    .iter()
                    .position(|x| *x == needle)
                    .map_or(-1, |i| i as i64);
                (
                    format!(
                        "Function find(a:borrow Array<Int>,x:Int) returns Int i=0 found=-1 While i<length(a) and found<0 do If a[i]==x then Set found to i End if Set i to i+1 End while Return found End function a=[{list}] Yield find(a,{needle})"
                    ),
                    "ok",
                    format!("{answer}\n"),
                    vec![1],
                )
            }
            3 => {
                let (_, sort) = include_str!("../../examples/evolution/array-bubble-sort.syl")
                    .split_once('\n')
                    .unwrap();
                numbers.sort_unstable();
                let out = numbers.iter().map(|n| format!("{n}\n")).collect::<String>() + "0\n";
                (format!("numbers=[{list}]\n{sort}"), "ok", out, vec![1])
            }
            4 => {
                let mut flags = numbers.iter().map(|&x| x >= 0).collect::<Vec<_>>();
                let literals = flags
                    .iter()
                    .map(bool::to_string)
                    .collect::<Vec<_>>()
                    .join(",");
                flags[choice] = !flags[choice];
                (
                    format!(
                        "a=[{literals}] Set a[{choice}] to not a[{choice}] i=0 count=0 While i<length(a) do If a[i] then Set count to count+1 End if Set i to i+1 End while Yield count"
                    ),
                    "ok",
                    format!("{}\n", flags.iter().filter(|&&it| it).count()),
                    vec![1],
                )
            }
            5 => (
                format!(
                    "Function inspect(a:borrow Array<Int>,t:borrow Text,k:Int) returns Int Return a[k]+byteLength(t) End function Function forward(a:borrow Array<Int>,t:borrow Text,k:Int) returns Int Return inspect(a,t,k) End function a=[{list}] t=\"é\" Display t Yield forward(a,t,{choice})"
                ),
                "ok",
                format!("é\n{}\n", 2 + numbers[choice]),
                vec![2, 1],
            ),
            6 => (
                format!(
                    "Function mark(n:Int) returns Int Display n Return n End function held=\"pre\" a=[mark({}),1/0,mark({})] Yield 0",
                    numbers[choice], numbers[0]
                ),
                "R002",
                format!("{}\n", numbers[choice]),
                vec![2, 1],
            ),
            _ => {
                let selected = id < 32;
                (
                    format!(
                        "Function f(a:borrow Array<Int>,v:Int) returns Int Return v End function a=[{list}] Yield f(a,if {selected} then a[{choice}] else a[{n}])"
                    ),
                    if selected { "ok" } else { "R007" },
                    if selected {
                        format!("{}\n", numbers[choice])
                    } else {
                        String::new()
                    },
                    vec![1],
                )
            }
        };
        cases.push(case(format!("AD-{id:03}"), src, tag, out, drops));
    }
}
