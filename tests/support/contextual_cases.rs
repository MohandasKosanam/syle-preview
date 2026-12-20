//! SYL-GRAM-002, SYL-GRAM-003, SYL-COMP-002, SYL-MEM-002 and SYL-EXEC-001.
use std::collections::BTreeMap;

use super::project_cases::{Expected, Tree};

pub type Case = (Tree, Vec<u8>);

fn case(id: impl Into<String>, source: impl AsRef<str>, want: Expected) -> Case {
    (
        Tree {
            id: id.into(),
            files: BTreeMap::from([("main.syl".into(), source.as_ref().as_bytes().to_vec())]),
            want: [want.clone(), want],
            drops: Vec::new(),
            fail: 0,
        },
        Vec::new(),
    )
}

fn run(id: impl Into<String>, source: impl AsRef<str>, out: impl Into<String>) -> Case {
    case(id, source, Expected::Run("ok", out.into()))
}

fn fault(id: &str, source: &str, code: &'static str, out: &str) -> Case {
    case(id, source, Expected::Run(code, out.into()))
}

fn reject(id: &str, source: &str, code: &'static str) -> Case {
    case(id, source, Expected::Reject("main.syl", code))
}

fn drops(mut fixture: Case, order: &[i128]) -> Case {
    fixture.0.drops = order.to_vec();
    fixture
}

fn input(mut fixture: Case, data: &str) -> Case {
    fixture.1 = data.as_bytes().to_vec();
    fixture
}

fn module(mut fixture: Case, source: &str) -> Case {
    fixture
        .0
        .files
        .insert("rules.syl".into(), source.as_bytes().to_vec());
    fixture
}

fn counterpart(contextual: &Case, source: impl AsRef<str>) -> Case {
    let (contextual, stdin) = contextual;
    (
        Tree {
            id: format!("{}-explicit", contextual.id),
            files: BTreeMap::from([("main.syl".into(), source.as_ref().as_bytes().to_vec())]),
            want: contextual.want.clone(),
            drops: contextual.drops.clone(),
            fail: contextual.fail,
        },
        stdin.clone(),
    )
}

