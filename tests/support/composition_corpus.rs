//! SYL-041 differential inputs for checked Count and Sum over read-only Int arrays.
//!
//! These cover scoped lexical resolution, canonical expression aliases, ownership,
//! and deterministic effects (SYL-LANG-003, SYL-GRAM-002, SYL-GRAM-003,
//! SYL-MEM-001, SYL-MEM-002, SYL-EXEC-001).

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

    fn reject(id: impl Into<String>, source: impl Into<Vec<u8>>, diagnostic: &'static str) -> Self {
        let mut case = Self::single(id, source);
        case.diagnostic = Some(diagnostic);
        case
    }
}

const STUDENTS: &str =
    include_str!("../../examples/evolution/bootstrap/composition/acceptance/student-results.syl");
const INVENTORY: &str =
    include_str!("../../examples/evolution/bootstrap/composition/acceptance/inventory-report.syl");
const INVENTORY_RULES: &[u8] =
    include_bytes!("../../examples/evolution/bootstrap/composition/acceptance/inventory-rules.syl");

fn inventory(id: &str, root: &str) -> Case {
    Case {
        id: id.into(),
        units: vec![
            ("inventory-report.syl", root.as_bytes().to_vec()),
            ("inventory-rules.syl", INVENTORY_RULES.to_vec()),
        ],
        diagnostic: None,
    }
}

pub(super) fn equivalence_pairs() -> &'static [(&'static str, &'static str)] {
    &[
        ("equivalent-count-english", "equivalent-count-symbolic"),
        ("equivalent-sum-english", "equivalent-sum-symbolic"),
        ("equivalent-nested-english", "equivalent-nested-symbolic"),
    ]
}

/// Each result is the observer's returned Yield value or runtime diagnostic.
/// The output contains Display bytes only. These expectations apply at both widths.
pub(super) fn expected_observations() -> &'static [(&'static str, &'static str, &'static [u8])] {
    &[
        ("example-student-results", "84", b"3\n"),
        ("example-student-results-conventional", "84", b"3\n"),
        ("example-inventory-report", "3", b"3\n15\n"),
        ("focus-student-no-passing-marks", "0", b"0\n"),
        ("focus-count-empty", "0", b""),
        ("focus-sum-empty", "0", b""),
        ("focus-aggregate-bounds", "8386560", b"4096\n"),
        (
            "focus-order-filter-then-project",
            "30",
            b"2\n20\n0\n1\n10\n-1\n",
        ),
        ("focus-exclusive-parent-resumes", "7", b"9\n"),
        ("focus-same-binders-separate-scopes", "16", b""),
        ("fault-inventory-short-targets", "R007", b""),
        ("fault-sum-projection", "R002", b"2\n20\n0\n0\n"),
        ("fault-nested-filter-cleanup", "R002", b"2\n1\n0\n"),
        ("fault-filter-precedes-projection", "R007", b"7\n"),
        ("fault-array-capacity-before-traversal", "R008", b"12\n"),
    ]
}

