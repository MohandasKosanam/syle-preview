//! SYL-LANG-003, SYL-GRAM-001, SYL-GRAM-002, SYL-COMP-002, SYL-MEM-002 and SYL-EXEC-001.
use super::project_cases::{Expected, Tree};
use std::{collections::BTreeMap, fmt::Write};

pub type Case = (Tree, Vec<u8>);

fn case(id: impl Into<String>, src: impl AsRef<[u8]>, want: Expected, drops: &[i128]) -> Case {
    (
        Tree {
            id: id.into(),
            files: BTreeMap::from([("main.syl".into(), src.as_ref().to_vec())]),
            want: [want.clone(), want],
            drops: drops.to_vec(),
            fail: 0,
        },
        Vec::new(),
    )
}

fn run(
    id: impl Into<String>,
    src: impl AsRef<[u8]>,
    out: impl Into<String>,
    drops: &[i128],
) -> Case {
    case(id, src, Expected::Run("ok", out.into()), drops)
}

fn reject(id: &str, src: &str, code: &'static str) -> Case {
    case(id, src, Expected::Reject("main.syl", code), &[])
}

fn fault(
    id: &str,
    src: impl AsRef<[u8]>,
    code: &'static str,
    out: &str,
    drops: &[i128],
    fail: usize,
) -> Case {
    let mut fixture = case(id, src, Expected::Run(code, out.into()), drops);
    fixture.0.fail = fail;
    fixture
}