fn results() -> Vec<Case> {
    let mut cases: Vec<_> = [
        ("sequence", "Compute 125*8 End compute Compute the result-100 End compute Display the result Yield 0", "900\n0\n"),
        ("literal", "Compute 15 End compute Yield the result", "15\n"),
        ("negative", "Compute -15 End compute Yield the result", "-15\n"),
        ("zero", "Compute 0 End compute Yield the result", "0\n"),
        ("lower32", "Compute -2147483648 End compute Yield the result", "-2147483648\n"),
        ("upper32", "Compute 2147483647 End compute Yield the result", "2147483647\n"),
        ("precedence", "Compute 5 plus 2 times 6 minus 4 End compute Yield the result", "13\n"),
        ("operand", "Compute 6 End compute Yield (4+the result)*2", "20\n"),
        ("duplicate-read", "Compute 13 End compute Yield the result+the result", "26\n"),
        ("bool-display", "Compute true End compute Display the result Yield 0", "true\n0\n"),
        ("bool-false", "Compute not (7 is at least 5) End compute Display the result Yield 0", "false\n0\n"),
        ("bool-condition", "Compute 7 is at least 5 End compute If the result then Display 42 else Display 13 End if Yield 0", "42\n0\n"),
        ("bool-followed-by-int", "Compute false End compute Compute if the result then 9 else 7 End compute Yield the result", "7\n"),
        ("int-followed-by-bool", "Compute 7 End compute Compute the result is equal to 7 End compute Display the result Yield 0", "true\n0\n"),
        ("snapshot-set", "x=14 Compute x+1 End compute Set x to 90 Display x Yield the result", "90\n15\n"),
        ("snapshot-bound-copy", "Compute 15 End compute first=the result Compute the result+8 End compute Display first Yield the result", "15\n23\n"),
        ("explicit-names", "result=42 Compute 9 End compute Display result Yield the result", "42\n9\n"),
        ("if-inheritance", "Compute 3 End compute If true then Display the result End if Yield the result", "3\n3\n"),
        ("if-restore", "Compute 3 End compute If true then Compute the result+7 End compute Display the result End if Yield the result", "10\n3\n"),
        ("else-inheritance", "Compute 3 End compute If false then Compute 8 End compute else Display the result End if Yield the result", "3\n3\n"),
        ("else-restore", "Compute 3 End compute If false then Display the result else Compute the result+6 End compute Display the result End if Yield the result", "9\n3\n"),
        ("deep-restore", "Compute 3 End compute If true then Compute 9 End compute If true then Compute the result+1 End compute Display the result End if Display the result End if Yield the result", "10\n9\n3\n"),
        ("branch-replacement", "Compute 1 End compute If true then Compute the result+1 End compute Compute the result+1 End compute Display the result End if Yield the result", "3\n1\n"),
        ("lazy-rhs", "Compute if false then 1/0 else 2 End compute Yield the result", "2\n"),
        ("lazy-bool", "Compute false and (1/0==0) End compute Display the result Yield 0", "false\n0\n"),
        ("repeat-fresh", "Compute 7 End compute Repeat 3 do Display the result Compute the result+1 End compute Display the result End repeat Yield the result", "7\n8\n7\n8\n7\n8\n7\n"),
        ("repeat-captures-count", "Compute 2 End compute Repeat the result do Compute 0 End compute Display the result End repeat Yield the result", "0\n0\n2\n"),
        ("repeat-zero", "Compute 8 End compute Repeat 0 do Compute 100 End compute Display the result End repeat Yield the result", "8\n"),
        ("while-fresh", "n=2 Compute 3 End compute While n>0 do Compute the result+n End compute Display the result Decrease n by 1 End while Yield the result", "5\n4\n3\n"),
        ("while-guard", "n=2 Compute true End compute While the result and n>0 do Compute false End compute Display the result Decrease n by 1 End while Display the result Yield n", "false\nfalse\ntrue\n0\n"),
        ("nested-repeat-while", "Compute 2 End compute Repeat 2 do Compute the result*2 End compute n=1 While n>0 do Compute the result*2 End compute Display the result Decrease n by 1 End while Display the result End repeat Yield the result", "8\n4\n8\n4\n2\n"),
        ("function-root", "Function apply(n:Int) returns Int Compute n*2 End compute Return the result End function Compute 15 End compute Display apply(the result) Yield the result", "30\n15\n"),
        ("function-per-call", "Function apply(n:Int) returns Bool Compute n>0 End compute Return the result End function Display apply(1) Display apply(-1) Yield 0", "true\nfalse\n0\n"),
        ("different-functions", "Function left(n:Int) returns Int Compute n+1 End compute Return the result End function Function right(n:Int) returns Int Compute n+2 End compute Return the result End function Compute 3 End compute Display left(the result) Display right(the result) Yield the result", "4\n5\n3\n"),
        ("recursive-after-child", "Function sum(n:Int) returns Int Compute n End compute child=if n>0 then sum(n-1) else 0 Return child+the result End function Yield sum(4)", "10\n"),
        ("recursive-child-rhs", "Function sum(n:Int) returns Int Compute n End compute Compute if n>0 then sum(n-1)+the result else the result End compute Return the result End function Yield sum(6)", "21\n"),
        ("mutual-isolation", "Function left(n:Int) returns Int Compute n End compute child=if n>0 then right(n-1) else 0 Return child+the result End function Function right(n:Int) returns Int Compute n*10 End compute child=if n>0 then left(n-1) else 0 Return child+the result End function Yield left(3)", "24\n"),
        ("side-effect-once", "Function mark() returns Int Display 9 Return 7 End function Compute mark() End compute Display the result Yield the result+the result", "9\n7\n14\n"),
        ("left-to-right", "Function mark(n:Int) returns Int Display n Return n End function Compute mark(7)-mark(2) End compute Yield the result", "7\n2\n5\n"),
        ("field-value", "Record Score(n:Int) s=New record Score(4) Compute Field named n of s End compute Set Field named n of s to 16 Yield the result", "4\n"),
        ("conditional-guard", "Compute true End compute Yield if the result then 13 else 27", "13\n"),
        ("nested-call", "Function double(n:Int) returns Int Return n*2 End function Compute 17 End compute Compute double(the result) End compute Yield the result", "34\n"),
        ("match-selector", "Compute 8 End compute x=Some of (the result) Yield Match option x with Some val then val+the result None then 0 End match", "16\n"),
        ("match-initializer", "p=Success of (6) Compute Match result p with Ok value then value Error faultCode then faultCode End match End compute Yield the result", "6\n"),
        ("generic-bool", "Function id<T>(x:T) returns T Compute x End compute Return the result End function Display id(true) Yield 0", "true\n0\n"),
        ("generic-int", "Function id<T>(x:T) returns T Compute x End compute Return the result End function Yield id(5)", "5\n"),
        ("decimal-bool", "Compute false End compute Compute not the result End compute Display the result Yield 0", "true\n0\n"),
        ("compute-unused", "Function mark() returns Int Display 4 Return 6 End function Compute mark() End compute Yield 9", "4\n9\n"),
        ("cause-type-change", "Compute true End compute If the result then Compute 2 End compute Display the result End if Display the result Yield 0", "2\ntrue\n0\n"),
    ]
    .into_iter()
    .map(|(name, source, out)| run(format!("result-{name}"), source, out))
    .collect();
    cases.extend([
        input(run("result-read-cursor", "Function obtain() returns Int n=0 Read n Return n End function Compute obtain() End compute next=0 Read next Display next Yield the result+the result", "10\n8\n"), "4\n10\n"),
        input(run("result-snapshot-read", "n=2 Compute n End compute Read n Display n Yield the result", "9\n2\n"), "9\n"),
        drops(run("result-text-length", "word=\"référé\" Compute scalarLength(word) End compute Yield the result", "6\n"), &[1]),
        drops(run("result-text-palindrome", "word=\"été\" Compute whether word is a palindrome End compute Display the result Yield 0", "true\n0\n"), &[1]),
        drops(run("result-text-find", "word=\"😀xéx\" needle=\"é\" position=Find first occurrence of needle in word End find Compute Match option position with Some offset then offset None then -1 End match End compute Yield the result", "2\n"), &[2, 1]),
        drops(run("result-array-cell", "a=[2,4] Compute a[1] End compute Set a[1] to 90 Yield the result", "4\n"), &[1]),
        fault("result-fault-first", "Display 9 Compute 1/0 End compute Yield the result", "R002", "9\n"),
        fault("result-fault-replacement", "Compute 4 End compute Display the result Compute the result/0 End compute Display the result Yield 0", "R002", "4\n"),
        module(run("result-module-isolation", "Import \"rules.syl\" as rules Compute 7 End compute Display rules::cost(the result) Yield the result", "14\n7\n"),
            "Export Function cost(n:Int) returns Int Compute n*2 End compute Return the result End function"),
    ]);
    let mut upper64 = run(
        "result-upper64",
        "Compute 9223372036854775807 End compute Yield the result",
        "9223372036854775807\n",
    );
    upper64.0.want[0] = Expected::Reject("main.syl", "G008");
    cases.push(upper64);
    cases
}

