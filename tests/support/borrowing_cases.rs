use super::cases::{Case, fixtures, hex};
fn accepted(id: &str, src: String, out: String, drops: &[i128]) -> Case {
    let want = format!("ok:{}", hex(out.as_bytes()));
    Case {
        id: id.into(),
        src,
        edition: "evolution".into(),
        input: vec![],
        want: [want.clone(), want],
        drops: drops.to_vec(),
        fail: 0,
    }
}
pub fn cases() -> Vec<Case> {
    let mut cases = fixtures(include_str!("../data/borrowing.tsv"));
    let params = (0..63)
        .map(|i| format!("v{i}:borrow Text"))
        .collect::<Vec<_>>()
        .join(",");
    let args = (0..63)
        .map(|i| format!("v{i}"))
        .collect::<Vec<_>>()
        .join(",");
    let mut root = vec!["first"; 63];
    root[62] = "last";
    cases.push(accepted(
        "BR-wide",
        format!(
            "Function walk(n:Int,{params}) returns Int If n==0 then Display v0 Display v62 End if Return if n==0 then 7 else walk(n-1,{args}) End function first=\"first\" last=\"last\" Yield walk(127,{})",
            root.join(",")
        ),
        "first\nlast\n7\n".into(),
        &[2, 1],
    ));
    // Fixed-seed differential programs use independently computed outputs and
    // owner destruction order. Every accepted P64 case is run as a native PE.
    let mut seed = 0x0140_2026u32;
    for index in 0..64 {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let number = (seed % 7 + 1) as usize;
        let word = format!("sample{index}");
        let case = match index % 8 {
            0 => accepted(
                &format!("BR-G-{index:03}"),
                format!(
                    "Function peek(value: borrow Text) returns Int Display value Return {number} End function text=\"{word}\" status=peek(text) Display text Yield status"
                ),
                format!("{word}\n{word}\n{number}\n"),
                &[1],
            ),
            1 => {
                let calls = (1..=number)
                    .map(|j| format!("status{j}=peek(text) "))
                    .collect::<String>();
                accepted(
                    &format!("BR-G-{index:03}"),
                    format!(
                        "Function peek(value: borrow Text) returns Int Display value Return 0 End function text=\"{word}\" {calls}Display text Yield {number}"
                    ),
                    format!("{}{word}\n{number}\n", format!("{word}\n").repeat(number)),
                    &[1],
                )
            }
            2 => accepted(
                &format!("BR-G-{index:03}"),
                format!(
                    "Function both(a: borrow Text, b: borrow Text) returns Int Display a Display b Return {number} End function text=\"{word}\" status=both(text,text) Display text Yield status"
                ),
                format!("{word}\n{word}\n{word}\n{number}\n"),
                &[1],
            ),
            3 => accepted(
                &format!("BR-G-{index:03}"),
                format!(
                    "Function leaf(value: borrow Text) returns Int Display value Return 0 End function Function middle(value: borrow Text) returns Int Return leaf(value) End function Function root(value: borrow Text) returns Int Return middle(value) End function text=\"{word}\" status=root(text) Display text Yield status"
                ),
                format!("{word}\n{word}\n0\n"),
                &[1],
            ),
            4 => accepted(
                &format!("BR-G-{index:03}"),
                format!(
                    "Function walk(n: Int, value: borrow Text) returns Int Display value Return if n==0 then 0 else walk(n-1,value) End function text=\"{word}\" status=walk({number},text) Display text Yield status"
                ),
                format!("{}{word}\n0\n", format!("{word}\n").repeat(number + 1)),
                &[1],
            ),
            5 => accepted(
                &format!("BR-G-{index:03}"),
                format!(
                    "Function peek(value: borrow Text) returns Int Display value Return 0 End function text=\"{word}\" status=peek(text) moved=text Display moved Yield status"
                ),
                format!("{word}\n{word}\n0\n"),
                &[1],
            ),
            6 => accepted(
                &format!("BR-G-{index:03}"),
                format!(
                    "Function peek(value: borrow Text) returns Int Display value Return 0 End function text=\"{word}\" status=peek(text) Set text to \"renewed{index}\" Display text Yield {number}"
                ),
                format!("{word}\nrenewed{index}\n{number}\n"),
                &[1, 2],
            ),
            _ => accepted(
                &format!("BR-G-{index:03}"),
                format!(
                    "Function peek(value: borrow Text) returns Int Display value Return 0 End function text=\"{word}\" i=0 While i<{number} do status=peek(text) Set i to i+1 End while Display text Yield i"
                ),
                format!("{}{word}\n{number}\n", format!("{word}\n").repeat(number)),
                &[1],
            ),
        };
        cases.push(case);
    }
    cases
}