fn hand_written() -> Vec<Case> {
    let mut cases = vec![
        run(
            "collect-empty",
            "src=newIntArray(0,0) out=Collect of 1/item for item in src End collect Yield length(out)",
            "0\n",
            &[2, 1],
        ),
        run(
            "collect-all-rejected",
            "src=[1,2,3] out=Collect of 1/0 for item in src where item<0 End collect Yield length(out)",
            "0\n",
            &[2, 1],
        ),
        run(
            "collect-prefix-and-independence",
            "src=[32,7,91,2] out=Collect of item+1 for item in src where item<10 End collect Set src[1] to 20 Set out[1] to 40 Display out[0] Display src[1] Display out[1] Yield length(out)",
            "8\n20\n40\n2\n",
            &[2, 1],
        ),
        fault(
            "collect-uninitialized-suffix",
            "src=[4,5,6] out=Collect of item for item in src where item==5 End collect Display out[0] Display out[1] Yield 0",
            "R007",
            "5\n",
            &[2, 1],
            0,
        ),
        run(
            "collect-bool-capacity",
            "src=[0,1,2,3,4] out=Collect of item%2==0 for item at ix in src where ix<3 End collect Display out[0] Display out[1] Display out[2] Yield length(out)",
            "true\nfalse\ntrue\n3\n",
            &[2, 1],
        ),
        run(
            "collect-maximum",
            "src=newBoolArray(4096,true) out=Collect of ix for item at ix in src where item End collect Display out[4095] Yield length(out)",
            "4095\n4096\n",
            &[2, 1],
        ),
        run(
            "collect-skipped",
            "src=[1] out=newIntArray(0,0) If false then Set out to Collect of item/0 for item in src End collect End if Yield length(out)",
            "0\n",
            &[2, 1],
        ),
        run(
            "collect-nested-in-projection",
            "Function first(v:Array<Int>) returns Int Return v[0] End function src=[1,2] other=[3] out=Collect of first(Collect of y+item for y in other End collect) for item in src End collect Display out[0] Yield out[1]",
            "4\n5\n",
            &[4, 5, 3, 2, 1],
        ),
        run(
            "collect-shared-source",
            "src=[1,3] out=Collect of item+src[ix] for item at ix in src where Count elements for other in src where other>=item End count>0 End collect Display out[0] Yield out[1]",
            "2\n6\n",
            &[2, 1],
        ),
        run(
            "collect-exclusive-resumes",
            "Function modify(v:borrow mutable Array<Int>) returns Int out=Collect of item+10 for item in v End collect Set v[0] to out[0] Return length(out) End function src=[1,2] Display modify(src) Yield src[0]",
            "2\n11\n",
            &[2, 1],
        ),
        run(
            "collect-owned-return",
            "Function build(v:borrow Array<Bool>) returns Array<Int> Return Collect of ix for item at ix in v where item End collect End function src=[false,true] out=build(src) Yield out[0]",
            "1\n",
            &[2, 1],
        ),
        run(
            "collect-contextual-words",
            "Collect=8 Count=5 collect=[3] count=1 Display Collect of=4 Display Count elements=2 out=Collect of Collect+v for v in collect End collect Display out[0] Yield Count elements for v in collect where v>count End count",
            "8\n5\n11\n1\n",
            &[2, 1],
        ),
        run(
            "collect-contextual-unary",
            "Collect=7 Display -Collect Yield 10-Collect",
            "-7\n3\n",
            &[],
        ),
        run(
            "collect-contextual-function",
            "Function Collect(x:Int) returns Int Return x+1 End function Function Count(x:Int) returns Int Return x*2 End function Display Collect(9) Yield Count(7)",
            "10\n14\n",
            &[],
        ),
        reject(
            "collect-bare-opener",
            "src=[1] out=Collect item for item in src End collect Yield 0",
            "G002",
        ),
        reject(
            "collect-terminator",
            "src=[1] out=Collect of item for item in src End count Yield 0",
            "G006",
        ),
        reject(
            "collect-missing-source",
            "out=Collect of item for item in src End collect Yield 0",
            "G001",
        ),
        reject(
            "collect-source-before-binder",
            "out=Collect of item for item in item End collect Yield 0",
            "G001",
        ),
        reject(
            "collect-source-must-be-named",
            "out=Collect of item for item in [1] End collect Yield 0",
            "G006",
        ),
        reject(
            "collect-non-array-source",
            "src=2 out=Collect of item for item in src End collect Yield 0",
            "G005",
        ),
        reject(
            "collect-owned-projection",
            "src=newIntArray(0,0) out=Collect of \"text\" for item in src End collect Yield 0",
            "G005",
        ),
        reject(
            "collect-filter-type",
            "src=newIntArray(0,0) out=Collect of item for item in src where item End collect Yield 0",
            "G005",
        ),
        reject(
            "collect-shadowing",
            "src=[1] item=4 out=Collect of item for item in src End collect Yield 0",
            "G009",
        ),
        reject(
            "collect-index-shadowing",
            "src=[1] out=Collect of item for item at item in src End collect Yield 0",
            "G009",
        ),
        reject(
            "collect-binder-expired",
            "src=[1] out=Collect of item for item at ix in src End collect Yield ix",
            "G001",
        ),
        reject(
            "collect-source-exclusive-conflict",
            "Function change(v:borrow mutable Array<Int>) returns Int Set v[0] to 9 Return 9 End function src=[1] out=Collect of change(src) for item in src End collect Yield 0",
            "G017",
        ),
        reject(
            "collect-source-move-conflict",
            "Function consume(v:Array<Int>) returns Int Return length(v) End function src=[1] out=Collect of consume(src) for item in src End collect Yield 0",
            "G017",
        ),
        run(
            "count-empty",
            "src=newBoolArray(0,false) Yield Count elements for item in src where 1/0==0 End count",
            "0\n",
            &[1],
        ),
        run(
            "count-max",
            "src=newIntArray(4096,42) Yield Count elements for item at ix in src where item==42 and ix>=0 End count",
            "4096\n",
            &[1],
        ),
        run(
            "count-skipped",
            "src=[1] Yield if true then 12 else Count elements for item in src where item/0==0 End count",
            "12\n",
            &[1],
        ),
        run(
            "count-exclusive-resumes",
            "Function modify(v:borrow mutable Array<Int>) returns Int n=Count elements for item in v where item>1 End count Set v[0] to n Return n End function src=[1,2,3] Display modify(src) Yield src[0]",
            "2\n2\n",
            &[1],
        ),
        run(
            "count-negative-precedence",
            "src=[1,2] Display -Count elements for item in src where item>1 End count Yield 10-Count elements for item in src where true End count",
            "-1\n8\n",
            &[1],
        ),
        fault(
            "count-fault",
            "Function keep(v:Int) returns Bool Display v Return 10/v>0 End function src=[2,0,1] Yield Count elements for item in src where keep(item) End count",
            "R002",
            "2\n0\n",
            &[1],
            0,
        ),
        reject(
            "count-terminator",
            "src=[true] Yield Count elements for item in src where item End collect",
            "G006",
        ),
        reject(
            "count-missing-predicate",
            "src=[true] Yield Count elements for item in src End count",
            "G006",
        ),
        reject(
            "count-predicate-type",
            "src=newIntArray(0,0) Yield Count elements for item in src where item End count",
            "G005",
        ),
        reject(
            "count-source-before-binder",
            "Yield Count elements for item in item where item End count",
            "G001",
        ),
        reject(
            "count-source-must-be-named",
            "Yield Count elements for item in [true] where item End count",
            "G006",
        ),
        reject(
            "count-escaped-binder",
            "src=[true] n=Count elements for item in src where item End count Display item Yield n",
            "G001",
        ),
        reject(
            "count-source-exclusive-conflict",
            "Function change(v:borrow mutable Array<Int>) returns Bool Set v[0] to 9 Return true End function src=[1] Yield Count elements for item in src where change(src) End count",
            "G017",
        ),
    ];
    let build = "Function project(v:Int) returns Int Display v Return 100/v End function src=[2,0,5] out=Collect of project(item) for item in src End collect Yield length(out)";
    cases.extend([
        fault("collect-partial-fault", build, "R002", "2\n0\n", &[2, 1], 0),
        fault("collect-allocation-fault", build, "R006", "", &[1], 2),
        fault("collect-empty-allocation-fault", "src=newBoolArray(0,false) out=Collect of item for item in src End collect Yield length(out)", "R006", "", &[1], 2),
        fault("collect-filter-fault", "Function keep(v:Int) returns Bool Display v Return 10/v>0 End function src=[5,0,1] out=Collect of item for item in src where keep(item) End collect Yield length(out)", "R002", "5\n0\n", &[2, 1], 0),
        fault("collect-ranked-fault", "Function first(v:Array<Int>) returns Int Return v[0] End function Function finish(a:Array<Int>, value:Int) returns Int Return value End function src=[2,0] other=[1] Yield finish([9],first(Collect of first(Collect of y/item for y in other End collect) for item in src End collect))", "R002", "", &[5, 6, 4, 3, 2, 1], 0),
    ]);
    let mut imported = run(
        "collect-module-source",
        "Import \"lib.syl\" as m src=[1,2] out=m::build(src) Yield Count elements for bit in out where bit End count",
        "1\n",
        &[2, 1],
    );
    imported.0.files.insert("lib.syl".into(), b"Export Function build(v:borrow Array<Int>) returns Array<Bool> Return Collect of item%2==0 for item in v End collect End function".to_vec());
    cases.push(imported);
    let mut width = run(
        "collect-width-arithmetic",
        "src=[2147483647] out=Collect of item+1 for item in src End collect Yield out[0]",
        "2147483648\n",
        &[2, 1],
    );
    width.0.want[0] = Expected::Run("R001", String::new());
    cases.push(width);
    cases.push(fault(
        "collect-demo-allocation-fault",
        include_bytes!("../../examples/evolution/declarative/allocation-fault.syl"),
        "R006",
        "before\n",
        &[1],
        2,
    ));
    cases
}