pub(super) fn cases() -> Vec<Case> {
    let mut cases = vec![
        Case::single("example-student-results", STUDENTS),
        Case::single(
            "example-student-results-conventional",
            include_str!(
                "../../examples/evolution/bootstrap/composition/acceptance/student-results-conventional.syl"
            ),
        ),
        inventory("example-inventory-report", INVENTORY),
        inventory(
            "fault-inventory-short-targets",
            &INVENTORY.replace("[8, 10, 6, 9]", "[8]"),
        ),
        Case::single(
            "focus-student-no-passing-marks",
            STUDENTS.replace("passingMark = 35", "passingMark = 100"),
        ),
        Case::reject(
            "reject-student-boolean-threshold",
            STUDENTS.replace("passingMark = 35", "passingMark = false"),
            "G005",
        ),
    ];
    cases.extend(seeded_cases());

    for (id, source) in [
        (
            "equivalent-count-english",
            "scores=[19,55,63] Compute 50 End compute Yield Count elements for mark at slot in scores where the current element plus the current index is at least the result End count",
        ),
        (
            "equivalent-count-symbolic",
            "scores=[19,55,63]\r\nCompute 50 End compute.\r\nYield Count elements for mark at slot in scores where the current element + the current index >= the result End count",
        ),
        (
            "equivalent-sum-english",
            "data=[2,5,8] Yield Sum of the current element times (the current index plus 1) for x at i in data where the current element modulo 2 is equal to 0 End sum",
        ),
        (
            "equivalent-sum-symbolic",
            "data=[2,5,8]\nYield Sum of the current element * (the current index + 1) for x at i in data where the current element % 2 == 0 End sum",
        ),
        (
            "equivalent-nested-english",
            "a=[3,7] b=[9,2,5] Yield Sum of Count elements for inner at q in b where the current element minus the current index is greater than outer End count plus the current index for outer at p in a End sum",
        ),
        (
            "equivalent-nested-symbolic",
            "a=[3,7] b=[9,2,5] Yield Sum of Count elements for inner at q in b where the current element - the current index > outer End count + the current index for outer at p in a End sum",
        ),
        (
            "focus-aggregate-keyword-identifiers",
            "Function Count(x:Int) returns Int Return x+1 End function Count=8 Sum=9 Display Sum of=4 sum=2 elements=[3,5] Yield Sum of Count(count)+where for count at where in elements End sum plus Count plus of plus sum",
        ),
        (
            "focus-incomplete-count-opener",
            "Count=8 Display Count elements=7 count=6 Yield Count+elements+count",
        ),
        (
            "focus-wrong-case-count-identifier",
            "count=3 Elements=4 For=5 Yield count+Elements+For",
        ),
        (
            "focus-aggregate-as-call-arguments",
            "Function weigh(left:Int,right:Int) returns Int Return left times 10 plus right End function a=[3,5] Yield weigh(Count elements for x in a where x>3 End count,Sum of x for x in a End sum)",
        ),
        (
            "focus-aggregate-as-index",
            "a=[2,4] b=[17,19,23] Yield b[Count elements for x in a where x>0 End count] plus b[Sum of i for x at i in a End sum]",
        ),
        (
            "focus-aggregate-as-assignment-rhs",
            "a=[2,3] Set a[0] to Sum of x plus i for x at i in a End sum Yield a[0]",
        ),
        (
            "focus-aggregate-as-statement-guard",
            "values=[2,1] If Count elements for x in values where x>1 End count==1 then Display Sum of x for x in values End sum End if Yield 0",
        ),
        (
            "focus-aggregate-in-early-return",
            "Function total(values:borrow Array<Int>) returns Int If Count elements for x in values where x<0 End count>0 then Return Sum of x for x in values End sum End if Return 0 End function a=[9,-3] Yield total(a)",
        ),
        (
            "focus-count-empty",
            "a=newIntArray(0,0) Yield Count elements for x at i in a where the current element divided by the current index>0 End count",
        ),
        (
            "focus-sum-empty",
            "a=newIntArray(0,0) Yield Sum of 1 divided by the current element for x in a where 1/0>0 End sum",
        ),
        (
            "focus-filter-skips-projection",
            "a=[1,2] Yield Sum of 1/0 for x in a where false End sum",
        ),
        (
            "focus-lazy-aggregate-arms",
            "a=[0] Display true or Count elements for x in a where 1/x>0 End count>1 Yield if false then Sum of 1/x for x in a End sum else 9",
        ),
        (
            "focus-aggregate-bounds",
            "a=newIntArray(4096,0) Display Count elements for x at i in a where i>=0 End count Yield Sum of the current index for x at i in a End sum",
        ),
        (
            "focus-order-filter-then-project",
            "Function keep(n:Int) returns Bool Display n Return n>0 End function Function project(n:Int) returns Int Display n*10 Return n*10 End function a=[2,0,1,-1] Yield Sum of project(x) for x in a where keep(x) End sum",
        ),
        (
            "focus-exclusive-parent-resumes",
            "Function revise(values:borrow mutable Array<Int>) returns Int n=Sum of the current element plus the current index for x at i in values End sum Set values[0] to n Return Count elements for x at i in values where x>i End count plus values[1] End function a=[3,5] y=revise(a) Display a[0] Yield y",
        ),
        (
            "focus-same-binders-separate-scopes",
            "a=[2,4] b=[5,3] x=Sum of v+i for v at i in a End sum y=Sum of v+i for v at i in b End sum Yield x+y",
        ),
        (
            "focus-repeated-results-in-loop",
            "a=[2,4,6] total=0 Compute 2 End compute For each outer at p in a do Compute the result plus p End compute Increase total by Count elements for inner at q in a where inner>outer and q>=the result End count End for Yield total plus the result",
        ),
        (
            "fault-sum-projection",
            "Function keep(n:Int) returns Bool Display n Return n>=0 End function Function project(n:Int) returns Int Display n*10 Return 10/n End function a=[2,0,1] Yield Sum of project(x) for x in a where keep(x) End sum",
        ),
        (
            "fault-nested-filter-cleanup",
            "Function visit(n:Int) returns Int Display n Return n End function a=[2,3] b=[1,0,4] Yield Sum of y for y in a where visit(y)>0 and Count elements for x at i in b where y divided by visit(the current element)>i End count>0 End sum",
        ),
        (
            "fault-filter-precedes-projection",
            "Function project(n:Int) returns Int Display n Return n End function a=[7,8] b=[1] Display 7 Yield Sum of project(x) for x at i in a where b[i+1]>0 End sum",
        ),
        (
            "fault-target-width-intermediate-sum",
            "a=[2147483647,1,-1] Display 17 Yield Sum of the current element for x in a End sum",
        ),
        (
            "fault-array-capacity-before-traversal",
            "Display 12 a=newIntArray(4097,0) Yield Count elements for x in a where x>0 End count",
        ),
    ] {
        cases.push(Case::single(id, source));
    }

    for (id, source, diagnostic) in [
        (
            "reject-count-missing-filter",
            "a=[1] Yield Count elements for x in a End count",
            "G006",
        ),
        (
            "reject-count-wrong-closer",
            "a=[1] Yield Count elements for x in a where true End Count",
            "G006",
        ),
        (
            "reject-sum-wrong-closer",
            "a=[1] Yield Sum of x for x in a End count",
            "G006",
        ),
        (
            "reject-sum-nonnamed-source",
            "Yield Sum of x for x in [2,3] End sum",
            "G006",
        ),
        (
            "reject-count-integer-condition",
            "a=newIntArray(0,0) Yield Count elements for x in a where the current element End count",
            "G005",
        ),
        (
            "reject-sum-integer-filter",
            "a=[2] Yield Sum of x for x at i in a where the current index End sum",
            "G005",
        ),
        (
            "reject-sum-boolean-projection",
            "a=[2] Yield Sum of x>0 for x in a where false End sum",
            "G005",
        ),
        (
            "reject-count-scalar-source",
            "a=2 Yield Count elements for x in a where true End count",
            "G005",
        ),
        (
            "reject-count-duplicate-binder",
            "a=[1] Yield Count elements for x at x in a where true End count",
            "G009",
        ),
        (
            "reject-sum-shadowing",
            "a=[1] x=0 Yield Sum of x for x in a End sum",
            "G009",
        ),
        (
            "reject-sum-nested-projection-shadowing",
            "a=[1] Yield Sum of Sum of x for x in a End sum for x in a End sum",
            "G009",
        ),
        (
            "reject-count-source-before-binder",
            "Yield Count elements for a in a where true End count",
            "G001",
        ),
        (
            "reject-count-name-after-end",
            "a=[1] Yield Count elements for v in a where true End count+v",
            "G001",
        ),
        (
            "reject-sum-index-after-end",
            "a=[1] Yield Sum of v for v at i in a End sum+i",
            "G001",
        ),
        (
            "reject-count-nearest-missing-index",
            "a=[1] Yield Sum of Count elements for inner in a where the current index>0 End count for outer at i in a End sum",
            "G001",
        ),
        (
            "reject-sum-nearest-missing-index",
            "a=[1] Yield Count elements for outer at i in a where Sum of the current index for inner in a End sum>0 End count",
            "G001",
        ),
        (
            "reject-context-across-function",
            "Function element() returns Int Return the current element End function a=[1] Yield Sum of element() for x in a End sum",
            "G001",
        ),
        (
            "reject-count-first-result",
            "a=[1] Compute Count elements for x in a where the result>0 End count End compute Yield 0",
            "G006",
        ),
        (
            "reject-sum-moved-source",
            "a=[1] b=a Yield Sum of the current element for x in a End sum",
            "G017",
        ),
        (
            "reject-count-source-consumption",
            "Function take(v:Array<Int>) returns Bool Return length(v)>0 End function a=[1] Yield Count elements for x in a where take(a) End count",
            "G017",
        ),
        (
            "reject-sum-source-exclusive-argument",
            "Function change(v:borrow mutable Array<Int>) returns Int Set v[0] to 3 Return 3 End function a=[2] Yield Sum of change(a) for x in a End sum",
            "G017",
        ),
        (
            "reject-sum-after-exclusive-argument",
            "Function f(a:borrow mutable Array<Int>,n:Int) returns Int Return n End function a=[2] Yield f(a,Sum of x for x in a End sum)",
            "G017",
        ),
        (
            "reject-count-move-other-owner-on-back-edge",
            "Function take(v:Array<Int>) returns Bool Return length(v)>0 End function a=[1] b=[2] Yield Count elements for x in a where take(b) End count",
            "G016",
        ),
    ] {
        cases.push(Case::reject(id, source, diagnostic));
    }
    cases
}