fn collections() -> Vec<Case> {
    let mut cases: Vec<_> = [
        ("each-int", "a=[7,4] For each x in a do Display the current element End for Yield 0", "7\n4\n0\n", &[1][..]),
        ("each-index", "a=[7,4] For each x at p in a do Display the current index End for Yield 0", "0\n1\n0\n", &[1]),
        ("each-both", "a=[7,4] For each x at p in a do Display the current element+the current index End for Yield 0", "7\n5\n0\n", &[1]),
        ("each-copies", "a=[7,4] For each x at p in a do Set x to x+1 Set p to p+2 Display the current element+the current index End for Yield a[1]", "10\n8\n4\n", &[1]),
        ("each-bool", "a=[true,false] For each x at p in a do Display the current element Display the current index End for Yield 0", "true\n0\nfalse\n1\n0\n", &[1]),
        ("each-empty", "a=newIntArray(0,0) For each x at p in a do Display the current element+the current index End for Yield 7", "7\n", &[1]),
        ("each-guard", "a=[true,false] For each x in a do If the current element then Display 2 else Display 1 End if End for Yield 0", "2\n1\n0\n", &[1]),
        ("each-through-repeat", "a=[1,2] For each x at p in a do Repeat the current element do Display the current index End repeat End for Yield 0", "0\n1\n1\n0\n", &[1]),
        ("each-through-while", "a=[1,2] For each x at p in a do n=0 While n<the current element do Display the current index Increase n by 1 End while End for Yield 0", "0\n1\n1\n0\n", &[1]),
        ("each-nested", "a=[10,20] b=[3,5] For each x at p in a do For each y at q in b do Display x+the current element+p+the current index End for End for Yield 0", "13\n16\n24\n27\n0\n", &[2,1]),
        ("each-outer-named", "a=[10,20] b=[3] For each x at p in a do For each y in b do Display the current element+x+p End for End for Yield 0", "13\n24\n0\n", &[2,1]),
        ("each-restores-outer", "a=[7] b=[2] For each x at p in a do For each y at q in b do Display the current element End for Display the current element Display the current index End for Yield 0", "2\n7\n0\n0\n", &[2,1]),
        ("each-same-source", "a=[2,3] For each x in a do For each y at p in a do Display x*the current element+the current index End for End for Yield 0", "4\n7\n6\n10\n0\n", &[1]),
        ("each-count-nested", "a=[1,2] b=[1,2,3] For each x at p in a do Display Count elements for y at q in b where the current element>x and the current index>p End count End for Yield 0", "2\n1\n0\n", &[2,1]),
        ("each-sum-nested", "a=[1,2] b=[3,4] For each x in a do Display Sum of (x*the current element+the current index) for y at q in b End sum End for Yield 0", "8\n15\n0\n", &[2,1]),
        ("each-collect-nested", "a=[1,2] b=[3,4] For each x in a do c=Collect of x+the current element for y at p in b where the current index==1 End collect Display c[0] End for Yield 0", "5\n6\n0\n", &[3,4,2,1]),
        ("count-sample", "a=[85,32,76,25,91] Yield Count elements for mark in a where the current element is at least 35 End count", "3\n", &[1]),
        ("count-bool", "a=[true,false,true] Yield Count elements for flag in a where the current element End count", "2\n", &[1]),
        ("count-index", "a=[true,false,true] Yield Count elements for flag at p in a where the current index>0 and the current element End count", "1\n", &[1]),
        ("count-empty", "a=newIntArray(0,0) Yield Count elements for x at p in a where the current element>the current index End count", "0\n", &[1]),
        ("count-none", "a=[1,2] Yield Count elements for x at p in a where the current element<the current index End count", "0\n", &[1]),
        ("count-nested-sum", "a=[2,4] b=[2,3] Yield Count elements for x at p in a where the current element+the current index < Sum of the current element for y in b End sum End count", "1\n", &[2,1]),
        ("count-nested-count", "a=[1,2] b=[1,2,3] Yield Count elements for outer at p in a where Count elements for inner at q in b where the current element>=outer and the current index>=p End count >1 End count", "2\n", &[2,1]),
        ("count-sibling-restore", "a=[1,4] b=[9] Yield Count elements for outer at p in a where Count elements for inner at q in b where the current element==9 End count==1 and the current element>the current index+1 End count", "1\n", &[2,1]),
        ("collect-project-int", "a=[2,3] b=Collect of the current element*2+the current index for v at p in a End collect Display b[0] Yield b[1]", "4\n7\n", &[2,1]),
        ("collect-project-bool", "a=[3,5] b=Collect of the current element==5 for v in a End collect Display b[0] Display b[1] Yield length(b)", "false\ntrue\n2\n", &[2,1]),
        ("collect-filter", "a=[true,false,true] b=Collect of the current index for v at p in a where the current element End collect Display b[0] Yield b[1]", "0\n2\n", &[2,1]),
        ("collect-empty", "a=newIntArray(0,0) b=Collect of the current element+the current index for v at p in a End collect Yield length(b)", "0\n", &[2,1]),
        ("collect-no-projection", "a=[0,1] b=Collect of (1/the current element) for v in a where the current element>0 End collect Yield b[0]", "1\n", &[2,1]),
        ("collect-restores-projector", "a=[1,2] b=[3] c=Collect of the current element+Sum of the current element for inner in b End sum+the current index for outer at p in a End collect Display c[0] Yield c[1]", "4\n6\n", &[3,2,1]),
        ("collect-filter-before-project", "Function trace(n:Int) returns Int Display n Return n End function a=[2,5] b=Collect of trace(the current element) for v at p in a where trace(the current index)>0 End collect Yield b[0]", "0\n1\n5\n5\n", &[2,1]),
        ("sum-element", "a=[2,3,4] Yield Sum of the current element for v in a End sum", "9\n", &[1]),
        ("sum-index", "a=[2,3,4] Yield Sum of the current element*the current index for v at p in a End sum", "11\n", &[1]),
        ("sum-bool", "a=[true,false,true] Yield Sum of (if the current element then 1 else 0) for v in a End sum", "2\n", &[1]),
        ("sum-filter", "a=[2,3,4] Yield Sum of the current element for v at p in a where the current index==1 End sum", "3\n", &[1]),
        ("sum-absent-visits", "a=newIntArray(0,0) Yield Sum of the current element+the current index for v at p in a End sum", "0\n", &[1]),
        ("sum-nested", "a=[5,7] b=[2,3] Yield Sum of (Sum of the current element+outer+the current index+p for inner at q in b End sum) for outer at p in a End sum", "38\n", &[2,1]),
        ("sum-restores-outer", "a=[5,7] b=[2,3] Yield Sum of ((Sum of the current element for inner in b End sum)+the current element+the current index) for outer at p in a End sum", "23\n", &[2,1]),
        ("sum-called", "Function total(values:borrow Array<Int>) returns Int Return Sum of the current element+the current index for v at p in values End sum End function a=[4,5] Yield total(a)", "10\n", &[1]),
        ("sum-exclusive-reborrow", "Function total(values:borrow mutable Array<Int>) returns Int n=Sum of the current element+the current index for v at p in values End sum Set values[0] to 9 Return n End function a=[4,5] Display total(a) Yield a[0]", "10\n9\n", &[1]),
        ("compute-count", "a=[5,7] Compute 5 End compute Compute Count elements for v in a where the current element>the result End count End compute Yield the result", "1\n", &[1]),
        ("compute-each", "a=[5,7] Compute 10 End compute For each v at p in a do Compute the result+the current element+the current index End compute Display the result End for Yield the result", "15\n18\n10\n", &[1]),
        ("contextual-looking-binders", "a=[4] For each element at index in a do Display the current element+element+the current index+index End for Yield 0", "8\n0\n", &[1]),
        ("source-context-word", "index=[4,5] For each v at p in index do Display the current element+the current index End for Yield 0", "4\n6\n0\n", &[1]),
        ("source-outer-named", "values=[4,5] For each outer in values do Display Sum of outer+the current element for inner in values End sum End for Yield 0", "17\n19\n0\n", &[1]),
    ]
    .into_iter()
    .map(|(name, source, out, order)| drops(run(format!("collection-{name}"), source, out), order))
    .collect();
    cases.push(input(
        drops(run("collection-read-binder", "a=[2,3] For each x at p in a do Read x Read p Display the current element+the current index End for Yield a[0]", "17\n50\n2\n"), &[1]),
        "8\n9\n20\n30\n",
    ));
    cases
}