fn boundaries() -> Vec<Case> {
    let mut cases = Vec::new();
    for (id, src, out, drops) in [
        (
            "collect-bool-bool",
            "src=[true,false] out=Collect of not item for item in src End collect Display out[0] Display out[1] Yield length(out)",
            "false\ntrue\n2\n",
            &[2, 1][..],
        ),
        (
            "collect-bool-int",
            "src=[false,true] out=Collect of if item then 8 else 6 for item in src End collect Display out[0] Yield out[1]",
            "6\n8\n",
            &[2, 1],
        ),
        (
            "collect-first-only",
            "src=[4,0,0] out=Collect of 12/item for item at ix in src where ix==0 End collect Display length(out) Yield out[0]",
            "1\n3\n",
            &[2, 1],
        ),
        (
            "collect-last-only",
            "src=[0,0,4] out=Collect of 12/item for item at ix in src where ix==2 End collect Display length(out) Yield out[0]",
            "1\n3\n",
            &[2, 1],
        ),
        (
            "collect-all-from-singleton",
            "src=[-1] out=Collect of item for item in src where true End collect Display length(out) Yield out[0]",
            "1\n-1\n",
            &[2, 1],
        ),
        (
            "collect-same-binding-replaced",
            "src=[2,4] Set src to Collect of item+1 for item in src End collect Display src[0] Yield src[1]",
            "3\n5\n",
            &[1, 2],
        ),
        (
            "collect-moved-result",
            "src=[2] out=Collect of item for item in src End collect moved=out Yield moved[0]+src[0]",
            "4\n",
            &[2, 1],
        ),
        (
            "collect-generic-projection",
            "Function id<T>(v:T) returns T Return v End function src=[1,4] out=Collect of id(item==4) for item in src End collect Display out[0] Display out[1] Yield length(out)",
            "false\ntrue\n2\n",
            &[2, 1],
        ),
        (
            "collect-generic-helper",
            "Function copy<T>(v:borrow Array<Int>,tag:T) returns Array<Int> Return Collect of item for item in v End collect End function src=[7] left=copy(src,true) right=copy(src,3) Yield left[0]+right[0]",
            "14\n",
            &[3, 2, 1],
        ),
        (
            "collect-inside-literal",
            "Function first(v:Array<Int>) returns Int Return v[0] End function src=[4] out=[first(Collect of item for item in src End collect),9] Yield out[0]+out[1]",
            "13\n",
            &[3, 2, 1],
        ),
        (
            "collect-while-lifetime",
            "src=[3] total=0 i=0 While i<3 do out=Collect of item+i for item in src End collect Set total to total+out[0] Set i to i+1 End while Yield total",
            "12\n",
            &[2, 3, 4, 1],
        ),
        (
            "collect-whitespace",
            "src = [2] out = Collect\n of (item * 4) for\n item in src\n where\n true End\n collect. Yield out[0].",
            "8\n",
            &[2, 1],
        ),
        (
            "collect-filter-short-circuit",
            "src=[1] out=Collect of 10/item for item in src where false and 1/0==0 End collect Yield length(out)",
            "0\n",
            &[2, 1],
        ),
        (
            "collect-filter-reads-index",
            "src=[1,2,3,4] out=Collect of ix for item at ix in src where item==src[ix] and ix%2==0 End collect Display out[0] Yield out[1]",
            "0\n2\n",
            &[2, 1],
        ),
        (
            "collect-short-circuit-projection",
            "src=[true,false] out=Collect of item or 1/0==0 for item in src where item End collect Display out[0] Yield length(out)",
            "true\n1\n",
            &[2, 1],
        ),
        (
            "collect-at-0",
            "src=[9] out=Collect of ix for item at ix in src End collect Yield out[0]",
            "0\n",
            &[2, 1],
        ),
        (
            "collect-expression-as-argument",
            "Function first(v:Array<Int>,marker:Int) returns Int Return v[0]+marker End function src=[3] Yield first(Collect of item+1 for item in src End collect,20)",
            "24\n",
            &[2, 1],
        ),
        (
            "count-all-false",
            "src=[false,false] Yield Count elements for item in src where item End count",
            "0\n",
            &[1],
        ),
        (
            "count-all-true",
            "src=[true,true] Yield Count elements for item in src where item End count",
            "2\n",
            &[1],
        ),
        (
            "count-bool-negated",
            "src=[false,true,false] Yield Count elements for item in src where not item End count",
            "2\n",
            &[1],
        ),
        (
            "count-uses-index",
            "src=[true,true,true] Yield Count elements for item at ix in src where item and ix>0 End count",
            "2\n",
            &[1],
        ),
        (
            "count-shared-length",
            "src=[2,5] Yield Count elements for item in src where item>length(src) End count",
            "1\n",
            &[1],
        ),
        (
            "count-nested",
            "src=[1,2,3] Yield Count elements for item in src where Count elements for other in src where other<item End count==1 End count",
            "1\n",
            &[1],
        ),
        (
            "count-loop-boundary",
            "src=[3,7] total=0 For each item in src do Set total to total+Count elements for other in src where other>=item End count End for Yield total",
            "3\n",
            &[1],
        ),
        (
            "count-word-boundary",
            "Count=8 Display Count elements=2 Display elements Yield Count",
            "8\n2\n8\n",
            &[],
        ),
        (
            "count-as-argument",
            "Function addPair(v:Int,w:Int) returns Int Return v+w End function src=[8,9] Yield addPair(3,Count elements for item in src where item==9 End count)",
            "4\n",
            &[1],
        ),
        (
            "count-literal-member",
            "src=[true,false] out=[Count elements for item in src where item End count,9] Yield out[0]+out[1]",
            "10\n",
            &[2, 1],
        ),
        (
            "count-short-circuit",
            "src=[1] Yield Count elements for item in src where true or 1/0==0 End count",
            "1\n",
            &[1],
        ),
        (
            "count-and-false",
            "src=[1,2] Yield Count elements for item in src where false and item/0==1 End count",
            "0\n",
            &[1],
        ),
        (
            "count-punctuation",
            "src=[true] Yield Count\n elements\n for item in src where (item) End\n count.",
            "1\n",
            &[1],
        ),
        (
            "count-scope-reentry",
            "src=[true] first=Count elements for item at ix in src where ix==0 End count second=Count elements for item at ix in src where item End count Yield first+second",
            "2\n",
            &[1],
        ),
    ] {
        cases.push(run(id, src, out, drops));
    }
    for (id, src, code) in [
        (
            "collect-missing-for",
            "src=[1] out=Collect of item item in src End collect Yield 0",
            "G006",
        ),
        (
            "collect-missing-in",
            "src=[1] out=Collect of item for item src End collect Yield 0",
            "G006",
        ),
        (
            "collect-missing-end",
            "src=[1] out=Collect of item for item in src Yield 0",
            "G006",
        ),
        (
            "collect-mid-punctuation",
            "src=[1] out=Collect of item for item in src. End collect Yield 0",
            "G006",
        ),
        (
            "collect-record-projection",
            "Record R(a:Int) src=[1] out=Collect of New record R(item) for item in src End collect Yield 0",
            "G005",
        ),
        (
            "collect-array-projection",
            "src=[1] out=Collect of [item] for item in src End collect Yield 0",
            "G005",
        ),
        (
            "collect-bool-index-mismatch",
            "src=[true] out=Collect of ix for item at ix in src where ix End collect Yield 0",
            "G005",
        ),
        (
            "collect-source-moved",
            "src=[1] moved=src out=Collect of item for item in src End collect Yield 0",
            "G017",
        ),
        (
            "collect-filter-exclusive-conflict",
            "Function change(v:borrow mutable Array<Int>) returns Bool Set v[0] to 9 Return true End function src=[1] out=Collect of item for item in src where change(src) End collect Yield 0",
            "G017",
        ),
        (
            "collect-prepared-exclusive-conflict",
            "Function combine(v:borrow mutable Array<Int>,w:Array<Int>) returns Int Return length(w) End function src=[1] Yield combine(src,Collect of item for item in src End collect)",
            "G017",
        ),
        (
            "collect-filter-moves-outer",
            "Function use(v:Text) returns Bool Return true End function src=[1] t=\"x\" out=Collect of item for item in src where use(t) End collect Yield 0",
            "G016",
        ),
        (
            "collect-projection-moves-outer",
            "Function use(v:Text) returns Int Return 1 End function src=[1] t=\"x\" out=Collect of use(t) for item in src End collect Yield 0",
            "G016",
        ),
        (
            "collect-skipped-ill-typed",
            "src=[1] If false then out=Collect of item for item in src where 3 End collect End if Yield 0",
            "G005",
        ),
        (
            "count-source-not-array",
            "src=1 Yield Count elements for item in src where true End count",
            "G005",
        ),
        (
            "count-binding-shadow",
            "src=[1] item=2 Yield Count elements for item in src where true End count",
            "G009",
        ),
        (
            "count-index-shadow",
            "src=[1] Yield Count elements for item at item in src where true End count",
            "G009",
        ),
        (
            "count-after-owner-move",
            "src=[1] moved=src Yield Count elements for item in src where true End count",
            "G017",
        ),
        (
            "count-moves-outer",
            "Function use(v:Text) returns Bool Return true End function src=[1] t=\"x\" Yield Count elements for item in src where use(t) End count",
            "G016",
        ),
        (
            "count-prepared-exclusive-conflict",
            "Function use(v:borrow mutable Array<Int>,count:Int) returns Int Return count End function src=[1] Yield use(src,Count elements for item in src where true End count)",
            "G017",
        ),
        (
            "count-skipped-ill-typed",
            "src=[1] Yield if false then Count elements for item in src where item End count else 0",
            "G005",
        ),
        (
            "count-missing-end",
            "src=[1] Yield Count elements for item in src where true",
            "G006",
        ),
    ] {
        cases.push(reject(id, src, code));
    }
    cases.push(fault(
        "collect-negative-index",
        "src=[5] out=Collect of item for item in src End collect Yield out[-1]",
        "R007",
        "",
        &[2, 1],
        0,
    ));
    cases.push(fault(
        "collect-empty-capacity-bounds",
        "src=[5] out=Collect of item for item in src where false End collect Yield out[0]",
        "R007",
        "",
        &[2, 1],
        0,
    ));
    cases.push(fault(
        "collect-projection-stops",
        "src=[1,2] out=Collect of src[item] for item in src End collect Yield length(out)",
        "R007",
        "",
        &[2, 1],
        0,
    ));
    cases
}

