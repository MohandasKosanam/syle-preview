//! Fixed-seed differential inputs for Bool array ownership and collection composition.
use super::corpus::Case;

fn case(id: impl Into<String>, text: impl AsRef<[u8]>, diagnostic: Option<&'static str>) -> Case {
    Case {
        id: id.into(),
        units: vec![("main.syl", text.as_ref().to_vec())],
        diagnostic,
    }
}

pub(super) fn cases() -> Vec<Case> {
    let mut cases = vec![
        case(
            "app-student-flags",
            include_bytes!("../../examples/evolution/bootstrap/types/acceptance/student-flags.syl"),
            None,
        ),
        case(
            "app-student-flags-symbolic",
            include_bytes!(
                "../../examples/evolution/bootstrap/types/acceptance/student-flags-symbolic.syl"
            ),
            None,
        ),
        case(
            "app-student-flags-loop",
            include_bytes!(
                "../../examples/evolution/bootstrap/types/acceptance/student-flags-loop.syl"
            ),
            None,
        ),
        case(
            "app-checked-filter",
            include_bytes!(
                "../../examples/evolution/bootstrap/types/acceptance/checked-filter.syl"
            ),
            None,
        ),
    ];
    let mut state = 0x43b0_01a5u32;
    let mut next = || {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (state >> 13) % 67 + 1
    };
    for i in 0..8 {
        let (a, b, c, d) = (next(), next(), next(), next());
        let x = if a % 2 == 0 { "true" } else { "false" };
        let y = if b % 2 == 0 { "true" } else { "false" };
        let q = if c % 2 == 0 { "true" } else { "false" };
        let k = d % 4;
        for (group, script) in [
            (
                "constructor",
                format!(
                    "a=newBoolArray({a},{x}) Set a[{k}] to {y} b=a Set a to [{q},{x}] Yield Count elements for x in b where x End count + length(a)"
                ),
            ),
            (
                "call",
                format!(
                    "Function pass(v:Array<Bool>) returns Array<Bool> Return v End function a=[{x},{y},{q}] b=pass(pass(a)) Set a to newBoolArray({b},{x}) Yield if (if b[{k}%3] then true else a[0]) == {y} and {q} then {a} else {d}"
                ),
            ),
            (
                "branch",
                format!(
                    "a=[{x},{y}] b=[{q}] If {x} then Set b to a Set a to [{q}] else Set a to b Set b to [{y},false] End if If a[0] then Display {d} End if Yield Count elements for x in b where x End count"
                ),
            ),
            (
                "loop",
                format!(
                    "Function pass(v:Array<Bool>) returns Array<Bool> Return v End function a=[{x},{y}] Repeat {k} do Set a to pass(a) Set a[0] to not a[0] End repeat Yield if a[0] then {c} else {d}"
                ),
            ),
            (
                "collect",
                format!(
                    "marks=[{a},{b},{c},{d}] flags=Collect of the current element >= {d} for mark at slot in marks where slot != {k} End collect positions=Collect of the current index for flag at slot in flags where the current element End collect Yield Sum of n for n in positions End sum"
                ),
            ),
            (
                "nested",
                format!(
                    "a=[{x},{y},{q},true] b=[{q},{x},{y},false] flags=Collect of Count elements for item at inner in b where item and inner >= outer End count >= {k} for present at outer in a where present End collect Yield Count elements for flag in flags where flag End count"
                ),
            ),
            (
                "mutable",
                format!(
                    "Function change(v:borrow mutable Array<Bool>,n:Int) returns Int For each mutable x at i in v do If the current index >= n then Set x to not the current element End if End for Return length(v) End function a=newBoolArray({a},{x}) Display change(a,{k}) Yield Count elements for flag in a where flag End count"
                ),
            ),
            (
                "cleanup",
                format!(
                    "Function work(a:Array<Bool>,flag:Bool) returns Array<Bool> For each mutable x in a do If x and flag then Return [{x},{q}] End if Set x to not x End for Return a End function a=[{x},{y},{q}] b=work(a,{y}) Display length(b) Yield if b[0] then {b} else {c}"
                ),
            ),
        ] {
            let (prefix, value) = script.rsplit_once("Yield ").unwrap();
            let source = format!("{prefix}Yield ({value}) + {i}");
            cases.push(case(format!("types-seed-{group}-{i:02}"), source, None));
        }
    }
    for (id, source) in [
        (
            "empty",
            "a=newBoolArray(0,false) For each mutable x in a do Set x to not x End for b=Collect of 1/0>0 for x in a End collect Yield length(b)",
        ),
        (
            "capacity",
            "a=newBoolArray(4096,true) b=Collect of x and i<4095 for x at i in a End collect Yield if b[4095] then 1 else length(b)",
        ),
        (
            "skipped",
            "a=[true,false] indices=[1,0] b=Collect of 8/indices[i]>0 for x at i in a where x End collect Display b[0] Yield length(b)",
        ),
        (
            "mutable-same-source",
            "a=[true,false] For each mutable x at i in a do Set x to not x If i==0 then Continue loop End if Exit loop End for Display a[0] Yield if a[1] then 1 else 0",
        ),
        (
            "mutable-identifier",
            "a=[true,false] For each mutable at i in a do Set mutable to not mutable Display mutable End for For each mutable mutable in a do Set mutable to not mutable End for Yield if a[1] then 1 else 0",
        ),
        (
            "exclusive-reborrow",
            "Function see(v:borrow Array<Bool>) returns Bool Return v[0] End function Function change(v:borrow mutable Array<Bool>) returns Bool Set v[0] to not see(v) Return see(v) End function a=[true,false] Yield if change(a) then 1 else 0",
        ),
        (
            "collect-parameter",
            "Function take(v:Array<Bool>) returns Int Return length(v) End function a=[1,2,3] Yield take(Collect of n>1 for n in a End collect)",
        ),
        (
            "fault-index",
            "a=[false] For each mutable x in a do b=[true] Set x to b[2] End for Yield 0",
        ),
        (
            "int-traversal",
            "a=[2,5] For each mutable x at i in a do Set x to the current element+i End for Yield a[1]",
        ),
        (
            "bool-sum-source",
            "a=[true,false,true] Yield Sum of i for x at i in a where x End sum",
        ),
    ] {
        cases.push(case(format!("types-{id}"), source, None));
    }

    for (id, source, code) in [
        ("mixed-literal", "a=[true,2] Yield 0", "G005"),
        (
            "parameter",
            "Function use(v:Array<Bool>) returns Int Return length(v) End function a=[0] Yield use(a)",
            "G005",
        ),
        ("mutation", "a=[true] Set a[0] to 1 Yield 0", "G005"),
        ("move", "a=[true] b=a c=a Yield 0", "G015"),
        (
            "backedge",
            "a=[true] Repeat 2 do b=a End repeat Yield 0",
            "G016",
        ),
        (
            "shared-mutable",
            "Function change(v:borrow Array<Bool>) returns Int For each mutable b in v do Set b to false End for Return 0 End function Yield 0",
            "G017",
        ),
        (
            "borrow-conflict",
            "Function use(v:borrow mutable Array<Bool>,n:Bool) returns Int Return 0 End function a=[true] Yield use(a,a[0])",
            "G017",
        ),
        (
            "same-source",
            "a=[true,false] For each mutable x in a do Display a[0] End for Yield 0",
            "G017",
        ),
        (
            "move-during-loop",
            "a=[true,false] For each mutable x in a do b=a End for Yield 0",
            "G017",
        ),
        (
            "moved-source",
            "a=[false] b=a Yield Count elements for x in a where x End count",
            "G017",
        ),
        (
            "reinitialize-type",
            "a=[true] b=a Set a to [2] Yield 0",
            "G005",
        ),
    ] {
        cases.push(case(format!("types-deny-{id}"), source, Some(code)));
    }
    cases
}
