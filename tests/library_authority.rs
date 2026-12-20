//! SYL-SEC-001, SYL-EXEC-001, SYL-MEM-002, SYL-STD-002. Conservative reachability in
//! validated production IR. Native behavior and resource cleanup have separate tests.
use std::{
    collections::{BTreeMap, BTreeSet},
    env, fs, io,
    path::Path,
};

use syle::{
    Edition, Timings, compile_project,
    ir::{
        ConsoleEffect, Element, Instruction, Intrinsic, Op, Parameter, Profile, Program, ReadKind,
        Signature, TagKind, Ty,
    },
};

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
enum Effect {
    ReadArray,
    ReadText,
    ExclusiveArray,
    WriteArray,
    InitializeArray,
    AllocateArray,
    AllocateText,
    ManageOwner,
    Stdin,
    Stdout,
    R001,
    R002,
    R003,
    R004,
    R005,
    R006,
    R007,
    R008,
    R009,
    R010,
    R011,
    R012,
    FileInput,
    FileOutput,
    ForeignExecute,
}
use Effect::*;

fn effects(program: &Program, instruction: Instruction) -> &'static [Effect] {
    match instruction.op {
        Op::ReadBytes(_) => &[
            FileInput,
            AllocateArray,
            InitializeArray,
            ManageOwner,
            R006,
            R009,
            R010,
            R011,
        ],
        Op::WriteBytes(_) => &[FileOutput, ReadArray, R009, R010, R011],
        Op::Assert => &[R012],
        Op::Input(_) | Op::ReadRequired(ReadKind::Int | ReadKind::Bool) => &[R003, R004],
        Op::InputElement(_) => &[WriteArray, R003, R004, R007],
        Op::ReadRequired(ReadKind::Text) => &[AllocateText, ManageOwner, R003, R004, R006],
        Op::ReadLine(ReadKind::Int | ReadKind::Bool) => &[R004],
        Op::ReadLine(ReadKind::Text) => &[AllocateText, ManageOwner, R004, R006],
        Op::Display | Op::DisplayText(_) | Op::DisplayPart | Op::DisplayTextPart(_) | Op::Yield => {
            &[R004]
        }
        Op::NewText(_) => &[AllocateText, ManageOwner, R006],
        Op::ArrayStart(..) => &[AllocateArray, ManageOwner, R006],
        Op::ArrayElement(_) | Op::CollectEnd => &[InitializeArray],
        Op::CollectStart(..) => &[ReadArray, AllocateArray, ManageOwner, R006],
        Op::Move(_) => &[ManageOwner],
        Op::MatchStart(..) if instruction.ty == Some(Ty::Text) => &[ManageOwner],
        Op::Inspect(_) => &[ReadText],
        Op::Loan(_) => match instruction.ty {
            Some(Ty::Text) => &[ReadText],
            Some(Ty::Array(_)) => &[ReadArray],
            other => panic!("unexpected type in validated loan {other:?}"),
        },
        Op::ExclusiveLoan(_) | Op::ReserveArray(_) => &[ExclusiveArray],
        Op::MutableTraversalLoan(_) | Op::EachMutableStart(..) => &[ExclusiveArray, ReadArray],
        Op::Index | Op::ReadElement(_) => &[ReadArray, R007],
        Op::IndexCheck => &[R007],
        Op::IndexWrite | Op::WriteElement(_) => &[WriteArray, R007],
        // Traversals visit only indices in the validated bounds of the loan.
        Op::TraversalLoan(_) | Op::EachStart(..) | Op::SumStart(..) | Op::CountStart(..) => {
            &[ReadArray]
        }
        Op::Add | Op::Sub | Op::Mul | Op::Neg | Op::SumEnd | Op::CountEnd => &[R001],
        Op::Div => &[R001, R002],
        Op::Rem => &[R002],
        Op::Call(callee, _) => {
            if program.functions()[callee].external.is_some() {
                &[]
            } else {
                &[R005]
            }
        }
        Op::ContextRead(_) => panic!("unresolved contextual reference in validated IR"),
        Op::Intrinsic(intrinsic, _) => match intrinsic {
            Intrinsic::ByteLength
            | Intrinsic::TextEquals
            | Intrinsic::ScalarLength
            | Intrinsic::CodePointAt
            | Intrinsic::TextIndexOf
            | Intrinsic::IsPalindrome => &[ReadText],
            Intrinsic::Concat => &[ReadText, AllocateText, ManageOwner, R006, R008],
            Intrinsic::CloneText | Intrinsic::ReverseText => {
                &[ReadText, AllocateText, ManageOwner, R006]
            }
            Intrinsic::ArrayLength => &[ReadArray],
            Intrinsic::NewIntArray | Intrinsic::NewBoolArray => {
                &[AllocateArray, ManageOwner, InitializeArray, R006, R008]
            }
        },
        Op::Int(_)
        | Op::Bool(_)
        | Op::Read(_)
        | Op::ArrayEnd
        | Op::NewRecord(..)
        | Op::ReadField(..)
        | Op::WriteField(..)
        | Op::Bind(_)
        | Op::BindScalar(_)
        | Op::Update(_)
        | Op::Lt
        | Op::Le
        | Op::Ge
        | Op::Ne
        | Op::Not
        | Op::Gt
        | Op::Eq
        | Op::IfStart
        | Op::Otherwise
        | Op::EndIf
        | Op::LoopHead
        | Op::LoopTest
        | Op::EndLoop
        | Op::RepeatStart
        | Op::RepeatEnd
        | Op::EachEnd
        | Op::ExitLoop(_)
        | Op::ContinueLoop(_)
        | Op::SumFilter
        | Op::CollectFilter
        | Op::Branch
        | Op::Else
        | Op::Join
        | Op::TagSome(_)
        | Op::TagNone(_)
        | Op::TagError(_)
        | Op::TagNoneText
        | Op::TagErrorText
        | Op::MatchStart(..)
        | Op::MatchElse(_)
        | Op::MatchEnd
        | Op::Return => &[],
    }
}