fn next(state: &mut u32) -> u32 {
    *state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
    *state >> 10
}

fn array(values: &[i32], bool_source: bool) -> String {
    let element = |value| {
        if bool_source {
            (value != 0).to_string()
        } else {
            i32::to_string(&value)
        }
    };
    if values.is_empty() {
        return if bool_source {
            "newBoolArray(0,false)"
        } else {
            "newIntArray(0,0)"
        }
        .into();
    }
    format!(
        "[{}]",
        values
            .iter()
            .copied()
            .map(element)
            .collect::<Vec<_>>()
            .join(",")
    )
}

fn seeded() -> Vec<Case> {
    let mut cases = Vec::new();
    for seed in 0..64u32 {
        let mut state = 0xED24_2026 ^ seed;
        let length = (next(&mut state) as usize + seed as usize) % 19;
        let bool_source = seed & 1 != 0;
        let bool_result = seed & 2 != 0;
        let values: Vec<_> = (0..length)
            .map(|_| {
                let value = (next(&mut state) % 31) as i32 - 15;
                if bool_source {
                    i32::from(value >= 0)
                } else {
                    value
                }
            })
            .collect();
        let source = array(&values, bool_source);
        let filter_kind = seed / 4 % 4;
        let filter = match filter_kind {
            0 => "true",
            1 => "false",
            2 => "ix%3==1",
            _ if bool_source => "item",
            _ => "item>=0",
        };
        let retained: Vec<_> = values
            .iter()
            .enumerate()
            .filter(|&(ix, item)| match filter_kind {
                0 => true,
                1 => false,
                2 => ix % 3 == 1,
                _ if bool_source => *item != 0,
                _ => *item >= 0,
            })
            .collect();
        let scalar = if bool_source {
            "(if item then 1 else 0)"
        } else {
            "item"
        };
        let projection = if bool_result {
            format!("{scalar}+ix>4")
        } else {
            format!("{scalar}*2-ix")
        };
        let mut stdout = String::new();
        for &(ix, &value) in &retained {
            if bool_result {
                writeln!(stdout, "{}", value + ix as i32 > 4).unwrap();
            } else {
                writeln!(stdout, "{}", value * 2 - ix as i32).unwrap();
            }
        }
        writeln!(stdout, "{}", retained.len()).unwrap();
        let condition = if seed & 16 != 0 && filter_kind == 0 {
            String::new()
        } else {
            format!(" where {filter}")
        };
        cases.push(run(
            format!("collect-seed-{seed:02}"),
            format!("src={source} out=Collect of {projection} for item at ix in src{condition} End collect For each result in out do Display result End for Yield length(out)"),
            stdout,
            &[2, 1],
        ));
        cases.push(run(
            format!("count-seed-{seed:02}"),
            format!(
                "src={source} Yield Count elements for item at ix in src where {filter} End count"
            ),
            format!("{}\n", retained.len()),
            &[1],
        ));
    }
    cases
}