fn seeded_cases() -> Vec<Case> {
    let mut state = 0x9cf0_47a1u32;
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
        ">=",
    ];
    let mut cases = Vec::with_capacity(64);
    for (sample, comparison) in comparisons.into_iter().enumerate() {
        let a = 2 + next() % 20;
        let b = 1 + next() % 12;
        let c = 2 + next() % 15;
        let d = 1 + next() % 9;
        let cutoff = 1 + next() % 10;
        let flag = ["true", "false"][sample % 2];
        let arrays = format!("left=[{a},-{b},{c},{sample}] right=[{d},{b},-{c},{a}]");

        let programs = [
            (
                "count-snapshot",
                format!(
                    "{arrays} Compute {cutoff} End compute Yield Count elements for value at position in left where the current element plus the current index {comparison} the result End count"
                ),
            ),
            (
                "sum-filtered",
                format!(
                    "{arrays} Compute {cutoff} End compute Yield Sum of the current element times (the current index plus 1) for value at position in right where the current element modulo the result {comparison} 0 End sum"
                ),
            ),
            (
                "sum-count-dependent",
                format!(
                    "{arrays} Yield Sum of Count elements for inner at q in right where the current element {comparison} outer and the current index>=p End count plus the current element for outer at p in left End sum"
                ),
            ),
            (
                "count-sum-dependent",
                format!(
                    "{arrays} Yield Count elements for outer at p in left where Sum of the current element minus outer for inner at q in right where the current index>=p End sum {comparison} the current element plus the current index End count"
                ),
            ),
            (
                "count-count-same-source",
                format!(
                    "{arrays} a=Count elements for outer at p in left where Count elements for inner at q in left where the current index>p and the current element {comparison} outer End count>0 and the current element>0 End count Yield a+length(left)"
                ),
            ),
            (
                "sum-sum-same-source",
                format!(
                    "{arrays} Compute {cutoff} End compute Yield Sum of outer+Sum of (if the current element {comparison} outer then the current index+p else the result) for inner at q in left End sum plus the current index for outer at p in left where the current element>0 End sum"
                ),
            ),
            (
                "snapshot-and-lazy-arms",
                format!(
                    "{arrays} Compute {cutoff} End compute Compute if {flag} then Sum of the current element for x in left where x {comparison} the result End sum else Count elements for x in right where x {comparison} the result End count End compute Yield the result"
                ),
            ),
            (
                "shared-parameter",
                format!(
                    "Function eligible(values:borrow Array<Int>,threshold:Int) returns Int Return Sum of the current index+the current element for x at i in values where x {comparison} threshold End sum End function {arrays} Display eligible(left,{cutoff}) Yield eligible(right,{d})"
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
