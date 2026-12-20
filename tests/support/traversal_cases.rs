use super::cases::{Case, fixtures, hex};
use std::fmt::Write;

pub fn cases() -> Vec<Case> {
    let mut cases = fixtures(include_str!("../data/computational-equivalence.tsv"));
    let mut seed = 0x1700_2026;
    for length in 0..8 {
        let values = sample(&mut seed, length);
        let other = sample(&mut seed, 1 + length % 4);
        let input = int_array("a", &values);
        let mut add = |family: &str, src: String, out: Vec<i32>, drops: Vec<i128>, tag: &str| {
            cases.push(case(
                format!("TD-{length:02}-{family}"),
                src,
                &out,
                drops,
                tag,
            ));
        };

        let total = values.iter().sum::<i32>();
        add(
            "total",
            format!(
                "{input} t=0 i=0 While i<length(a) do Set t to t+a[i] Set i to i+1 End while Display t \
                 Set t to 0 For each x in a do Set t to t+x End for Display t \
                 Yield Sum of x for x in a End sum"
            ),
            vec![total; 3],
            vec![1],
            "ok",
        );
        let squares = values.iter().map(|x| x.pow(2)).sum::<i32>();
        add(
            "squares",
            format!(
                "{input} t=0 For each x in a do Set t to t+x*x End for Display t \
                 Yield Sum of x*x for x in a End sum"
            ),
            vec![squares; 2],
            vec![1],
            "ok",
        );
        let limit = other[0];
        let total = values
            .iter()
            .filter(|&&x| x >= limit && x % 2 == 0)
            .sum::<i32>();
        add(
            "filter",
            format!(
                "{input} t=0 i=0 While i<length(a) do x=a[i] \
                 If x>={limit} and x%2==0 then Set t to t+x End if Set i to i+1 End while Display t \
                 Set t to 0 For each x in a do If x>={limit} and x%2==0 then Set t to t+x End if End for Display t \
                 Yield Sum of x for x in a where x>={limit} and x%2==0 End sum"
            ),
            vec![total; 3],
            vec![1],
            "ok",
        );
        let flags: Vec<_> = values.iter().map(|&x| x >= 0).collect();
        let count = flags.iter().filter(|&&flag| flag).count() as i32;
        let mut booleans = format!("flags=newBoolArray({length},false)");
        for (i, flag) in flags.into_iter().enumerate() {
            write!(booleans, " Set flags[{i}] to {flag}").unwrap();
        }
        add(
            "booleans",
            format!(
                "{booleans} t=0 For each x in flags do If x then Set t to t+1 End if End for Display t \
                 Yield Sum of (if x then 1 else 0) for x in flags End sum"
            ),
            vec![count; 2],
            vec![1],
            "ok",
        );
        let nested = values.iter().sum::<i32>() * other.iter().sum::<i32>();
        add(
            "nested",
            format!(
                "{input} {} t=0 For each x in a do For each y in b do Set t to t+x*y End for End for \
                 Display t Yield Sum of Sum of x*y for y in b End sum for x in a End sum",
                int_array("b", &other)
            ),
            vec![nested; 2],
            vec![2, 1],
            "ok",
        );
        let result = values.iter().sum::<i32>() - length as i32;
        add(
            "reborrow",
            format!(
                "Function update(v:borrow mutable Array<Int>) returns Int \
                     t=Sum of x-1 for x in v End sum \
                     If length(v)>0 then Set v[0] to t End if Return t End function \
                 {input} Display update(a) Yield if length(a)>0 then a[0] else 0"
            ),
            vec![result; 2],
            vec![1],
            "ok",
        );
        let mut ordered = Vec::new();
        let mut total = 0;
        for &x in &values {
            ordered.push(x);
            if x >= 0 {
                ordered.push(x + 100);
                total += x + 1;
            }
        }
        ordered.push(total);
        add(
            "effects",
            format!(
                "Function keep(x:Int) returns Bool Display x Return x>=0 End function \
                 Function project(x:Int) returns Int Display x+100 Return x+1 End function \
                 {input} t=0 For each x in a do If keep(x) then Set t to t+project(x) End if End for Display t \
                 Yield Sum of project(x) for x in a where keep(x) End sum"
            ),
            ordered.repeat(2),
            vec![1],
            "ok",
        );
        let mut divisors: Vec<_> = values.iter().map(|&x| x.abs() + 1).collect();
        divisors.push(0);
        let before_fault = divisors.clone();
        divisors.push(10 + limit);
        add(
            "fault",
            format!(
                "Function quotient(x:Int) returns Int Display x Return 240/x End function {} \
                 Yield Sum of quotient(x) for x in a End sum",
                int_array("a", &divisors)
            ),
            before_fault,
            vec![1],
            "R002",
        );
    }
    let flags: Vec<_> = (0..62).map(|i| format!("b{i}")).collect();
    let parameters = flags
        .iter()
        .map(|name| format!("{name}:borrow Array<Bool>"))
        .collect::<Vec<_>>()
        .join(",");
    let reborrowed = flags.join(",");
    let shared = ["flags"; 62].join(",");
    cases.push(case(
        "TS-wide".into(),
        format!(
            "Function climb(n:Int,a:borrow Array<Int>,{parameters}) returns Int \
                 t=0 For each x in a do \
                     Set t to x+(if n==0 then Sum of (if bit then 1 else 0) for bit in b61 End sum \
                                 else climb(n-1,a,{reborrowed})) \
                 End for Return t End function \
             a=[1] flags=[true] Yield climb(127,a,{shared})"
        ),
        &[129],
        vec![2, 1],
        "ok",
    ));
    cases
}

fn case(id: String, src: String, output: &[i32], drops: Vec<i128>, tag: &str) -> Case {
    let mut stdout = String::new();
    for value in output {
        writeln!(stdout, "{value}").unwrap();
    }
    let want = format!("{tag}:{}", hex(stdout.as_bytes()));
    Case {
        id,
        edition: "evolution".into(),
        src,
        input: vec![],
        want: [want.clone(), want],
        drops,
        fail: 0,
    }
}

fn sample(seed: &mut u32, length: usize) -> Vec<i32> {
    (0..length)
        .map(|_| {
            *seed ^= *seed << 13;
            *seed ^= *seed >> 17;
            *seed ^= *seed << 5;
            (*seed % 15) as i32 - 7
        })
        .collect()
}

fn int_array(name: &str, values: &[i32]) -> String {
    let mut program = format!("{name}=newIntArray({},0)", values.len());
    for (i, value) in values.iter().enumerate() {
        write!(program, " Set {name}[{i}] to {value}").unwrap();
    }
    program
}
