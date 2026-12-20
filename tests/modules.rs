//! SYL-GRAM-003 / SYL-MEM-002 / SYL-SEC-001. Compare the production
//! project frontend, target-aware test observer and real Windows CLI.
use std::{
    collections::BTreeSet,
    env,
    fmt::Write as _,
    fs,
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
    time::{SystemTime, UNIX_EPOCH},
};
use syle::{
    Edition, Timings, compile_project,
    ir::{self, Profile},
};
#[path = "support/advanced_text_cases.rs"]
mod advanced_text;
#[path = "support/contextual_cases.rs"]
#[allow(dead_code)] // The instrumentation harness consumes the resource subset.
mod contextual;
#[path = "support/controlled_english_cases.rs"]
#[allow(dead_code)] // The instrumentation harness consumes the resource subset.
mod controlled_english;
#[path = "support/declarative_cases.rs"]
#[allow(dead_code)] // The accounting harness consumes the resource subset.
mod declarative;
#[path = "support/generic_cases.rs"]
mod generic;
#[path = "support/grammar_extension_cases.rs"]
mod grammar_extensions;
#[path = "support/interactive_io_cases.rs"]
mod interactive_io;
#[path = "support/library_cases.rs"]
mod library;
#[path = "support/loop_control_cases.rs"]
mod loop_control;
#[path = "support/mutable_traversal_cases.rs"]
#[allow(dead_code)] // The accounting harness consumes the instrumented subset.
mod mutable_traversal;
#[path = "support/observer.rs"]
mod observer;
#[path = "support/owned_alternative_cases.rs"]
mod owned_alternatives;
#[path = "support/module_cases.rs"]
mod project_cases;
#[path = "support/structured_return_cases.rs"]
mod structured_returns;
#[path = "support/tagged_cases.rs"]
mod tagged;
use project_cases::{Expected::*, Tree, cases};