type Sources<'a> = BTreeMap<&'a str, &'a str>;
type Witnesses = BTreeMap<Effect, String>;

fn compile_sources(profile: Profile, entry: &str, sources: &Sources<'_>) -> Program {
    let program = compile_project(
        Path::new(entry),
        sources[entry].as_bytes(),
        profile,
        Edition::Evolution,
        &mut Timings::default(),
        |path| {
            sources
                .get(path)
                .map(|source| source.as_bytes().to_vec())
                .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, path.to_owned()))
        },
    )
    .unwrap_or_else(|error| panic!("{}", error.render()));
    program.validate().unwrap();
    program
}

fn function_names(program: &Program, sources: &Sources<'_>) -> Vec<String> {
    program
        .functions()
        .iter()
        .map(|function| {
            let file = &program.modules()[function.module].source;
            let name = &sources[file.as_str()][function.name.start..function.name.end];
            format!("{file}::{name}")
        })
        .collect()
}

fn reachable(program: &Program, names: &[String], root: usize) -> (BTreeSet<String>, Witnesses) {
    let mut visited = BTreeSet::new();
    let mut witnesses = Witnesses::new();
    let mut pending = vec![(root, names[root].clone())];
    while let Some((id, path)) = pending.pop() {
        if !visited.insert(names[id].clone()) {
            continue;
        }
        let function = &program.functions()[id];
        let signature = &program.signatures()[id];
        if function.external.is_some() {
            witnesses
                .entry(ForeignExecute)
                .or_insert_with(|| format!("{path} @{}", function.name.start));
        }
        if signature.result.owned() || signature.parameters.iter().any(|p| p.owned()) {
            witnesses.entry(ManageOwner).or_insert_with(|| path.clone());
        }
        for (&instruction, origin) in function.code.iter().zip(&function.origins) {
            let stream = instruction.op.console_effect().map(|effect| match effect {
                ConsoleEffect::Stdin => Stdin,
                ConsoleEffect::Stdout => Stdout,
            });
            for effect in stream
                .into_iter()
                .chain(effects(program, instruction).iter().copied())
            {
                witnesses
                    .entry(effect)
                    .or_insert_with(|| format!("{path} @{}", origin.span.start));
            }
            if let Op::Call(callee, _) = instruction.op {
                pending.push((callee, format!("{path} -> {}", names[callee])));
            }
        }
    }
    visited.remove(&names[root]);
    (visited, witnesses)
}

