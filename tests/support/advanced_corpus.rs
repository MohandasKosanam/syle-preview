//! Fixed-seed differential inputs for the SYL-040 controlled-English profile.
//!
//! Covers equivalent surface forms and lexical resolution (SYL-LANG-003,
//! SYL-GRAM-002, SYL-GRAM-003), typed and loan-preserving operations
//! (SYL-MEM-001, SYL-MEM-002), and deterministic evaluation (SYL-EXEC-001).

pub(super) struct Case {
    pub id: String,
    pub units: Vec<(&'static str, Vec<u8>)>,
    pub diagnostic: Option<&'static str>,
}

impl Case {
    fn single(id: impl Into<String>, source: impl Into<Vec<u8>>) -> Self {
        Self {
            id: id.into(),
            units: vec![("main.syl", source.into())],
            diagnostic: None,
        }
    }
}

pub(super) fn cases() -> Vec<Case> {
    let mut cases = vec![
        Case::single(
            "example-weighted-readings",
            include_bytes!(
                "../../examples/evolution/bootstrap/advanced/acceptance/weighted-readings.syl"
            )
            .to_vec(),
        ),
        Case::single(
            "example-dispatch-budget",
            include_bytes!(
                "../../examples/evolution/bootstrap/advanced/acceptance/dispatch-budget.syl"
            )
            .to_vec(),
        ),
        Case {
            id: "example-audit-report".into(),
            units: vec![
                (
                    "audit-report.syl",
                    include_bytes!(
                        "../../examples/evolution/bootstrap/advanced/acceptance/audit-report.syl"
                    )
                    .to_vec(),
                ),
                (
                    "audit-rules.syl",
                    include_bytes!(
                        "../../examples/evolution/bootstrap/advanced/acceptance/audit-rules.syl"
                    )
                    .to_vec(),
                ),
            ],
            diagnostic: None,
        },
    ];

    cases.extend(seeded_cases());
    for (id, source) in [
        (
            "focus-ordinary-result-boundary",
            "the=9 Compute 6 End compute Display the result=4 Display the result Yield result",
        ),
        (
            "focus-ordinary-contextual-names",
            "is=1 equal=2 greater=3 less=4 than=5 least=6 most=7 Compute=8 compute=9 the=10 result=11 current=12 element=13 index=14 Yield is+equal+greater+less+than+least+most+Compute+compute+the+result+current+element+index",
        ),
        (
            "focus-update-openers-as-names",
            "Increase=3 Decrease=4 Increase Increase by Decrease minus 1 Decrease Decrease by Increase divided by 2 Yield Increase times 10 plus Decrease",
        ),
        (
            "focus-unindexed-context",
            "samples=[3,4] total=0 For each value in samples do Increase total by the current element End for Yield total",
        ),
        (
            "focus-empty-indexed-traversal",
            "samples=newIntArray(0, 0) For each value at position in samples do Display the current element divided by the current index End for Yield 9",
        ),
        (
            "focus-independent-recursive-result",
            "Function sum(n:Int) returns Int Compute n End compute Compute if n is greater than 0 then sum(n minus 1) plus the result else the result End compute Return the result End function Yield sum(6)",
        ),
        (
            "focus-case-sensitive-ordinary-names",
            "Minus=4 Times=2 Divided=8 Modulo=3 Equals=1 Compute Minus times Times plus Divided modulo Modulo minus Equals End compute Yield the result",
        ),
        (
            "focus-contextual-words-in-signatures",
            "Function compute(index:Int, result:Int) returns Int Compute index plus result End compute Return the result End function Yield compute(3, 8)",
        ),
        (
            "fault-compute-division-zero",
            "Compute 4 End compute Display the result Compute the result divided by 0 End compute Display the result Yield 0",
        ),
        (
            "fault-comparison-left-operand",
            "Function mark(n:Int) returns Int Display n Return n End function Display (mark(4) modulo 0) is equal to mark(9) Yield 0",
        ),
        (
            "fault-comparison-right-operand",
            "Function mark(n:Int) returns Int Display n Return n End function Display mark(4) is not equal to (mark(9) modulo 0) Yield 0",
        ),
        (
            "fault-update-before-store",
            "total=3 Display total Increase total by 1 divided by 0 Display total Yield 0",
        ),
        (
            "fault-nested-traversal-cleanup",
            "left=[8,3] right=[5,0] For each a at p in left do For each b at q in right do Compute a divided by the current element End compute Display the result plus p plus the current index End for End for Yield 0",
        ),
        (
            "fault-indexed-bounds",
            "samples=[2,3] For each value at position in samples do Display samples[the current index plus 1] End for Yield 0",
        ),
        (
            "fault-target-width-arithmetic",
            "Compute 2147483647 times 2 End compute Yield the result",
        ),
    ] {
        cases.push(Case::single(id, source));
    }

    for (id, source, diagnostic) in [
        ("reject-no-result", "Yield the result", "G006"),
        (
            "reject-result-in-own-first-initializer",
            "Compute the result End compute Yield 0",
            "G006",
        ),
        (
            "reject-result-across-siblings",
            "If true then Compute 1 End compute else Display the result End if Yield 0",
            "G006",
        ),
        (
            "reject-result-after-loop",
            "Repeat 1 do Compute 2 End compute End repeat Yield the result",
            "G006",
        ),
        (
            "reject-result-from-caller",
            "Function extract() returns Int Return the result End function Compute 4 End compute Yield extract()",
            "G006",
        ),
        ("reject-no-element", "Yield the current element", "G001"),
        ("reject-no-index", "Yield the current index", "G001"),
        (
            "reject-unindexed-inner-masks-outer",
            "samples=[1] For each outer at position in samples do For each inner in samples do Display the current index End for End for Yield 0",
            "G001",
        ),
        (
            "reject-index-after-loop",
            "samples=[1] For each value at position in samples do End for Yield the current index",
            "G001",
        ),
        (
            "reject-indexed-element-shadowing",
            "element=40 index=50 samples=[3,4] For each element at index in samples do Display the current element End for Yield 0",
            "G009",
        ),
        (
            "reject-indexed-index-shadowing",
            "index=50 samples=[3,4] For each element at index in samples do Display the current index End for Yield 0",
            "G009",
        ),
        (
            "reject-indexed-duplicate-binder",
            "samples=[3,4] For each value at value in samples do Display the current index End for Yield 0",
            "G009",
        ),
        (
            "reject-traversal-source-write",
            "samples=[1] For each value at position in samples do Set samples[the current index] to the current element End for Yield 0",
            "G017",
        ),
        (
            "reject-array-result",
            "Compute [1,2] End compute Yield 0",
            "G005",
        ),
        (
            "reject-boolean-result-as-integer",
            "Compute false End compute Yield the result plus 2",
            "G005",
        ),
        (
            "reject-wrong-compute-closer",
            "Compute 1 End Compute Yield 0",
            "G006",
        ),
        (
            "reject-mixed-comparison-chain",
            "Yield if 1 < 2 is less than 3 then 1 else 0",
            "G006",
        ),
        (
            "reject-symbol-as-word-not",
            "Yield if 1 is ! equal to 2 then 1 else 0",
            "G006",
        ),
        ("reject-incomplete-comparison", "Yield 3 is at", "G006"),
        (
            "reject-mixed-type-comparison",
            "Display 1 is equal to true Yield 0",
            "G005",
        ),
        ("reject-missing-divided-by", "Yield 12 divided 3", "G006"),
        (
            "reject-incomplete-update",
            "total=1 Increase total 3 Yield 0",
            "G002",
        ),
        (
            "reject-reserved-update-name",
            "Increase by by 1 Yield 0",
            "G013",
        ),
    ] {
        let mut case = Case::single(id, source);
        case.diagnostic = Some(diagnostic);
        cases.push(case);
    }
    cases
}

fn seeded_cases() -> Vec<Case> {
    let mut state = 0x734e_9c21u32;
    let mut next = || {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        state >> 12
    };
    let comparisons = [
        "is equal to",
        "is not equal to",
        "is greater than",
        "is less than",
        "is at least",
        "is at most",
        "equals",
        "==",
    ];
    let mut cases = Vec::with_capacity(64);
    for (sample, comparison) in comparisons.into_iter().enumerate() {
        let sample = u32::try_from(sample).unwrap();
        let a = 8 + (next() % 10) * 8 + sample;
        let b = 1 + next() % 15;
        let c = 1 + next() % 7;
        let rounds = 1 + next() % 4;
        let branch = ["true", "false"][(sample % 2) as usize];
        let safe = ["false", "true"][(sample % 2) as usize];
        let connective = ["and", "or"][(sample % 2) as usize];

        let programs = [
            (
                "arithmetic",
                format!("Yield {a} minus {b} times 3 divided by {c} modulo 7 plus 2"),
            ),
            (
                "comparison",
                format!(
                    "Compute {a} plus {b} {comparison} {a} plus {c} End compute\n\
                     Display the result\nYield if not the result then {a} else {b}"
                ),
            ),
            (
                "snapshot",
                format!(
                    "Function mark(n:Int) returns Int Display n Return n End function\n\
                     value={a} Compute mark(value) minus mark({b}) End compute\n\
                     Set value to {c} captured=the result\n\
                     Compute the result times value End compute Display captured Yield the result"
                ),
            ),
            (
                "branches",
                format!(
                    "Compute {a} End compute\n\
                     If {branch} then Compute the result plus {b} End compute Display the result\n\
                     else Display the result Compute the result minus {c} End compute Display the result End if\n\
                     Display {safe} {connective} (1 divided by 0 is equal to 0)\n\
                     Yield the result"
                ),
            ),
            (
                "fresh-loop-scopes",
                format!(
                    "Compute {a} End compute total=0\n\
                     Repeat {rounds} do\n\
                     Compute the result plus total End compute n=2\n\
                     While n is greater than 0 do\n\
                     Compute the result plus n End compute Display the result Decrease n by 1\n\
                     End while\nIncrease total by the result End repeat\n\
                     Yield total minus the result"
                ),
            ),
            (
                "indexed-copies",
                format!(
                    "samples=[{a},-{b},{c}] total=0\n\
                     For each element at index in samples do\n\
                     Increase element by 1 Increase index by 2\n\
                     Compute the current element times the current index End compute\n\
                     Increase total by the result Display index\n\
                     End for\nSet samples[0] to samples[0] plus 1\nYield total plus samples[0]"
                ),
            ),
            (
                "nested-indexed-shared",
                format!(
                    "samples=[{a},{b}] total=0\n\
                     For each outer at p in samples do\n\
                     Compute the current element plus the current index End compute\n\
                     For each inner at q in samples do\n\
                     Compute the result plus the current element plus the current index End compute\n\
                     Increase total by the result minus outer minus p\n\
                     End for\nDisplay the result plus the current index\nEnd for\nYield total plus {c}"
                ),
            ),
            (
                "contextual-word-boundaries",
                format!(
                    "the={a}\r\nCompute={b}\tcompute={c}\r\n\
                     Compute\tCompute plus compute\r\nEnd compute.\r\n\
                     Display the result=4\r\nDisplay the\tresult. Yield result"
                ),
            ),
        ];
        cases.extend(
            programs
                .into_iter()
                .map(|(family, source)| Case::single(format!("seed-{family}-{sample:02}"), source)),
        );
    }
    cases
}
