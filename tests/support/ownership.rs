use super::*;
#[path = "owned_cases.rs"]
mod cases;
use crate::{observe_resources, resources::Resources};

#[path = "algorithm_cases.rs"]
mod algorithms;
#[path = "array_cases.rs"]
mod arrays;
#[path = "borrowing_cases.rs"]
mod borrowing;
#[path = "exclusive_cases.rs"]
mod exclusive;
#[path = "structured_cases.rs"]
mod structured;
#[path = "text_cases.rs"]
mod text;
#[path = "traversal_cases.rs"]
mod traversal;
#[test]
fn runtime_array_conformance() {
    check(
        cases::fixtures(include_str!("../data/runtime-arrays.tsv")),
        "SYLE_NEW_ARRAY_RESULTS",
    )
}
#[test]
fn mutable_borrow_conformance() {
    check(exclusive::cases(), "SYLE_EXCLUSIVE_RESULTS")
}
#[test]
fn algorithm_conformance() {
    check(algorithms::cases(), "SYLE_ALGORITHM_RESULTS")
}
#[test]
fn for_each_conformance() {
    check(
        cases::fixtures(include_str!("../data/for-each.tsv")),
        "SYLE_EACH_RESULTS",
    )
}
#[test]
fn sum_conformance() {
    check(
        cases::fixtures(include_str!("../data/aggregation.tsv")),
        "SYLE_SUM_RESULTS",
    )
}
#[test]
fn computational_equivalence() {
    check(traversal::cases(), "SYLE_TRAVERSAL_RESULTS")
}
#[test]
fn indexed_conformance() {
    check(
        cases::fixtures(include_str!("../data/indexed-traversal.tsv")),
        "SYLE_INDEXED_RESULTS",
    )
}
#[test]
fn record_conformance() {
    check(
        cases::fixtures(include_str!("../data/records.tsv")),
        "SYLE_RECORD_RESULTS",
    )
}
#[test]
fn structured_conformance() {
    check(structured::cases(), "SYLE_STRUCTURED_RESULTS")
}
#[test]
fn array_conformance() {
    check(arrays::cases(), "SYLE_ARRAY_RESULTS")
}
#[test]
fn text_conformance() {
    check(text::cases(), "SYLE_TEXT_RESULTS")
}
#[test]
fn borrowing_conformance() {
    check(borrowing::cases(), "SYLE_BORROW_RESULTS")
}
#[test]
fn ownership_conformance() {
    check(cases::cases(), "SYLE_OWNERSHIP_RESULTS")
}
fn check(input: Vec<cases::Case>, key: &str) {
    let dir = workspace("ownership");
    let mut suite = Suite {
        dir: &dir.0,
        rows: "id\tedition\tprofile\tstage\tstdin_hex\texpected\tobserved\tdisposition\n".into(),
    };
    let mut ids = std::collections::BTreeSet::new();
    for case in input {
        assert!(ids.insert(case.id.clone()));
        if case.fail == 0 {
            suite.check(
                &case.id,
                case.src.as_bytes(),
                &case.input,
                &case.edition,
                [&case.want[0], &case.want[1]],
            );
        }
        for (index, profile) in [Profile::P32, Profile::P64].into_iter().enumerate() {
            let want = &case.want[index];
            if case.edition == "genesis" || want.contains('@') {
                continue;
            }
            let program = compile_edition(
                case.src.as_bytes(),
                profile,
                Edition::Evolution,
                &mut Timings::default(),
            )
            .unwrap();
            let mut heap = Resources::default();
            heap.fail = case.fail;
            let mut out = Vec::new();
            let result = observe_resources(&program, &mut &case.input[..], &mut out, &mut heap);
            let tag = if result.starts_with('R') {
                result
            } else {
                out.extend_from_slice(format!("{result}\n").as_bytes());
                "ok".into()
            };
            assert_eq!(format!("{tag}:{}", cases::hex(&out)), *want, "{}", case.id);
            let drops: Vec<_> = heap
                .events
                .iter()
                .filter_map(|&(k, id)| (k == 'F').then_some(id))
                .collect();
            assert_eq!(drops, case.drops, "{}", case.id);
            if case.fail != 0 {
                let observed = trace(&tag, &out);
                let (expected_tag, bytes) = want.split_once(':').unwrap();
                let expected = trace(expected_tag, &cases::unhex(bytes));
                suite.rows.push_str(&format!(
                    "{}\tevolution\t{profile:?}\tinjected allocation failure observer\t{}\t{expected}\t{observed}\tPASS\n",
                    case.id,channel(&case.input)
                ));
            }
        }
    }
    if let Some(path) = env::var_os(key) {
        fs::write(path, suite.rows).unwrap()
    }
}

#[test]
fn owned_literal_limit() {
    let src = format!("x=\"{}a\" Yield 0", "λ".repeat(32768));
    for profile in [Profile::P32, Profile::P64] {
        let e = compile_edition(
            src.as_bytes(),
            profile,
            Edition::Evolution,
            &mut Timings::default(),
        )
        .unwrap_err();
        assert_eq!(e.code, "C001");
    }
}