#[test]
fn external_execution_is_a_transitive_authority() {
    let sources = Sources::from([
        ("main.syl", "Import \"wrapper.syl\" as wrapper\nYield 0"),
        (
            "wrapper.syl",
            r#"Import "helper.syl" as helper
Function forward() returns Int
    Return helper::nativeValue()
End function
Export Function dormant() returns Int
    Return if false then forward() else 0
End function
Export Function ordinary() returns Int
    Return 0
End function"#,
        ),
        (
            "helper.syl",
            r#"Export External Function nativeValue() returns Int From "math" symbol "syle_ext_value" ABI "windows-x64-c-v1" End external
Export External Function unused() returns Int From "math" symbol "syle_ext_unused" ABI "windows-x64-c-v1" End external"#,
        ),
    ]);
    let program = compile_sources(Profile::P64, "main.syl", &sources);
    let expected = [
        Case::new("helper.syl::nativeValue", &[], Ty::Int, &[ForeignExecute]),
        Case::new("helper.syl::unused", &[], Ty::Int, &[ForeignExecute]),
        Case::new("wrapper.syl::ordinary", &[], Ty::Int, &[]),
        Case::new(
            "wrapper.syl::dormant",
            &[],
            Ty::Int,
            &[R005, ForeignExecute],
        )
        .calling(&["wrapper.syl::forward", "helper.syl::nativeValue"]),
    ];
    let witnesses = audit(
        "external",
        &program,
        &sources,
        &expected,
        &mut String::new(),
    );
    assert!(
        witnesses[3][&ForeignExecute].starts_with(
            "wrapper.syl::dormant -> wrapper.syl::forward -> helper.syl::nativeValue @"
        )
    );
}

#[test]
fn raw_file_access_is_a_transitive_directional_authority() {
    let sources = Sources::from([
        ("main.syl", "Import \"wrapper.syl\" as wrapper\nYield 0"),
        (
            "wrapper.syl",
            r#"Import "helper.syl" as helper
Export Function dormant() returns Int
    Return if false then helper::transmit() else 0
End function"#,
        ),
        (
            "helper.syl",
            r#"Require input file source
Require output file sink
Export Function transmit() returns Int
    chunk = Read bytes from source at offset 0 up to 1 End read
    Write bytes from chunk to sink End write
    Assert length(chunk) <= 1
    Return 0
End function"#,
        ),
    ]);
    let expected = [
        AllocateArray,
        InitializeArray,
        ManageOwner,
        FileInput,
        ReadArray,
        FileOutput,
        R006,
        R009,
        R010,
        R011,
        R012,
    ];
    let mut transitive = expected.to_vec();
    transitive.push(R005);
    let cases = [
        Case::new("helper.syl::transmit", &[], Ty::Int, &expected),
        Case::new("wrapper.syl::dormant", &[], Ty::Int, &transitive)
            .calling(&["helper.syl::transmit"]),
    ];
    for profile in [Profile::P32, Profile::P64] {
        let program = compile_sources(profile, "main.syl", &sources);
        let witnesses = audit("byte-files", &program, &sources, &cases, &mut String::new());
        for effect in [FileInput, FileOutput] {
            assert!(
                witnesses[1][&effect].starts_with("wrapper.syl::dormant -> helper.syl::transmit @")
            );
        }
    }
}

struct Case<'a> {
    name: &'a str,
    signature: Signature,
    effects: &'a [Effect],
    helpers: &'a [&'a str],
}

impl<'a> Case<'a> {
    fn new(name: &'a str, parameters: &[Parameter], result: Ty, effects: &'a [Effect]) -> Self {
        Self {
            name,
            signature: Signature {
                parameters: parameters.to_vec(),
                result,
            },
            effects,
            helpers: &[],
        }
    }

    fn calling(mut self, helpers: &'a [&'a str]) -> Self {
        self.helpers = helpers;
        self
    }
}