fn grammar() -> Vec<Case> {
    let mut cases: Vec<_> = [
        ("compute-name", "Compute=7 Yield Compute", "7\n"),
        ("compute-name-in-rhs", "Compute=7 Compute Compute+2 End compute Yield the result", "9\n"),
        ("compute-callable", "Function Compute(n:Int) returns Int Return n+1 End function Compute=3 Display Compute(Compute) Yield 0", "4\n0\n"),
        ("compute-parameter", "Function repeat(Compute:Int) returns Int Compute Compute+1 End compute Return the result End function Yield repeat(8)", "9\n"),
        ("compute-lowercase", "compute=7 Compute compute End compute Yield the result", "7\n"),
        ("take-period", "Compute 13 End compute. Display the result. Yield 0.", "13\n0\n"),
        ("newlines", "Compute\n3\nEnd\ncompute\nDisplay the\nresult\nYield 0", "3\n0\n"),
        ("tabs-and-crlf", "Compute\t4\r\nEnd compute\r\nYield the\tresult", "4\n"),
        ("result-assignment-boundary", "the=3 Display the result=4 Yield result", "3\n4\n"),
        ("current-assignment-boundary", "the=3 Display the current=4 Yield current", "3\n4\n"),
        ("result-binding-with-compute", "the=3 Compute 7 End compute Display the result=4 Display the result Yield result", "3\n7\n4\n"),
        ("ordinary-english-names", "Compute=1 compute=2 result=3 the=4 current=5 element=6 index=7 Yield Compute+compute+result+the+current+element+index", "28\n"),
        ("name-prefixes", "theoretical=2 resultCode=3 currentIndex=4 elementCount=5 Yield theoretical+resultCode+currentIndex+elementCount", "14\n"),
        ("standalone-the", "the=17 Compute 3 End compute Display the Yield the result", "17\n3\n"),
        ("callable-the", "Function the(n:Int) returns Int Return n+1 End function Yield the(4)", "5\n"),
        ("named-result-write", "result=2 Compute 9 End compute Set result to 8 Display result Yield the result", "8\n9\n"),
        ("repeat-spelling", "Compute 2 times 2 End compute Repeat the result do Display 4 End repeat Yield 0", "4\n4\n4\n4\n0\n"),
        ("comparison-spelling", "Compute 2 End compute Display the result is not equal to 8 Yield 0", "true\n0\n"),
    ]
    .into_iter()
    .map(|(name, source, out)| run(format!("grammar-{name}"), source, out))
    .collect();
    cases.extend(
        [
            ("legacy-missing-result", "Yield the result", "G006"),
            ("reserved-it", "Yield it", "G012"),
            ("reserved-it-after-compute", "Compute 3 End compute Yield it", "G012"),
            ("result-before-first", "Display the result Compute 1 End compute Yield 0", "G006"),
            ("result-self-read", "Compute the result End compute Yield 0", "G006"),
            ("result-branch-escape", "If true then Compute 1 End compute End if Yield the result", "G006"),
            ("result-after-two-branches", "If true then Compute 1 End compute else Compute 2 End compute End if Yield the result", "G006"),
            ("result-else-no-inheritance", "If true then Compute 1 End compute else Display the result End if Yield 0", "G006"),
            ("result-loop-escape", "Repeat 1 do Compute 1 End compute End repeat Yield the result", "G006"),
            ("result-loop-first-entry", "Repeat 2 do Display the result Compute 1 End compute End repeat Yield 0", "G006"),
            ("result-while-head", "While the result>0 do Compute 1 End compute End while Yield 0", "G006"),
            ("result-zero-loop-checked", "Repeat 0 do Display the result End repeat Yield 0", "G006"),
            ("result-static-lazy-branch", "Yield if false then the result else 0", "G006"),
            ("result-caller-isolation", "Function readResult() returns Int Return the result End function Compute 4 End compute Yield readResult()", "G006"),
            ("result-callee-isolation", "Function seed() returns Int Compute 12 End compute Return the result End function x=seed() Yield the result", "G006"),
            ("result-recursive-child-isolation", "Function recurse(n:Int) returns Int If n>0 then Compute n End compute End if Return if n>0 then recurse(n-1) else the result End function Yield recurse(2)", "G006"),
            ("missing-element", "Yield the current element", "G001"),
            ("missing-index", "Yield the current index", "G001"),
            ("missing-each-index", "a=[1] For each v in a do Display the current index End for Yield 0", "G001"),
            ("missing-collect-index", "a=[1] b=Collect of the current index for v in a End collect Yield 0", "G001"),
            ("missing-count-index", "a=[1] Yield Count elements for v in a where the current index>0 End count", "G001"),
            ("missing-sum-index", "a=[1] Yield Sum of the current index for v in a End sum", "G001"),
            ("missing-inner-index", "a=[1] For each outer at p in a do Display Sum of the current index for inner in a End sum End for Yield 0", "G001"),
            ("missing-inner-count-index", "a=[1] For each outer at p in a do Display Count elements for inner in a where the current index==0 End count End for Yield 0", "G001"),
            ("missing-inner-collect-index", "a=[1] For each outer at p in a do b=Collect of the current index for inner in a End collect End for Yield 0", "G001"),
            ("missing-index-static", "a=newIntArray(0,0) For each v in a do Display the current index End for Yield 0", "G001"),
            ("element-after-each", "a=[1] For each v in a do End for Yield the current element", "G001"),
            ("index-after-sum", "a=[1] n=Sum of the current index for v at p in a End sum Yield the current index", "G001"),
            ("element-after-count", "a=[1] n=Count elements for v in a where the current element>0 End count Yield the current element", "G001"),
            ("element-after-collect", "a=[1] b=Collect of the current element for v in a End collect Yield the current element", "G001"),
            ("element-in-callee", "Function readElement() returns Int Return the current element End function a=[1] For each v in a do Display readElement() End for Yield 0", "G001"),
            ("source-before-binders", "For each values in values do Display the current element End for Yield 0", "G001"),
            ("source-before-aggregate-binders", "Yield Sum of the current element for values in values End sum", "G001"),
            ("type-text", "Compute \"abc\" End compute Yield 0", "G005"),
            ("type-array", "Compute [1,2] End compute Yield 0", "G005"),
            ("type-tagged", "Compute Some of (1) End compute Yield 0", "G005"),
            ("type-owned-tagged", "Compute Some of (\"text\") End compute Yield 0", "G005"),
            ("type-record", "Record Score(n:Int) Compute New record Score(4) End compute Yield 0", "G005"),
            ("type-bad-result-use", "Compute false End compute Yield the result+2", "G005"),
            ("type-bad-element-use", "a=[false] Yield Sum of the current element for v in a End sum", "G005"),
            ("type-bad-index-use", "a=[true] Yield Count elements for v at p in a where the current index End count", "G005"),
            ("type-check-skipped", "Repeat 0 do Compute \"text\" End compute End repeat Yield 0", "G005"),
            ("missing-end", "Compute 1 Yield 0", "G006"),
            ("missing-compute", "Compute 1 End Yield 0", "G006"),
            ("wrong-closer", "Compute 1 End repeat Yield 0", "G006"),
            ("wrong-case-closer", "Compute 1 End Compute Yield 0", "G006"),
            ("empty-expression", "Compute . End compute Yield 0", "G004"),
            ("incomplete-arithmetic", "Compute 1+ . End compute Yield 0", "G004"),
            ("partial-prefix", "the=1 Yield the current", "G006"),
            ("wrong-case-prefix", "Compute 1 End compute the=3 Yield the Result", "G006"),
            ("suffix-collision", "the=1 Display the current index=3 Yield index", "G002"),
            ("set-result-phrase", "Compute 1 End compute Set the result to 8 Yield 0", "G006"),
            ("set-element-phrase", "a=[1] For each v in a do Set the current element to 8 End for Yield 0", "G006"),
            ("traversal-write-masked", "a=[1] For each v at p in a do Set a[the current index] to the current element End for Yield 0", "G017"),
        ]
        .into_iter()
        .map(|(name, source, code)| reject(&format!("grammar-{name}"), source, code)),
    );
    cases.push(module(
        case(
            "grammar-module-result-isolated",
            "Import \"rules.syl\" as rules Compute 7 End compute Yield rules::cost()",
            Expected::Reject("rules.syl", "G006"),
        ),
        "Export Function cost() returns Int Return the result End function",
    ));
    cases.push(module(
        case("grammar-module-traversal-isolated", "Import \"rules.syl\" as rules a=[1] For each v at p in a do Display rules::cost() End for Yield 0", Expected::Reject("rules.syl", "G001")),
        "Export Function cost() returns Int Return the current index End function",
    ));
    cases
}