// All pairs agree on stdout, stderr and exit. The loops use ordinary allocation
// and indexed writes, so their allocation and access observations can differ.
fn pairs() -> Vec<(Case, Case)> {
    let keep = "Function keep(n:Int) returns Bool Display n Return n%2==0 End function ";
    let project = "Function project(n:Int) returns Int Display n+100 Return n*10 End function ";
    let values = "src=[1,2,3,4] ";
    let collect_tail = " j=0 While j<n do Display out[j] Set j to j+1 End while Yield n";
    let index_collect = "out=newIntArray(length(src),0) n=0 i=0 While i<length(src) do v=src[i] If keep(v) then Set out[n] to project(v) Set n to n+1 End if Set i to i+1 End while";
    let int_collect =
        "out=Collect of project(item) for item in src where keep(item) End collect n=length(out)";
    let count = "Yield Count elements for item in src where keep(item) End count";
    let sum = "Yield Sum of 1 for item in src where keep(item) End sum";
    let count_while = "n=0 i=0 While i<length(src) do If keep(src[i]) then Set n to n+1 End if Set i to i+1 End while Yield n";
    let mut cases = vec![];
    let mut add =
        |id: &str, setup: &str, english: &str, conventional: &str, out: &str, drops: &[i128]| {
            cases.push((
                run(id, format!("{setup}{english}"), out, drops),
                run(
                    format!("{id}-conventional"),
                    format!("{setup}{conventional}"),
                    out,
                    drops,
                ),
            ));
        };
    add(
        "collect-equivalent-while",
        &format!("{keep}{project}{values}"),
        &format!("{int_collect}{collect_tail}"),
        &format!("{index_collect}{collect_tail}"),
        "1\n2\n102\n3\n4\n104\n20\n40\n2\n",
        &[2, 1],
    );
    add(
        "collect-equivalent-indexed",
        "src=[false,true,false] ",
        "out=Collect of not item for item at ix in src where ix!=1 End collect Display out[0] Display out[1] Yield length(out)",
        "out=newBoolArray(2,false) i=0 For each item at ix in src do If ix!=1 then Set out[i] to not item Set i to i+1 End if End for Display out[0] Display out[1] Yield length(out)",
        "true\ntrue\n2\n",
        &[2, 1],
    );
    add(
        "count-equivalent-sum",
        &format!("{keep}{values}"),
        count,
        sum,
        "1\n2\n3\n4\n2\n",
        &[1],
    );
    add(
        "count-equivalent-while",
        &format!("{keep}{values}"),
        count,
        count_while,
        "1\n2\n3\n4\n2\n",
        &[1],
    );
    cases
}

pub fn cases() -> Vec<Case> {
    hand_written()
        .into_iter()
        .chain(boundaries())
        .chain(seeded())
        .chain(pairs().into_iter().flat_map(|(a, b)| [a, b]))
        .collect()
}

// Accounting exercises focused resource and fault boundaries, while the complete
// uninstrumented executable matrix runs through the project harness.
pub fn accounted() -> Vec<Case> {
    hand_written()
        .into_iter()
        .filter(|(tree, _)| matches!(tree.want[1], Expected::Run(..)))
        .collect()
}