fn audit(
    scope: &str,
    program: &Program,
    sources: &Sources<'_>,
    cases: &[Case<'_>],
    rows: &mut String,
) -> Vec<Witnesses> {
    let names = function_names(program, sources);
    let exports: BTreeSet<_> = program
        .functions()
        .iter()
        .zip(&names)
        .filter_map(|(function, name)| function.exported.then_some(name.as_str()))
        .collect();
    assert_eq!(exports, cases.iter().map(|case| case.name).collect());

    cases
        .iter()
        .map(|case| {
            let root = names.iter().position(|name| name == case.name).unwrap();
            let signature = &program.signatures()[root];
            let (helpers, witnesses) = reachable(program, &names, root);
            let actual_effects: BTreeSet<_> = witnesses.keys().copied().collect();
            let expected_effects: BTreeSet<_> = case.effects.iter().copied().collect();
            let actual_helpers: BTreeSet<_> = helpers.iter().map(String::as_str).collect();
            let expected_helpers: BTreeSet<_> = case.helpers.iter().copied().collect();
            assert_eq!(signature, &case.signature, "{}", case.name);
            assert_eq!(actual_helpers, expected_helpers, "{}", case.name);
            assert_eq!(
                actual_effects, expected_effects,
                "{} with witnesses {witnesses:?}",
                case.name
            );
            use std::fmt::Write as _;
            writeln!(
                rows,
                "authority-{scope}-{}\tevolution\t{:?}\ttyped IR authority\t-\t{:?} {expected_effects:?} {expected_helpers:?}\t{signature:?} {actual_effects:?} {actual_helpers:?}\tPASS",
                case.name, program.profile(), case.signature
            )
            .unwrap();
            witnesses
        })
        .collect()
}

#[test]
fn candidate_exports_and_transitive_authority() {
    use Parameter::{BorrowArray, BorrowMutableArray, BorrowText, Value};
    use Ty::{Bool, Int, Text};

    const MATH: &str = include_str!("../library/core/math.syl");
    const ARRAYS: &str = include_str!("../library/core/arrays.syl");
    const TEXT: &str = include_str!("../library/core/text.syl");
    const DEMO_MATH: &str = include_str!("../examples/evolution/library-demo/core/math.syl");
    const DEMO_ARRAYS: &str = include_str!("../examples/evolution/library-demo/core/arrays.syl");
    const DEMO_ENTRY: &str = include_str!("../examples/evolution/library-demo/transactions.syl");
    const SUMMARY: &str =
        include_str!("../examples/evolution/library-demo/transaction-summary.syl");

    let candidate = Sources::from([
        (
            "main.syl",
            "Import \"core/math.syl\" as math\nImport \"core/arrays.syl\" as arrays\nImport \"core/text.syl\" as text\nYield 0",
        ),
        ("core/math.syl", MATH),
        ("core/arrays.syl", ARRAYS),
        ("core/text.syl", TEXT),
    ]);
    let int = Value(Int);
    let array = BorrowArray(Element::Int);
    let mutable = BorrowMutableArray(Element::Int);
    let bools = BorrowArray(Element::Bool);
    let indexed = &[ReadArray, R001, R007];
    let mutation = &[ReadArray, ExclusiveArray, WriteArray, R001, R007];
    let cases = [
        Case::new("core/math.syl::abs", &[int], Int, &[R001]),
        Case::new("core/math.syl::min", &[int, int], Int, &[]),
        Case::new("core/math.syl::max", &[int, int], Int, &[]),
        Case::new("core/math.syl::gcd", &[int, int], Int, &[R001, R002, R005])
            .calling(&["core/math.syl::abs", "core/math.syl::signedGcd"]),
        Case::new("core/math.syl::lcm", &[int, int], Int, &[R001, R002, R005])
            .calling(&["core/math.syl::abs", "core/math.syl::signedGcd"]),
        Case::new("core/math.syl::clamp", &[int, int, int], Int, &[R005])
            .calling(&["core/math.syl::min", "core/math.syl::max"]),
        Case::new("core/arrays.syl::sum", &[array], Int, &[ReadArray, R001]),
        Case::new(
            "core/arrays.syl::sumOfSquares",
            &[array],
            Int,
            &[ReadArray, R001],
        ),
        Case::new(
            "core/arrays.syl::contains",
            &[array, int],
            Bool,
            &[ReadArray, R001, R005, R007],
        )
        .calling(&["core/arrays.syl::indexOf"]),
        Case::new("core/arrays.syl::indexOf", &[array, int], Int, indexed),
        Case::new(
            "core/arrays.syl::count",
            &[array, int],
            Int,
            &[ReadArray, R001],
        ),
        Case::new("core/arrays.syl::minimumOr", &[array, int], Int, indexed),
        Case::new("core/arrays.syl::maximumOr", &[array, int], Int, indexed),
        Case::new("core/arrays.syl::isSorted", &[array], Bool, indexed),
        Case::new("core/arrays.syl::reverseInPlace", &[mutable], Int, mutation),
        Case::new("core/arrays.syl::sortInPlace", &[mutable], Int, mutation),
        Case::new(
            "core/arrays.syl::countTrue",
            &[bools],
            Int,
            &[ReadArray, R001],
        ),
        Case::new("core/arrays.syl::anyTrue", &[bools], Bool, indexed),
        Case::new("core/arrays.syl::allTrue", &[bools], Bool, indexed),
        Case::new("core/text.syl::isEmpty", &[BorrowText], Bool, &[ReadText]),
        Case::new(
            "core/text.syl::equalsEither",
            &[BorrowText; 3],
            Bool,
            &[ReadText],
        ),
        Case::new(
            "core/text.syl::join3",
            &[BorrowText; 3],
            Text,
            &[ReadText, AllocateText, ManageOwner, R006, R008],
        ),
    ];
    assert_eq!(DEMO_MATH, MATH);
    assert_eq!(DEMO_ARRAYS, ARRAYS);
    let demo = Sources::from([
        ("transactions.syl", DEMO_ENTRY),
        ("transaction-summary.syl", SUMMARY),
        ("core/math.syl", DEMO_MATH),
        ("core/arrays.syl", DEMO_ARRAYS),
    ]);
    let demo_case = Case::new(
        "transaction-summary.syl::spendingCents",
        &[array],
        Int,
        &[ReadArray, R001, R005],
    )
    .calling(&["core/math.syl::abs", "transaction-summary.syl::isExpense"]);
    let demo_cases: Vec<_> = cases
        .iter()
        .filter(|case| !case.name.starts_with("core/text.syl::"))
        .map(|case| {
            Case::new(
                case.name,
                &case.signature.parameters,
                case.signature.result,
                case.effects,
            )
            .calling(case.helpers)
        })
        .chain([demo_case])
        .collect();

    let fixtures = Sources::from([
        (
            "main.syl",
            "Import \"wrapper.syl\" as wrapper\nDisplay \"entry-only\"\nYield 0",
        ),
        (
            "wrapper.syl",
            r#"Import "helper.syl" as helper
Function readLocal() returns Int
    value = 0
    Read value
    Return value
End function
Export Function hiddenRead() returns Int
    Return if false then readLocal() else 0
End function
Export Function hiddenOutput() returns Int
    Return helper::forward()
End function
Export Function recursive(value: Int) returns Int
    Return if value == 0 then 0 else recursive(0)
End function
Export Function hiddenRecoverableText() returns Result<Text>
    Return helper::recoverableText()
End function
Export Function hiddenFragments() returns Int
    Return helper::fragments()
End function"#,
        ),
        (
            "helper.syl",
            r#"Function emit() returns Int
    Display "literal"
    Return 1
End function
Export Function forward() returns Int
    Return emit()
End function
Export Function unusedOutput() returns Int
    Display 1
    Return 0
End function
Export Function recoverableText() returns Result<Text>
    Return Read line as Text End read
End function
Export Function recoverableInt() returns Result<Int>
    Return Read line as Int End read
End function
Export Function requiredBool() returns Bool
    Read flag as Bool
    Return flag
End function
Export Function requiredText() returns Int
    Read label as Text
    Return 0
End function
Export Function fragments() returns Int
    Display "part", 7, "last"
    Return 0
End function"#,
        ),
    ]);
    let negatives = [
        Case::new(
            "wrapper.syl::hiddenRead",
            &[],
            Int,
            &[Stdin, R003, R004, R005],
        )
        .calling(&["wrapper.syl::readLocal"]),
        Case::new("wrapper.syl::hiddenOutput", &[], Int, &[Stdout, R004, R005])
            .calling(&["helper.syl::forward", "helper.syl::emit"]),
        Case::new("wrapper.syl::recursive", &[int], Int, &[R005]),
        Case::new("helper.syl::forward", &[], Int, &[Stdout, R004, R005])
            .calling(&["helper.syl::emit"]),
        Case::new("helper.syl::unusedOutput", &[], Int, &[Stdout, R004]),
        Case::new(
            "wrapper.syl::hiddenRecoverableText",
            &[],
            Ty::OwnedTagged(TagKind::Result),
            &[Stdin, AllocateText, ManageOwner, R004, R005, R006],
        )
        .calling(&["helper.syl::recoverableText"]),
        Case::new(
            "wrapper.syl::hiddenFragments",
            &[],
            Int,
            &[Stdout, R004, R005],
        )
        .calling(&["helper.syl::fragments"]),
        Case::new(
            "helper.syl::recoverableText",
            &[],
            Ty::OwnedTagged(TagKind::Result),
            &[Stdin, AllocateText, ManageOwner, R004, R006],
        ),
        Case::new(
            "helper.syl::recoverableInt",
            &[],
            Ty::Tagged(TagKind::Result, Element::Int),
            &[Stdin, R004],
        ),
        Case::new("helper.syl::requiredBool", &[], Bool, &[Stdin, R003, R004]),
        Case::new(
            "helper.syl::requiredText",
            &[],
            Int,
            &[Stdin, AllocateText, ManageOwner, R003, R004, R006],
        ),
        Case::new("helper.syl::fragments", &[], Int, &[Stdout, R004]),
    ];

    let mut rows =
        String::from("id\tedition\tprofile\tstage\tstdin_hex\texpected\tobserved\tresult\n");
    for profile in [Profile::P32, Profile::P64] {
        let program = compile_sources(profile, "main.syl", &candidate);
        audit("candidate", &program, &candidate, &cases, &mut rows);
        let program = compile_sources(profile, "transactions.syl", &demo);
        // The actual executable's entry displays results and allocates an array.
        // Only the helper and library function bodies are in this audit's scope.
        assert!(
            program
                .instructions()
                .iter()
                .any(|i| matches!(i.op, Op::Display))
        );
        audit("application", &program, &demo, &demo_cases, &mut rows);
        let program = compile_sources(profile, "main.syl", &fixtures);
        let witnesses = audit("control", &program, &fixtures, &negatives, &mut rows);
        assert!(
            witnesses[0][&Stdin].starts_with("wrapper.syl::hiddenRead -> wrapper.syl::readLocal @")
        );
        assert!(
            witnesses[1][&Stdout].starts_with(
                "wrapper.syl::hiddenOutput -> helper.syl::forward -> helper.syl::emit @"
            )
        );
        assert!(
            witnesses[5][&Stdin]
                .starts_with("wrapper.syl::hiddenRecoverableText -> helper.syl::recoverableText @")
        );
        assert!(
            witnesses[6][&Stdout]
                .starts_with("wrapper.syl::hiddenFragments -> helper.syl::fragments @")
        );
        let names = function_names(&program, &fixtures);
        let fragments = names
            .iter()
            .position(|name| name == "helper.syl::fragments")
            .unwrap();
        let writes: Vec<_> = program.functions()[fragments]
            .code
            .iter()
            .filter(|i| i.op.console_effect() == Some(ConsoleEffect::Stdout))
            .map(|i| i.op)
            .collect();
        assert!(matches!(
            writes.as_slice(),
            [Op::DisplayTextPart(_), Op::DisplayPart, Op::DisplayText(_)]
        ));
        assert_eq!(
            program.instructions().last().unwrap().op.console_effect(),
            Some(ConsoleEffect::Stdout)
        );
    }
    if let Some(path) = env::var_os("SYLE_LIBRARY_AUTHORITY_RESULTS") {
        fs::write(path, rows).unwrap();
    }
}