fn stress() -> Vec<Case> {
    let call = "Function depth(n:Int) returns Int Compute n End compute child=if n>1 then depth(n-1) else 0 Return child+the result End function";
    let params: Vec<_> = (0..=64).map(|i| format!("p{i}:Int")).collect();
    let args: Vec<_> = (0..64).map(|i| i.to_string()).collect();
    let wide = format!(
        "Function wide({}) returns Int Compute p63 End compute Return the result End function Yield wide({})",
        params[..64].join(","),
        args.join(","),
    );
    let too_wide = format!(
        "Function wide({}) returns Int Compute 0 End compute Return the result End function Yield 0",
        params.join(","),
    );
    let mut fail = drops(
        fault(
            "stress-injected-collect",
            "a=[1,2] word=\"ready\" Display word b=Collect of the current element+the current index for v at p in a End collect Yield length(b)",
            "R006",
            "ready\n",
        ),
        &[2, 1],
    );
    fail.0.fail = 3;
    let mut p32 = run(
        "stress-profile-overflow",
        "Compute 2147483647 End compute Display the result Compute the result+1 End compute Yield the result",
        "2147483647\n2147483648\n",
    );
    p32.0.want[0] = Expected::Run("R001", "2147483647\n".into());
    vec![
        run("stress-64-parameters", wide, "63\n"),
        reject("stress-65-parameters", &too_wide, "C001"),
        run(
            "stress-128-calls",
            format!("{call} Yield depth(128)"),
            "8256\n",
        ),
        fault(
            "stress-129-calls",
            &format!("{call} Display 7 Yield depth(129)"),
            "R005",
            "7\n",
        ),
        run(
            "stress-48-context-frames",
            format!(
                "Compute 2 End compute {}{}Yield the result",
                "If true then Compute the result+1 End compute ".repeat(48),
                "Display the result End if ".repeat(48),
            ),
            (2..=50).rev().map(|n| format!("{n}\n")).collect::<String>(),
        ),
        reject(
            "stress-49-context-frames",
            &format!(
                "Compute 2 End compute {}{}Yield the result",
                "If true then Compute the result+1 End compute ".repeat(49),
                "Display the result End if ".repeat(49),
            ),
            "C001",
        ),
        drops(
            run(
                "stress-account-each-capacity",
                "a=newIntArray(4096,2) Compute 1 End compute total=0 For each v at p in a do Compute the result+the current element+the current index End compute Set total to total+the result End for Display the result Yield total",
                "1\n8398848\n",
            ),
            &[1],
        ),
        drops(
            run(
                "stress-account-loop-owners",
                "Compute 7 End compute total=0 Repeat 257 do text=\"xy\" Compute the result+scalarLength(text) End compute Increase total by the result End repeat Display the result Yield total",
                "7\n2313\n",
            ),
            &(1..=257).collect::<Vec<_>>(),
        ),
        drops(
            fault(
                "stress-account-compute-fault",
                "Function divide(values:borrow Array<Int>,n:Int) returns Int text=\"inside\" Compute values[0]/n End compute Return the result End function outer=\"root\" n=1 Repeat 3 do values=[7] local=\"body\" Display local Compute divide(values,n) End compute Display the result Decrease n by 1 End repeat Yield 0",
                "R002",
                "body\n7\nbody\n",
            ),
            &[4, 3, 2, 7, 6, 5, 1],
        ),
        drops(
            fault(
                "stress-account-collect-partial",
                "a=[2,0] text=\"ready\" Display text b=Collect of (4/the current element+the current index) for v at p in a End collect Yield length(b)",
                "R002",
                "ready\n",
            ),
            &[3, 2, 1],
        ),
        drops(
            fault(
                "stress-account-nested-fault",
                "a=[2] b=[0] For each outer at p in a do Display the current element Display Sum of (outer/the current element+the current index) for inner at q in b End sum End for Yield 0",
                "R002",
                "2\n",
            ),
            &[2, 1],
        ),
        drops(
            run(
                "stress-account-snapshot-move",
                "Function consume(word:Text) returns Int Return scalarLength(word) End function word=\"abc\" Compute consume(word) End compute Yield the result",
                "3\n",
            ),
            &[1],
        ),
        reject(
            "stress-snapshot-ownership-after-move",
            "Function consume(word:Text) returns Int Return scalarLength(word) End function word=\"abc\" Compute consume(word) End compute Display word Yield the result",
            "G015",
        ),
        fail,
        p32,
    ]
}