struct Scratch(PathBuf);
impl Scratch {
    fn new(label: &str) -> Self {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = env::temp_dir().join(format!(
            "Syle modules {label} {} {stamp}",
            std::process::id()
        ));
        fs::create_dir(&dir).unwrap();
        Self(dir)
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn cli(root: &Path, build: bool, profile: &str, output: &str) -> Output {
    run_cli(
        root.parent().unwrap(),
        &root.join("main.syl"),
        profile,
        build.then(|| root.join(output)).as_deref(),
    )
}
fn run_cli(cwd: &Path, source: &Path, profile: &str, output: Option<&Path>) -> Output {
    let mut c = Command::new(env!("CARGO_BIN_EXE_syle"));
    c.current_dir(cwd)
        .env_remove("SYLE_TIMINGS")
        .args([
            if output.is_some() { "build" } else { "check" },
            "--edition",
            "evolution",
        ])
        .arg(source)
        .args(["--target", profile]);
    if let Some(path) = output {
        c.arg("-o").arg(path);
    }
    c.output().unwrap()
}
fn success(r: Output, id: &str) {
    assert!(
        r.status.success() && r.stdout.is_empty() && r.stderr.is_empty(),
        "{id}: {r:?}"
    );
}
fn refused(root: &Path, needle: &str) {
    for dst in ["new.exe", "keep.exe"] {
        let r = cli(root, true, "p64", dst);
        assert_eq!(r.status.code(), Some(1), "{root:?}: {r:?}");
        assert!(
            r.stdout.is_empty() && String::from_utf8_lossy(&r.stderr).contains(needle),
            "{root:?}: {r:?}"
        );
        assert!(!root.join("new.exe").exists());
        assert_eq!(fs::read(root.join("keep.exe")).unwrap(), b"preserve");
        assert!(!fs::read_dir(root).unwrap().any(|e| {
            e.unwrap()
                .file_name()
                .to_string_lossy()
                .starts_with(".syle-build-")
        }));
    }
}
fn hex(b: &[u8]) -> String {
    if b.is_empty() {
        return "-".into();
    }
    b.iter().map(|x| format!("{x:02x}")).collect()
}
fn triple(status: i32, out: &[u8], err: &[u8]) -> String {
    format!("exit={status} stdout={} stderr={}", hex(out), hex(err))
}
fn expected(tag: &str, out: &[u8]) -> String {
    if tag == "ok" {
        triple(0, out, b"")
    } else {
        triple(1, out, format!("{tag}\n").as_bytes())
    }
}
#[test]
fn module_conformance() {
    project_conformance(
        cases().into_iter().map(|tree| (tree, Vec::new())),
        "SYLE_MODULE_RESULTS",
    );
}

#[test]
fn library_conformance() {
    project_conformance(library::cases().into_iter(), "SYLE_LIBRARY_RESULTS");
}

#[test]
fn tagged_conformance() {
    project_conformance(tagged::cases().into_iter(), "SYLE_TAGGED_RESULTS");
}

#[test]
fn generic_conformance() {
    project_conformance(generic::cases().into_iter(), "SYLE_GENERIC_RESULTS");
}

#[test]
fn owned_alternative_conformance() {
    project_conformance(
        owned_alternatives::cases().into_iter(),
        "SYLE_OWNED_ALTERNATIVE_RESULTS",
    );
}

#[test]
fn advanced_text_conformance() {
    project_conformance(
        advanced_text::cases().into_iter(),
        "SYLE_ADVANCED_TEXT_RESULTS",
    );
}

#[test]
fn declarative_conformance() {
    project_conformance(declarative::cases().into_iter(), "SYLE_DECLARATIVE_RESULTS");
}

#[test]
fn controlled_english_conformance() {
    project_conformance(
        controlled_english::cases().into_iter(),
        "SYLE_CONTROLLED_ENGLISH_RESULTS",
    );
}

#[test]
fn controlled_english_canonical_ir() {
    fn compile(tree: &Tree, profile: Profile) -> ir::Program {
        compile_project(
            Path::new("main.syl"),
            &tree.files["main.syl"],
            profile,
            Edition::Evolution,
            &mut Timings::default(),
            |name| tree.load(name),
        )
        .unwrap_or_else(|error| panic!("{}: {error}", tree.id))
    }

    let mut rows = String::from("id\tprofile\tresult\n");
    for ((english, _), (conventional, _)) in controlled_english::canonical_pairs() {
        for (width, profile) in [("P32", Profile::P32), ("P64", Profile::P64)] {
            let left = compile(&english, profile);
            let right = compile(&conventional, profile);
            let id = &english.id;
            assert_eq!(left.instructions(), right.instructions(), "{id}");
            assert_eq!(left.literals(), right.literals(), "{id}");
            assert_eq!(left.signatures(), right.signatures(), "{id}");
            assert!(
                left.records().is_empty() && right.records().is_empty(),
                "{id}"
            );
            assert_eq!(left.functions().len(), right.functions().len(), "{id}");
            for (a, b) in left.functions().iter().zip(right.functions()) {
                assert_eq!(a.code, b.code, "{id}");
                assert_eq!((a.module, a.exported), (b.module, b.exported), "{id}");
                assert!(
                    a.specialization.is_none() && b.specialization.is_none(),
                    "{id}"
                );
            }
            use std::fmt::Write;
            writeln!(rows, "{id}\t{width}\tPASS").unwrap();
        }
    }
    if let Some(path) = env::var_os("SYLE_CONTROLLED_ENGLISH_IR_RESULTS") {
        fs::write(path, rows).unwrap();
    }
}

#[test]
fn controlled_english_requires_evolution() {
    for source in [
        "Yield if 1 is equal to 2 then 1 else 0",
        "Let x be 1 Increase x by 2 Yield x",
        "Repeat 2 do End repeat Yield 0",
    ] {
        for profile in [Profile::P32, Profile::P64] {
            assert!(
                syle::compile_edition(
                    source.as_bytes(),
                    profile,
                    Edition::Genesis,
                    &mut Timings::default(),
                )
                .is_err(),
                "Genesis accepted {source}",
            );
        }
    }
}

#[test]
fn contextual_conformance() {
    project_conformance(contextual::cases().into_iter(), "SYLE_CONTEXTUAL_RESULTS");
}

#[test]
fn structured_return_conformance() {
    project_conformance(
        structured_returns::cases().into_iter(),
        "SYLE_STRUCTURED_RETURN_RESULTS",
    );
}

#[test]
fn loop_control_conformance() {
    project_conformance(
        loop_control::cases().into_iter(),
        "SYLE_LOOP_CONTROL_RESULTS",
    );
}

#[test]
fn interactive_io_conformance() {
    project_conformance(
        interactive_io::cases()
            .into_iter()
            .chain(interactive_io::demonstrations()),
        "SYLE_INTERACTIVE_IO_RESULTS",
    );
}

#[test]
fn grammar_extension_conformance() {
    project_conformance(
        grammar_extensions::cases().into_iter(),
        "SYLE_GRAMMAR_EXTENSION_RESULTS",
    );
}

#[test]
fn grammar_extension_canonical_calls() {
    fn compile(tree: &Tree, profile: Profile) -> ir::Program {
        compile_project(
            Path::new("main.syl"),
            &tree.files["main.syl"],
            profile,
            Edition::Evolution,
            &mut Timings::default(),
            |name| tree.load(name),
        )
        .unwrap_or_else(|error| panic!("{}: {error}", tree.id))
    }

    let mut rows = String::from("id\tprofile\tresult\n");
    for ((phrase, _), (call, _)) in grammar_extensions::differential() {
        for profile in [Profile::P32, Profile::P64] {
            let left = compile(&phrase, profile);
            let right = compile(&call, profile);
            assert_eq!(left.instructions(), right.instructions(), "{}", phrase.id);
            assert_eq!(left.literals(), right.literals(), "{}", phrase.id);
            assert_eq!(left.signatures(), right.signatures(), "{}", phrase.id);
            assert_eq!(left.functions().len(), right.functions().len());
            for (l, r) in left.functions().iter().zip(right.functions()) {
                assert_eq!(l.code, r.code, "{}", phrase.id);
            }
            writeln!(rows, "{}\t{profile:?}\tPASS", phrase.id).unwrap();
        }
    }

    let source = b"Define expression bytes version 1 \"the byte count of {x}\" using byteLength(x) End expression Use expression bytes version 1 text=\"hello\" Display \"world\" Yield the byte count of text";
    let ordinary = b"text=\"hello\" Display \"world\" Yield byteLength(text)";
    for profile in [Profile::P32, Profile::P64] {
        let compile = |bytes| {
            syle::compile_edition(bytes, profile, Edition::Evolution, &mut Timings::default())
                .unwrap()
        };
        let left = compile(source);
        let right = compile(ordinary);
        assert_eq!(left.instructions(), right.instructions());
        assert_eq!(left.literals(), right.literals());
    }
    if let Some(path) = env::var_os("SYLE_GRAMMAR_EXTENSION_IR_RESULTS") {
        fs::write(path, rows).unwrap();
    }
}

#[test]
fn grammar_extension_diagnostic_origins_and_edition() {
    let definitions = "Define expression a version 1 \"the square of {x}\" using f(x) End expression Define expression b version 1 \"the square of number {x}\" using f(x) End expression ";
    let activation = "Use expression a version 1";
    let conflict = "Use expression b version 1";
    let source = format!("{definitions}{activation} {conflict} Yield 0");
    let compile = |source: &str, profile, edition| {
        syle::compile_edition(source.as_bytes(), profile, edition, &mut Timings::default())
    };
    for profile in [Profile::P32, Profile::P64] {
        let diagnostic = compile(&source, profile, Edition::Evolution).unwrap_err();
        let span = diagnostic.span;
        let related = diagnostic.related.unwrap().0;
        assert_eq!(diagnostic.code, "G003");
        assert_eq!(&source[span.start..span.end], conflict);
        assert_eq!(&source[related.start..related.end], activation);

        let source = include_str!("../examples/evolution/grammar-extensions/square.syl");
        assert!(compile(source, profile, Edition::Genesis).is_err());
        let wrong = source.replace("the square of 12", "the square of true");
        let diagnostic = compile(&wrong, profile, Edition::Evolution).unwrap_err();
        assert_eq!(diagnostic.code, "G005");
        assert_eq!(
            &wrong[diagnostic.span.start..diagnostic.span.end],
            "the square of true"
        );
    }
}

#[test]
fn mutable_traversal_conformance() {
    project_conformance(
        mutable_traversal::cases().into_iter(),
        "SYLE_MUTABLE_TRAVERSAL_RESULTS",
    );
}

#[test]
fn mutable_traversal_differential_ir() {
    let compile = |tree: &Tree, profile: Profile| {
        let program = compile_project(
            Path::new("main.syl"),
            &tree.files["main.syl"],
            profile,
            Edition::Evolution,
            &mut Timings::default(),
            |name| tree.load(name),
        )
        .unwrap_or_else(|error| panic!("{}: {error}", tree.id));
        program.validate().unwrap();
        program
    };
    let mut rows = String::from("id\tprofile\tresult\n");
    for ((mutable, _), (indexed, _)) in mutable_traversal::differential() {
        for profile in [Profile::P32, Profile::P64] {
            let candidate = compile(&mutable, profile);
            let conventional = compile(&indexed, profile);
            let code = candidate.instructions();
            let (opening, start, element, index) = code
                .iter()
                .enumerate()
                .find_map(|(position, ins)| {
                    if let ir::Op::EachMutableStart(element, Some(index)) = ins.op {
                        Some((position, ins, element, index))
                    } else {
                        None
                    }
                })
                .unwrap_or_else(|| panic!("{}: missing indexed mutable traversal", mutable.id));
            assert_ne!(element, index, "{}", mutable.id);
            assert!(
                matches!(code[opening - 1].op, ir::Op::MutableTraversalLoan(_)),
                "{}",
                mutable.id
            );
            assert!(
                code.iter()
                    .any(|ins| ins.op == ir::Op::ReadElement(element) && ins.ty == start.ty),
                "{}",
                mutable.id
            );
            assert!(
                code.iter()
                    .any(|ins| ins.op == ir::Op::WriteElement(element)),
                "{}",
                mutable.id
            );
            for transfer in [ir::Op::ExitLoop(opening), ir::Op::ContinueLoop(opening)] {
                assert!(code.iter().any(|ins| ins.op == transfer), "{}", mutable.id);
            }
            assert!(
                !conventional.instructions().iter().any(|ins| matches!(
                    ins.op,
                    ir::Op::EachMutableStart(..)
                        | ir::Op::MutableTraversalLoan(_)
                        | ir::Op::ReadElement(_)
                        | ir::Op::WriteElement(_)
                        | ir::Op::InputElement(_)
                )),
                "{}",
                indexed.id
            );
            assert!(
                conventional
                    .instructions()
                    .iter()
                    .any(|ins| ins.op == ir::Op::IndexWrite),
                "{}",
                indexed.id
            );
            writeln!(rows, "{}\t{profile:?}\tPASS", mutable.id).unwrap();
        }
    }
    if let Some(path) = env::var_os("SYLE_MUTABLE_TRAVERSAL_IR_RESULTS") {
        fs::write(path, rows).unwrap();
    }
}

#[test]
fn mutable_traversal_requires_evolution() {
    let source = b"a=[4] For each mutable x in a do Increase x by 1 End for Yield a[0]";
    let compile =
        |edition| syle::compile_edition(source, Profile::P64, edition, &mut Timings::default());
    assert!(compile(Edition::Genesis).is_err());
    assert!(compile(Edition::Evolution).is_ok());
}

#[test]
fn loop_control_differential_ir() {
    fn destinations(program: &ir::Program, expected: bool, id: &str) {
        let mut transfers = [0, 0];
        for code in std::iter::once(program.instructions()).chain(
            program
                .functions()
                .iter()
                .map(|function| function.code.as_slice()),
        ) {
            let mut loops = Vec::new();
            for (ordinal, instruction) in code.iter().enumerate() {
                match instruction.op {
                    ir::Op::LoopHead | ir::Op::RepeatStart | ir::Op::EachStart(..) => {
                        loops.push(ordinal);
                    }
                    ir::Op::EndLoop | ir::Op::RepeatEnd | ir::Op::EachEnd => {
                        assert!(loops.pop().is_some(), "{id}");
                    }
                    ir::Op::ExitLoop(target) | ir::Op::ContinueLoop(target) => {
                        assert_eq!(loops.last(), Some(&target), "{id}");
                        assert_eq!(instruction.ty, None, "{id}");
                        transfers
                            [usize::from(matches!(instruction.op, ir::Op::ContinueLoop(_)))] += 1;
                    }
                    _ => {}
                }
            }
            assert!(loops.is_empty(), "{id}");
        }
        assert_eq!(transfers, [usize::from(expected); 2], "{id}");
    }

    let mut rows = String::from("id\tprofile\tresult\n");
    for ((structured, _), (explicit, _)) in loop_control::differential() {
        for profile in [Profile::P32, Profile::P64] {
            for (tree, transfers) in [(&structured, true), (&explicit, false)] {
                let program = compile_project(
                    Path::new("main.syl"),
                    &tree.files["main.syl"],
                    profile,
                    Edition::Evolution,
                    &mut Timings::default(),
                    |name| tree.load(name),
                )
                .unwrap_or_else(|error| panic!("{}: {error}", tree.id));
                program.validate().unwrap();
                destinations(&program, transfers, &tree.id);
            }
            writeln!(rows, "{}\t{profile:?}\tPASS", structured.id).unwrap();
        }
    }
    if let Some(path) = env::var_os("SYLE_LOOP_CONTROL_IR_RESULTS") {
        fs::write(path, rows).unwrap();
    }
}

#[test]
fn structured_return_differential_ir() {
    let mut rows = String::from("id\tprofile\tresult\n");
    for ((structured, _), (explicit, _)) in structured_returns::differential() {
        for profile in [Profile::P32, Profile::P64] {
            let compile = |tree: &Tree| {
                let program = compile_project(
                    Path::new("main.syl"),
                    &tree.files["main.syl"],
                    profile,
                    Edition::Evolution,
                    &mut Timings::default(),
                    |name| tree.load(name),
                )
                .unwrap_or_else(|error| panic!("{}: {error}", tree.id));
                program.validate().unwrap();
                program
            };
            let early = compile(&structured);
            let final_only = compile(&explicit);
            assert_eq!(
                early.signatures(),
                final_only.signatures(),
                "{}",
                structured.id
            );
            for (program, nested) in [(&early, true), (&final_only, false)] {
                let code = &program.functions()[0].code;
                assert!(
                    matches!(code.last().unwrap().op, ir::Op::Return),
                    "{}",
                    structured.id
                );
                assert_eq!(
                    code[..code.len() - 1]
                        .iter()
                        .any(|ins| matches!(ins.op, ir::Op::Return)),
                    nested,
                    "{}",
                    structured.id
                );
                assert!(
                    !program
                        .instructions()
                        .iter()
                        .any(|ins| matches!(ins.op, ir::Op::Return))
                );
            }
            writeln!(rows, "{}\t{profile:?}\tPASS", structured.id).unwrap();
        }
    }
    if let Some(path) = env::var_os("SYLE_STRUCTURED_RETURN_IR_RESULTS") {
        fs::write(path, rows).unwrap();
    }
}

#[test]
fn contextual_canonical_ir() {
    fn compile(tree: &Tree, profile: Profile) -> ir::Program {
        compile_project(
            Path::new("main.syl"),
            &tree.files["main.syl"],
            profile,
            Edition::Evolution,
            &mut Timings::default(),
            |name| tree.load(name),
        )
        .unwrap_or_else(|error| panic!("{}: {error}", tree.id))
    }

    fn compare(left: &[ir::Instruction], right: &[ir::Instruction], id: &str) {
        let hidden: BTreeSet<_> = left
            .iter()
            .filter_map(|inst| {
                if let ir::Op::BindScalar(binding) = inst.op {
                    Some(binding)
                } else {
                    None
                }
            })
            .collect();
        let projected: Vec<_> = left
            .iter()
            .map(|inst| {
                let op = match inst.op {
                    ir::Op::BindScalar(binding) => ir::Op::Bind(binding),
                    op => op,
                };
                ir::Instruction { op, ty: inst.ty }
            })
            .collect();
        assert_eq!(projected, right, "{id}");
        assert!(
            right.iter().all(|inst| match inst.op {
                ir::Op::Update(binding) | ir::Op::Input(binding) => !hidden.contains(&binding),
                _ => true,
            }),
            "{id}"
        );
    }

    fn observe(program: &ir::Program, input: &[u8]) -> (String, Vec<u8>, Vec<(char, i128)>) {
        let mut heap = observer::resources::Resources::default();
        heap.detailed = true;
        let mut output = Vec::new();
        let mut input = input;
        let result = observer::observe_resources(program, &mut input, &mut output, &mut heap);
        (result, output, heap.events)
    }

    let mut rows = String::from("id\tprofile\tresult\n");
    for ((english, left_input), (explicit, right_input)) in contextual::pairs() {
        let id = &english.id;
        for (width, profile) in [("P32", Profile::P32), ("P64", Profile::P64)] {
            let left = compile(&english, profile);
            let right = compile(&explicit, profile);
            compare(left.instructions(), right.instructions(), id);
            assert_eq!(left.literals(), right.literals(), "{id}");
            assert_eq!(left.signatures(), right.signatures(), "{id}");
            assert!(
                left.records().is_empty() && right.records().is_empty(),
                "{id}"
            );
            assert_eq!(left.functions().len(), right.functions().len(), "{id}");
            for (a, b) in left.functions().iter().zip(right.functions()) {
                compare(&a.code, &b.code, id);
                assert_eq!((a.module, a.exported), (b.module, b.exported), "{id}");
                assert_eq!(a.specialization, b.specialization, "{id}");
            }
            assert_eq!(
                observe(&left, &left_input),
                observe(&right, &right_input),
                "{id}"
            );
            writeln!(rows, "{id}\t{width}\tPASS").unwrap();
        }
    }
    if let Some(path) = env::var_os("SYLE_CONTEXTUAL_IR_RESULTS") {
        fs::write(path, rows).unwrap();
    }
}

#[test]
fn contextual_diagnostic_spans_and_edition() {
    let mut rows = String::from("id\tprofile\texpected\tobserved\tresult\n");
    for (width, profile) in [("P32", Profile::P32), ("P64", Profile::P64)] {
        for (id, source, code, primary, related, term) in [
            (
                "grammar-legacy-missing-result",
                "Yield the result",
                "G006",
                "result",
                None,
                Some("Compute"),
            ),
            ("grammar-reserved-it", "Yield it", "G012", "it", None, None),
            (
                "grammar-missing-element",
                "Yield the current element",
                "G001",
                "the current element",
                None,
                None,
            ),
            (
                "grammar-missing-index",
                "Yield the current index",
                "G001",
                "the current index",
                None,
                None,
            ),
            (
                "grammar-missing-inner-index",
                "a=[1] For each outer at p in a do Display Sum of the current index for inner in a End sum End for Yield 0",
                "G001",
                "the current index",
                Some("inner"),
                None,
            ),
            (
                "grammar-type-text",
                "Compute \"abc\" End compute Yield 0",
                "G005",
                "\"abc\"",
                None,
                None,
            ),
        ] {
            let Err(error) = syle::compile_edition(
                source.as_bytes(),
                profile,
                Edition::Evolution,
                &mut Timings::default(),
            ) else {
                panic!("{id}: source unexpectedly accepted");
            };
            let start = source.find(primary).unwrap();
            let end = start + primary.len();
            assert_eq!(error.code, code, "{id}: {error:?}");
            assert_eq!(
                (error.span.start, error.span.end),
                (start, end),
                "{id}: {error:?}"
            );
            let relation = related.map(|name| {
                let start = source.find(&format!("for {name}")).unwrap() + "for ".len();
                (start, start + name.len())
            });
            let got_relation = error.related.map(|(span, _)| (span.start, span.end));
            assert_eq!(got_relation, relation, "{id}: {error:?}");
            if let Some(term) = term {
                assert!(error.message.contains(term), "{id}: {error:?}");
            }
            let expected = format!("{code}@{start}..{end}");
            let observed = format!("{}@{}..{}", error.code, error.span.start, error.span.end);
            let (want, got) = match (relation, got_relation) {
                (Some((a, b)), Some((c, d))) => (
                    format!("{expected}/{a}..{b}"),
                    format!("{observed}/{c}..{d}"),
                ),
                _ => (expected, observed),
            };
            writeln!(rows, "{id}\t{width}\t{want}\t{got}\tPASS").unwrap();
        }
        for source in [
            "Compute 5 End compute Yield the result",
            "Yield the result",
            "Yield the current element",
            "Yield the current index",
        ] {
            assert!(
                syle::compile_edition(
                    source.as_bytes(),
                    profile,
                    Edition::Genesis,
                    &mut Timings::default(),
                )
                .is_err(),
                "Genesis accepted {source}",
            );
        }
        assert!(
            syle::compile_edition(
                b"Compute=3 Yield Compute",
                profile,
                Edition::Genesis,
                &mut Timings::default()
            )
            .is_ok()
        );
    }
    if let Some(path) = env::var_os("SYLE_CONTEXTUAL_DIAGNOSTICS") {
        fs::write(path, rows).unwrap();
    }
}

#[test]
fn contextual_native_frame_and_stack() {
    let tmp = Scratch::new("contextual frame");
    let root = &tmp.0;
    let variables: Vec<_> = (0..448).map(|i| format!("n{i}")).collect();
    let declarations: String = variables
        .iter()
        .map(|n| format!("{n}=0 Read {n} "))
        .collect();
    let source = format!(
        "{declarations} Compute {} End compute Yield the result",
        variables.join("+")
    );
    fs::write(root.join("main.syl"), source).unwrap();
    fs::write(root.join("keep.exe"), "preserve").unwrap();
    for width in ["p32", "p64"] {
        success(cli(root, false, width, ""), "wide Compute frontend");
    }
    refused(root, "native frame exceeds 3072 bytes");

    fs::write(
        root.join("main.syl"),
        "Compute 7 End compute Yield the result",
    )
    .unwrap();
    success(
        cli(root, true, "p64", "normal.exe"),
        "small Compute native build",
    );
    let image = fs::read(root.join("normal.exe")).unwrap();
    let header = u32::from_le_bytes(image[0x3c..0x40].try_into().unwrap()) as usize;
    assert_eq!(&image[header..header + 4], b"PE\0\0");
    let reserve = u64::from_le_bytes(image[header + 96..header + 104].try_into().unwrap());
    assert_eq!(reserve, 1_048_576);
    if let Some(path) = env::var_os("SYLE_CONTEXTUAL_NATIVE_LIMITS") {
        fs::write(path, format!(
            "id\tprofile\texpected\tobserved\tresult\nstress-frame-only-compute\tP64\tnative frame exceeds 3072 bytes\tnative frame exceeds 3072 bytes\tPASS\nstress-stack-reserve\tP64\t1048576\t{reserve}\tPASS\n"
        )).unwrap();
    }
}

#[test]
fn advanced_text_equivalence() {
    fn compile(tree: &Tree, profile: Profile) -> ir::Program {
        compile_project(
            Path::new("main.syl"),
            &tree.files["main.syl"],
            profile,
            Edition::Evolution,
            &mut Timings::default(),
            |name| tree.load(name),
        )
        .unwrap_or_else(|error| panic!("{}: {error}", tree.id))
    }

    fn observe(program: &ir::Program) -> (String, Vec<u8>, Vec<(char, i128)>) {
        let mut heap = observer::resources::Resources::default();
        heap.detailed = true;
        let mut output = Vec::new();
        let result = observer::observe_resources(program, &mut &[][..], &mut output, &mut heap);
        (result, output, heap.events)
    }

    for ((english, _), (conventional, _)) in advanced_text::pairs() {
        for profile in [Profile::P32, Profile::P64] {
            let lhs = compile(&english, profile);
            let rhs = compile(&conventional, profile);
            let id = &english.id;
            assert_eq!(lhs.instructions(), rhs.instructions(), "{id}");
            assert_eq!(lhs.literals(), rhs.literals(), "{id}");
            assert_eq!(lhs.signatures(), rhs.signatures(), "{id}");
            assert!(lhs.records().is_empty() && rhs.records().is_empty(), "{id}");
            for (left, right) in lhs.functions().iter().zip(rhs.functions()) {
                assert_eq!(left.code, right.code, "{id}");
                assert_eq!(
                    (left.module, left.exported),
                    (right.module, right.exported),
                    "{id}"
                );
                assert!(
                    left.specialization.is_none() && right.specialization.is_none(),
                    "{id}"
                );
            }
            assert_eq!(observe(&lhs), observe(&rhs), "{id}");
        }
    }
}

fn project_conformance(input: impl Iterator<Item = (Tree, Vec<u8>)>, key: &str) {
    let scratch = Scratch::new("relocated");
    let mut rows =
        String::from("id\tedition\tprofile\tstage\tstdin_hex\texpected\tobserved\tresult\n");
    let mut ids = BTreeSet::new();
    for (tree, stdin) in input {
        let id = &tree.id;
        assert!(ids.insert(id.clone()));
        let root = scratch.0.join(id);
        for (name, bytes) in &tree.files {
            let file = root.join(name);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, bytes).unwrap();
        }
        fs::write(root.join("keep.exe"), b"preserve").unwrap();
        for (index, (width, profile)) in [("p32", Profile::P32), ("p64", Profile::P64)]
            .into_iter()
            .enumerate()
        {
            let mut reads = Vec::new();
            let result = compile_project(
                Path::new("main.syl"),
                &tree.files["main.syl"],
                profile,
                Edition::Evolution,
                &mut Timings::default(),
                |name| {
                    assert!(!reads.iter().any(|s| s == name), "duplicate load: {name}");
                    reads.push(name.to_string());
                    tree.load(name)
                },
            );
            let check = cli(&root, false, width, "");
            let (stage, want, got) = match &tree.want[index] {
                Reject(file, code) => {
                    let Err(error) = result else {
                        panic!("{id}: expected {code}")
                    };
                    assert_eq!(error.source, Path::new(file), "{id}: {error}");
                    assert_eq!(error.diagnostic.code, *code, "{id}: {error}");
                    let span = error.diagnostic.span;
                    assert!(
                        span.start <= span.end && span.end <= tree.files[*file].len(),
                        "{id}: {error}"
                    );
                    if *code == "M001" || id == "lib-no-implicit-discovery" {
                        assert!(reads.is_empty(), "{id}");
                    }
                    if id == "indirect-cycle" {
                        assert!(
                            error
                                .render()
                                .contains("main.syl -> lib.syl -> b.syl -> lib.syl")
                        );
                    }
                    if id == "library-after-move" {
                        assert!(error.render().contains("earlier ownership transfer"));
                    }
                    let needle = format!("bytes [{},{}): error {code} ", span.start, span.end);
                    assert_eq!(check.status.code(), Some(1), "{id}: {check:?}");
                    let stderr = String::from_utf8(check.stderr).unwrap();
                    assert!(
                        check.stdout.is_empty()
                            && stderr.starts_with(&root.join(file).display().to_string())
                            && stderr.contains(&needle),
                        "{id}: {stderr}"
                    );
                    if index == 1 {
                        refused(&root, &needle);
                    }
                    (
                        "compile rejection",
                        format!("{file} {code}"),
                        format!("{} {}", error.source.display(), error.diagnostic.code),
                    )
                }
                Run(tag, out) => {
                    let program = result.unwrap_or_else(|e| panic!("{id}: {e}"));
                    success(check, id);
                    assert_eq!(program.modules().len(), reads.len() + 1);
                    if id == "demo-diamond" {
                        assert_eq!(reads, ["left.syl", "calculations.syl", "right.syl"]);
                    }
                    if id == "lib-gcd-first-negative" {
                        assert_eq!(reads, ["core/math.syl"]);
                    }
                    let mut heap = observer::resources::Resources::default();
                    heap.fail = tree.fail;
                    let mut bytes = vec![];
                    let value = observer::observe_resources(
                        &program,
                        &mut &stdin[..],
                        &mut bytes,
                        &mut heap,
                    );
                    let status = if value.starts_with('R') {
                        value.as_str()
                    } else {
                        bytes.extend_from_slice(format!("{value}\n").as_bytes());
                        "ok"
                    };
                    let want = expected(tag, out.as_bytes());
                    let semantic = expected(status, &bytes);
                    assert_eq!(semantic, want, "{id} {width}");
                    let freed: Vec<_> = heap
                        .events
                        .iter()
                        .filter_map(|&(k, n)| (k == 'F').then_some(n))
                        .collect();
                    assert_eq!(freed, tree.drops, "{id}");
                    if tree.fail != 0 {
                        ("injected allocation failure observer", want, semantic)
                    } else if index == 0 {
                        ("target IR observer", want, semantic)
                    } else {
                        success(cli(&root, true, width, "new.exe"), id);
                        let mut command = Command::new(root.join("new.exe"));
                        command.current_dir(&scratch.0).env("PATH", "");
                        if !stdin.is_empty() {
                            let path = root.join("stdin");
                            fs::write(&path, &stdin).unwrap();
                            command.stdin(Stdio::from(fs::File::open(path).unwrap()));
                        }
                        let run = command.output().unwrap();
                        (
                            "native PE",
                            want,
                            triple(run.status.code().unwrap(), &run.stdout, &run.stderr),
                        )
                    }
                }
            };
            assert_eq!(got, want, "{id} {width}");
            rows.push_str(&format!(
                "{id}\tevolution\t{}\t{stage}\t{}\t{want}\t{got}\tPASS\n",
                width.to_uppercase(),
                hex(&stdin),
            ));
        }
    }
    if let Some(path) = env::var_os(key) {
        fs::write(path, rows).unwrap();
    }
}

#[test]
fn mandatory_example_runs_before_and_after_relocation() {
    let tmp = Scratch::new("example");
    let original = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/evolution/modules");
    let staged = tmp.0.join("staged project");
    let relocated = tmp.0.join("relocated project");
    let run_dir = tmp.0.join("standalone run");
    fs::create_dir(&staged).unwrap();
    fs::create_dir(&run_dir).unwrap();
    for name in ["main.syl", "calculations.syl"] {
        fs::copy(original.join(name), staged.join(name)).unwrap();
    }
    let original_exe = tmp.0.join("original.exe");
    let original_src = original.join("main.syl");
    success(
        run_cli(&tmp.0, &original_src, "p64", Some(&original_exe)),
        "original",
    );
    fs::rename(&staged, &relocated).unwrap();
    let relocated_exe = tmp.0.join("relocated.exe");
    success(
        run_cli(
            &relocated,
            Path::new("main.syl"),
            "p64",
            Some(&relocated_exe),
        ),
        "relocated",
    );
    let retained = fs::read(&relocated_exe).unwrap();
    let refusal = run_cli(
        &relocated,
        Path::new("main.syl"),
        "p64",
        Some(&relocated_exe),
    );
    assert_eq!(refusal.status.code(), Some(1));
    assert!(refusal.stdout.is_empty());
    assert!(String::from_utf8_lossy(&refusal.stderr).contains("output already exists"));
    assert_eq!(fs::read(&relocated_exe).unwrap(), retained);
    for exe in [original_exe, relocated_exe] {
        let image = run_dir.join(exe.file_name().unwrap());
        fs::copy(exe, &image).unwrap();
        let run = Command::new(image)
            .current_dir(&run_dir)
            .env("PATH", "")
            .output()
            .unwrap();
        assert_eq!(
            (run.status.code(), &run.stdout[..], &run.stderr[..]),
            (Some(0), &b"150\n"[..], &b""[..])
        );
    }
}

#[test]
fn filesystem_identity_and_publication() {
    let tmp = Scratch::new("identity");
    let root = tmp.0.join("project");
    fs::create_dir(&root).unwrap();
    fs::write(root.join("keep.exe"), "preserve").unwrap();
    let import = |name: &str| {
        fs::write(
            root.join("main.syl"),
            format!("Import \"{name}\" as lib Yield 0"),
        )
        .unwrap()
    };
    let library = root.join("real.syl");
    fs::write(&library, "").unwrap();
    import("REAL.syl");
    refused(&root, "M002");
    fs::hard_link(&library, root.join("alias.syl")).unwrap();
    import("alias.syl");
    refused(&root, "M002");
    fs::remove_file(root.join("alias.syl")).unwrap();
    fs::create_dir(root.join("directory.syl")).unwrap();
    import("directory.syl");
    refused(&root, "M002");
    let inaccessible =
        std::os::windows::fs::OpenOptionsExt::share_mode(fs::OpenOptions::new().read(true), 0)
            .open(&library)
            .unwrap();
    import("real.syl");
    refused(&root, "M002");
    drop(inaccessible);
    let outside = tmp.0.join("outside");
    fs::create_dir(&outside).unwrap();
    fs::write(outside.join("lib.syl"), "").unwrap();
    let junction=Command::new("powershell.exe").current_dir(&root).args(["-NoProfile","-NonInteractive","-Command","New-Item -ErrorAction Stop -ItemType Junction -Path bridge -Target (Resolve-Path ../outside).Path"]).output().unwrap();
    assert!(junction.status.success(), "{junction:?}");
    import("bridge/lib.syl");
    refused(&root, "M002");
    fs::remove_dir(root.join("bridge")).unwrap();
    assert!(outside.join("lib.syl").exists());
    match std::os::windows::fs::symlink_file(outside.join("lib.syl"), root.join("link.syl")) {
        Ok(()) => {
            import("link.syl");
            refused(&root, "M002");
        }
        Err(e) if e.raw_os_error() == Some(1314) => {
            eprintln!("File symlink creation requires privilege. Junction tested.")
        }
        Err(e) => panic!("symlink creation failed: {e}"),
    }
    import("real.syl");
    success(cli(&root, false, "p64", ""), "ordinary file");
    let r = cli(&root, true, "p64", "keep.exe");
    assert_eq!(r.status.code(), Some(1));
    assert_eq!(fs::read(root.join("keep.exe")).unwrap(), b"preserve");
}

#[test]
fn private_wide_call_still_hits_native_frame_limit() {
    let tmp = Scratch::new("frame");
    let root = &tmp.0;
    let params = (0..64)
        .map(|i| format!("p{i}:Wide"))
        .collect::<Vec<_>>()
        .join(",");
    let args = ["w"; 64].join(",");
    let source=format!("Record Wide(a:Int,b:Int,c:Int,d:Int,e:Int,f:Int,g:Int,h:Int)
        Function wide({params}) returns Int Return Field named h of p63 End function
        Export Function run() returns Int w=New record Wide(1,2,3,4,5,6,7,8) Return wide({args}) End function");
    fs::write(root.join("lib.syl"), source).unwrap();
    fs::write(
        root.join("main.syl"),
        "Import \"lib.syl\" as m Yield m::run()",
    )
    .unwrap();
    fs::write(root.join("keep.exe"), "preserve").unwrap();
    for width in ["p32", "p64"] {
        success(cli(root, false, width, ""), "wide frontend");
    }
    refused(root, "native frame exceeds 3072 bytes");
}
