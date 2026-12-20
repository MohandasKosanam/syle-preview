use super::cases::{Case, fixtures, hex};
use std::fmt::Write;

const SEARCH: &str = include_str!("../../examples/evolution/array-binary-search.syl");
const INCREMENT: &str = include_str!("../../examples/evolution/array-increment-all.syl");
const SORT: &str = include_str!("../../examples/evolution/array-insertion-sort.syl");
const KNAPSACK: &str = include_str!("../../examples/evolution/array-knapsack.syl");
const MATRIX: &str = include_str!("../../examples/evolution/array-matrix-multiply.syl");
const LCS: &str = include_str!("../../examples/evolution/array-longest-common-subsequence.syl");

pub fn cases() -> Vec<Case> {
    let mut cases = fixtures(include_str!("../data/advanced-algorithms.tsv"));
    let mut seed = 0x1600_2026;
    for size in 0..8 {
        let values = integers(&mut seed, size);
        let input = make_array("values", &values);
        let values_output = show_array("values");
        let length = values.len();
        let mut add = |program: &str, src: String, out: String, drops: Vec<i128>| {
            let result = format!("ok:{}", hex(out.as_bytes()));
            cases.push(Case {
                id: format!("AD-{size:02}-{program}"),
                edition: "evolution".into(),
                src,
                input: vec![],
                want: [result.clone(), result],
                drops,
                fail: 0,
            });
        };
        add(
            "fill",
            format!("{input} {values_output} Yield length(values)"),
            lines(values.iter().copied().chain([length as i32])),
            vec![1],
        );
        add(
            "increment",
            format!(
                "{} {input} updated=incrementAll(values) {values_output} Yield updated",
                definition(INCREMENT)
            ),
            lines(values.iter().map(|x| x + 1).chain([length as i32])),
            vec![1],
        );
        let mut ordered = values.clone();
        ordered.sort_unstable();
        add(
            "sort",
            format!(
                "{} {input} sorted=insertionSort(values) {values_output} Yield sorted",
                definition(SORT)
            ),
            lines(ordered.iter().copied().chain([length as i32])),
            vec![1],
        );
        let target = ordered.get(size / 2).copied().unwrap_or(0) + (size % 3) as i32;
        let matching = ordered
            .iter()
            .position(|&value| value == target)
            .map_or(-1, |index| index as i32);
        add(
            "search",
            format!(
                "{} {} Yield findFirst(values,{target})",
                definition(SEARCH),
                make_array("values", &ordered)
            ),
            lines([matching]),
            vec![1],
        );
        let weights: Vec<_> = integers(&mut seed, size)
            .into_iter()
            .map(|x| 1 + x.abs())
            .collect();
        let rewards = integers(&mut seed, size);
        let capacity = (next(&mut seed) % 13) as i32;
        add(
            "knapsack",
            format!(
                "{} {} {} Yield knapsack(weights,rewards,{capacity})",
                definition(KNAPSACK),
                make_array("weights", &weights),
                make_array("rewards", &rewards),
            ),
            lines([best_subset(&weights, &rewards, capacity)]),
            vec![3, 2, 1],
        );
        let rows = size % 4;
        let inner = next(&mut seed) % 4;
        let columns = 1 + next(&mut seed) % 4;
        let left = integers(&mut seed, rows * inner);
        let right = integers(&mut seed, inner * columns);
        // Accumulate outer products independently of the Syle cell-at-a-time loop.
        let mut product = vec![0; rows * columns];
        for (k, right_row) in right.chunks(columns).enumerate() {
            for (row, weight) in left.iter().skip(k).step_by(inner).enumerate() {
                let output_row = &mut product[row * columns..(row + 1) * columns];
                for (cell, &rhs) in output_row.iter_mut().zip(right_row) {
                    *cell += weight * rhs;
                }
            }
        }
        add(
            "matrix",
            format!(
                "{} {} {} product=multiply(left,right,{rows},{inner},{columns}) {} Yield 0",
                definition(MATRIX),
                make_array("left", &left),
                make_array("right", &right),
                show_array("product"),
            ),
            lines(product.into_iter().chain([0])),
            vec![3, 2, 1],
        );
        let second_size = next(&mut seed) % 8;
        let second = integers(&mut seed, second_size);
        add(
            "lcs",
            format!(
                "{} {input} {} Yield lcs(values,other)",
                definition(LCS),
                make_array("other", &second),
            ),
            lines([longest_subsequence(&values, &second)]),
            vec![3, 2, 1],
        );
        let base = (next(&mut seed) % 21) as i32 - 10;
        add(
            "reborrow",
            format!(
                "Function inspect(v:borrow Array<Int>) returns Int Return v[0] End function \
                 Function advance(v:borrow mutable Array<Int>,n:Int) returns Int \
                     Set v[0] to inspect(v)+1 \
                     Return if n==0 then inspect(v) else advance(v,n-1) \
                 End function \
                 a=newIntArray(1,{base}) Display advance(a,{size}) Yield a[0]"
            ),
            lines([base + size as i32 + 1; 2]),
            vec![1],
        );
    }
    cases
}

fn next(seed: &mut u32) -> usize {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 17;
    *seed ^= *seed << 5;
    *seed as usize
}

fn integers(seed: &mut u32, length: usize) -> Vec<i32> {
    (0..length).map(|_| (next(seed) % 9) as i32 - 4).collect()
}

fn definition(example: &str) -> &str {
    let end = example.find("End function").unwrap() + "End function".len();
    &example[..end]
}

fn make_array(name: &str, values: &[i32]) -> String {
    let mut source = format!("{name}=newIntArray({},0)", values.len());
    for (index, value) in values.iter().enumerate() {
        write!(source, " Set {name}[{index}] to {value}").unwrap();
    }
    source
}

fn show_array(name: &str) -> String {
    format!("i=0 While i<length({name}) do Display {name}[i] Set i to i+1 End while")
}

fn lines(values: impl IntoIterator<Item = i32>) -> String {
    let mut out = String::new();
    for value in values {
        writeln!(out, "{value}").unwrap();
    }
    out
}

fn best_subset(weights: &[i32], rewards: &[i32], capacity: i32) -> i32 {
    (0..1 << weights.len())
        .filter_map(|mask| {
            let (weight, reward) = weights
                .iter()
                .zip(rewards)
                .enumerate()
                .filter(|&(i, _)| mask & (1 << i) != 0)
                .fold((0, 0), |(w, r), (_, (weight, reward))| {
                    (w + weight, r + reward)
                });
            (weight <= capacity).then_some(reward)
        })
        .max()
        .unwrap()
}

fn longest_subsequence(first: &[i32], second: &[i32]) -> i32 {
    (0u32..1 << first.len())
        .filter(|&mask| {
            let mut remaining = second.iter();
            first
                .iter()
                .enumerate()
                .filter(|&(i, _)| mask & (1 << i) != 0)
                .all(|(_, value)| remaining.by_ref().any(|x| x == value))
        })
        .map(|mask| mask.count_ones() as i32)
        .max()
        .unwrap()
}
