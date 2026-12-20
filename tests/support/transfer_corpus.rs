//! SYL-042. SYL-MEM-001/002 and SYL-EXEC-001. Seeded variations exercise
//! independent owners, path joins, calls, repeated access and partial results.
use super::corpus::Case;

fn case(id: impl Into<String>, text: impl Into<Vec<u8>>, diagnostic: Option<&'static str>) -> Case {
    Case {
        id: id.into(),
        units: vec![("main.syl", text.into())],
        diagnostic,
    }
}

pub(super) fn cases() -> Vec<Case> {
    let mut cases = Vec::new();
    macro_rules! app {
        ($name:literal) => {
            cases.push(case(
                concat!("app-", $name),
                include_str!(concat!(
                    "../../examples/evolution/bootstrap/ownership/acceptance/",
                    $name,
                    ".syl"
                )),
                None,
            ))
        };
    }
    app!("passing-marks");
    app!("passing-marks-symbolic");
    app!("passing-marks-conventional");
    app!("transform");
    app!("checked-projection");

    let mut seed = 0x42ab_5eed_u32;
    let mut next = || {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        1 + (seed >> 16) % 37
    };
    for i in 0..8 {
        let (a, b, c, d) = (next(), next(), next(), next());
        let xs = format!("a=[{a},0,{b},-{c}]");
        let flag = ["true", "false"][i % 2];
        let ops = [
            ">",
            "<",
            "==",
            "!=",
            ">=",
            "<=",
            "is at least",
            "is less than",
        ];
        let op = ops[i];
        let take = "Function pass(v:Array<Int>) returns Array<Int> Return v End function";
        for (group, program) in [
            (
                "chain",
                format!(
                    "{xs} b=a c=b Set a to [{d}] Set b to a Set b[0] to b[0]+1 Yield c[0]+b[0]"
                ),
            ),
            (
                "replace",
                format!(
                    "{take} {xs} b=[{d}] Set b to pass(pass(a)) Set a to pass([{c}]) Yield b[2]-a[0]"
                ),
            ),
            (
                "join",
                format!(
                    "{take} {xs} b=[{d}] If {flag} then Set b to a Set a to [{b}] else Set a to pass(b) Set b to [{c}] End if Yield a[0]+b[0]"
                ),
            ),
            (
                "loop",
                format!(
                    "{take} {xs} Repeat 3 do Set a to pass(a) Set a[0] to a[0]+{d} End repeat Yield a[0]"
                ),
            ),
            (
                "filter",
                format!(
                    "{xs} Compute {d} End compute b=Collect of the current element times 2 plus the current index for x at k in a where x {op} the result End collect Yield Sum of x for x in b End sum"
                ),
            ),
            (
                "nested",
                format!(
                    "{xs} b=[{d},1] c=Collect of Count elements for y in b where y {op} x End count plus the current index for x at k in a End collect Yield c[0]+c[3]"
                ),
            ),
            (
                "independent",
                format!(
                    "{take} {xs} b=pass(Collect of {d}/x for x in a where x!=0 End collect) Set a[0] to {b} Yield b[0]+length(b)"
                ),
            ),
            (
                "early",
                format!(
                    "Function first(v:Array<Int>,flag:Bool) returns Array<Int> If flag then Return v End if Return Collect of x+1 for x in v End collect End function {xs} result=first(a,{flag}) Yield result[0]"
                ),
            ),
        ] {
            cases.push(case(format!("transfer-seed-{group}-{i}"), program, None));
        }
    }

    for (id, source) in [
        (
            "dormant",
            "a=[1] Repeat 2 do Exit loop If true then b=a Continue loop End if End repeat Yield a[0]",
        ),
        ("self-update", "a=[1] Set a to a Yield a[0]"),
        (
            "empty",
            "a=newIntArray(0,1) b=Collect of 1/0 for x in a End collect Yield length(b)",
        ),
        (
            "capacity",
            "a=newIntArray(4096,1) b=Collect of x+i for x at i in a End collect Yield b[4095]",
        ),
        (
            "skipped",
            "a=[0,0] b=Collect of 1/x for x in a where x>0 End collect Yield length(b)",
        ),
        (
            "sequence",
            "Function trace(v:Int) returns Int Display v Return v End function a=[2,5] b=Collect of trace(the current element) for v at p in a where trace(the current index)>0 End collect Yield b[0]",
        ),
        (
            "nested-access",
            "Function get(v:borrow Array<Int>) returns Int Return v[0] End function Function setFirst(v:borrow mutable Array<Int>) returns Int n=get(v) Set v[0] to n+1 Return get(v) End function a=[2] b=a Yield setFirst(b)",
        ),
        (
            "loop-local",
            "a=[2,3] For each n in a do b=[n] c=b Display c[0] End for Yield 0",
        ),
        (
            "fault-argument",
            "Function both(v:Array<Int>,n:Int) returns Int Return v[0]+n End function a=[3] Yield both(a,1/0)",
        ),
        (
            "fault-check",
            "a=[1,0] b=Collect of x for x in a where 4/x>0 End collect Yield length(b)",
        ),
        (
            "fault-capacity",
            "a=newIntArray(4097,0) b=Collect of x for x in a End collect Yield length(b)",
        ),
        ("identifiers", "Collect=4 collect=1 Yield Collect+collect"),
    ] {
        cases.push(case(format!("transfer-{id}"), source, None));
    }

    for (id, source, code) in [
        (
            "continue",
            "a=[1] Repeat 2 do b=a Continue loop End repeat Yield 0",
            "G016",
        ),
        (
            "exit",
            "a=[1] Repeat 2 do b=a Exit loop End repeat Yield length(a)",
            "G017",
        ),
        (
            "short",
            "Function eat(v:Array<Int>) returns Bool Return true End function a=[2] b=false and eat(a) c=a Yield 0",
            "G015",
        ),
        (
            "while",
            "Function take(v:Array<Int>) returns Bool Return false End function a=[2] While take(a) do Set a to [4] End while Yield length(a)",
            "G017",
        ),
        ("twice", "a=[1] b=a c=a Yield 0", "G015"),
        ("join", "a=[1] If true then b=a End if c=a Yield 0", "G015"),
        (
            "reverse-repetition",
            "a=[1] b=a Repeat 2 do Set a to [3] End repeat Yield 0",
            "G016",
        ),
        (
            "repetition",
            "a=[1] Repeat 2 do b=a End repeat Yield 0",
            "G016",
        ),
        (
            "borrow-move",
            "Function bad(a:borrow Array<Int>) returns Array<Int> Return a End function Yield 0",
            "G017",
        ),
        (
            "borrow-update",
            "Function bad(a:borrow mutable Array<Int>) returns Int Set a to [3] Return 0 End function Yield 0",
            "G017",
        ),
        (
            "loan-then-take",
            "Function bad(a:borrow Array<Int>,b:Array<Int>) returns Int Return b[0] End function a=[2] Yield bad(a,a)",
            "G017",
        ),
        (
            "move-then-loan",
            "Function bad(a:Array<Int>,b:borrow Array<Int>) returns Int Return b[0] End function a=[2] Yield bad(a,a)",
            "G017",
        ),
        (
            "exclusive-project",
            "Function bad(a:borrow mutable Array<Int>) returns Int Return 1 End function a=[2] b=Collect of bad(a) for x in a End collect Yield 0",
            "G017",
        ),
        (
            "collect-consume",
            "Function take(a:Array<Int>) returns Int Return 1 End function a=[2] b=Collect of take(a) for x in a End collect Yield 0",
            "G017",
        ),
        (
            "collect-free-index",
            "a=[2] b=Collect of the current index for x in a End collect Yield 0",
            "G001",
        ),
        (
            "collect-other",
            "Function take(a:Array<Int>) returns Int Return 1 End function a=[2] b=[3] c=Collect of take(b) for x in a End collect Yield 0",
            "G016",
        ),
    ] {
        cases.push(case(format!("deny-{id}"), source, Some(code)));
    }
    cases
}