fn seeded_pairs() -> Vec<(Case, Case)> {
    fn next(state: &mut u32, max: u32) -> i32 {
        *state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        ((*state >> 16) % max) as i32
    }

    let mut state = 0x26C0_4751;
    (0..64)
        .map(|seed| {
            let first = next(&mut state, 25) - 12;
            let second = next(&mut state, 23) - 11;
            let third = next(&mut state, 21) - 10;
            let pivot = next(&mut state, 13) - 6;
            let count = next(&mut state, 8);
            let values = [first, second, third];
            let id = format!("seed-{seed:02}");
            let (source, explicit, out, order) = match seed % 4 {
                0 => {
                    let total: i32 = (1..=count).map(|n| first + second * n).sum();
                    (
                        format!("n=0 total=0 Compute {first} End compute Repeat {count} do Set n to n+1 Compute the result+({second})*n End compute Set total to total+the result End repeat Display the result Yield total"),
                        format!("n=0 total=0 root={first} Repeat {count} do Set n to n+1 step=root+({second})*n Set total to total+step End repeat Display root Yield total"),
                        format!("{first}\n{total}\n"),
                        &[][..],
                    )
                }
                1 => {
                    let total = values
                        .iter()
                        .enumerate()
                        .filter(|&(i, value)| *value + i as i32 >= pivot)
                        .count();
                    (
                        format!("a=[{first},{second},{third}] Compute {pivot} End compute Compute Count elements for value at i in a where the current element+the current index is at least the result End count End compute Compute the result>1 End compute Display the result Yield 0"),
                        format!("a=[{first},{second},{third}] threshold={pivot} total=Count elements for value at i in a where value+i is at least threshold End count enough=total>1 Display enough Yield 0"),
                        format!("{}\n0\n", total > 1),
                        &[1][..],
                    )
                }
                2 => {
                    let parity = count % 2;
                    let kept: Vec<_> = values
                        .iter()
                        .enumerate()
                        .filter(|&(i, _)| i as i32 % 2 == parity)
                        .map(|(i, value)| value * pivot + i as i32)
                        .collect();
                    let total: i32 = kept.iter().enumerate().map(|(i, v)| v + i as i32).sum();
                    (
                        format!("a=[{first},{second},{third}] b=Collect of the current element*({pivot})+the current index for v at i in a where the current index%2=={parity} End collect Display length(b) Yield Sum of the current element+the current index for item at k in b End sum"),
                        format!("a=[{first},{second},{third}] b=Collect of v*({pivot})+i for v at i in a where i%2=={parity} End collect Display length(b) Yield Sum of item+k for item at k in b End sum"),
                        format!("{}\n{total}\n", kept.len()),
                        &[2, 1][..],
                    )
                }
                _ => {
                    let candidates = [pivot, count];
                    let total: i32 = values
                        .iter()
                        .enumerate()
                        .map(|(i, outer)| {
                            let hits = candidates
                                .iter()
                                .enumerate()
                                .filter(|&(j, inner)| *inner + j as i32 >= *outer + i as i32)
                                .count() as i32;
                            hits + outer
                        })
                        .sum();
                    (
                        format!("a=[{first},{second},{third}] b=[{pivot},{count}] total=0 For each outer at p in a do n=Count elements for inner at q in b where the current element+the current index>=outer+p End count Set total to total+n+the current element End for Yield total"),
                        format!("a=[{first},{second},{third}] b=[{pivot},{count}] total=0 For each outer at p in a do n=Count elements for inner at q in b where inner+q>=outer+p End count Set total to total+n+outer End for Yield total"),
                        format!("{total}\n"),
                        &[2, 1][..],
                    )
                }
            };
            let contextual = drops(run(id, source, out), order);
            let conventional = counterpart(&contextual, explicit);
            (contextual, conventional)
        })
        .collect()
}

pub fn pairs() -> Vec<(Case, Case)> {
    let mut pairs: Vec<_> = [
        (
            run("result-paired-effects", "Function step(n:Int) returns Int Display n Return n+1 End function x=7 Compute step(x) End compute Set x to 9 Display the result Compute step(the result) End compute Yield the result", "7\n8\n8\n9\n"),
            "Function step(n:Int) returns Int Display n Return n+1 End function x=7 snapshot=step(x) Set x to 9 Display snapshot revised=step(snapshot) Yield revised",
        ),
        (
            drops(run("result-paired-text", "word=\"éaé\" Compute whether word is a palindrome End compute Compute if the result then scalarLength(word) else 0 End compute Yield the result", "3\n"), &[1]),
            "word=\"éaé\" palindrome=whether word is a palindrome n=if palindrome then scalarLength(word) else 0 Yield n",
        ),
        (
            drops(fault("result-paired-fault", "word=\"start\" Display word Compute 5 End compute Compute the result/0 End compute Yield the result", "R002", "start\n"), &[1]),
            "word=\"start\" Display word initial=5 next=initial/0 Yield next",
        ),
        (
            drops(run("collection-paired-read", "a=[8,9] For each v at p in a do Set p to p+1 Display the current element+the current index End for Yield 0", "9\n11\n0\n"), &[1]),
            "a=[8,9] For each v at p in a do Set p to p+1 Display v+p End for Yield 0",
        ),
        (
            drops(run("collection-paired-allocation", "a=[8,9] b=Collect of the current element+the current index for v at p in a where the current element>=9 End collect Display length(b) Yield b[0]", "1\n10\n"), &[2,1]),
            "a=[8,9] b=Collect of v+p for v at p in a where v>=9 End collect Display length(b) Yield b[0]",
        ),
        (
            drops(fault("collection-paired-nested-fault", "a=[2] b=[0] For each outer at p in a do Display the current element Display Sum of (outer/the current element+the current index) for inner at q in b End sum End for Yield 0", "R002", "2\n"), &[2, 1]),
            "a=[2] b=[0] For each outer at p in a do Display outer Display Sum of (outer/inner+q) for inner at q in b End sum End for Yield 0",
        ),
    ]
    .into_iter()
    .map(|(contextual, source)| {
        let explicit = counterpart(&contextual, source);
        (contextual, explicit)
    })
    .collect();
    pairs.extend(seeded_pairs());
    pairs
}

pub fn cases() -> Vec<Case> {
    results()
        .into_iter()
        .chain(collections())
        .chain(grammar())
        .chain(stress())
        .chain(pairs().into_iter().flat_map(|(left, right)| [left, right]))
        .collect()
}

pub fn accounted() -> Vec<Case> {
    cases()
        .into_iter()
        .filter(|(tree, _)| {
            tree.id.starts_with("stress-account-")
                || tree.id == "stress-injected-collect"
                || tree.id.contains("-paired-")
        })
        .collect()
}
