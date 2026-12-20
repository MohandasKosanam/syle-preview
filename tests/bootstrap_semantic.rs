//! SYL-033 bootstrap evidence for SYL-COMP-001, SYL-STD-005 and SYL-SEC-001.
use std::{
    collections::BTreeSet,
    env,
    fmt::Write as _,
    fs,
    io::Write as _,
    path::{Path, PathBuf},
    process::{Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};

use syle::{
    Edition, Timings, compile, compile_project,
    ir::{self, Profile, Program},
};

#[path = "support/observer.rs"]
mod observer;
#[path = "support/semantic_cases.rs"]
mod semantic_cases;
#[path = "support/semantic_reference.rs"]
mod semantic_reference;

use observer::{
    ByteFile, ByteFiles, observe_resources_with_files, observe_resources_with_files_bounded,
    resources::Resources,
};
use semantic_cases::{Judgment, SourceCase, lexical_cases, malformed_bundles, pack, source_cases};

const TARGETS: [(u8, Profile); 2] = [(32, Profile::P32), (64, Profile::P64)];
const INVALID_BUNDLE: &str = "B104 0 0 65535 65535";
const BUNDLE: &str = "entry::bundle";
const RESOLVED: &str = "entry::resolved";
const CEILING_OBSERVER_FUEL: usize = 8_000_000;

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = env::temp_dir().join(format!("syle semantic {} {stamp}", std::process::id()));
        fs::create_dir(&path).unwrap();
        Self(path)
    }

    fn put(&self, name: &str, bytes: &[u8]) {
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(self.0.join(name))
            .unwrap();
        file.write_all(bytes).unwrap();
    }

    fn read(&self, name: &str) -> Vec<u8> {
        fs::read(self.0.join(name)).unwrap()
    }

    fn assert_renamable(&self, name: &str) {
        let path = self.0.join(name);
        let moved = path.with_extension("released");
        fs::rename(&path, &moved).unwrap();
        fs::rename(moved, path).unwrap();
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn cli() -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_syle"));
    command.env_remove("SYLE_TIMINGS");
    command
}

fn build(source: &Path, executable: &Path, edition: &str) {
    let built = cli()
        .args(["build", "--edition", edition])
        .arg(source)
        .arg("-o")
        .arg(executable)
        .output()
        .unwrap();
    assert_native(&built, 0, b"", b"", &source.display().to_string());
}

fn run(executable: &Path, grants: &[&str]) -> Output {
    cli()
        .arg("run")
        .arg(executable)
        .args(grants)
        .output()
        .unwrap()
}

fn assert_native(output: &Output, code: i32, stdout: &[u8], stderr: &[u8], label: &str) {
    assert_eq!(output.status.code(), Some(code), "{label}: {output:?}");
    assert_eq!(output.stdout, stdout, "{label}: {output:?}");
    assert_eq!(output.stderr, stderr, "{label}: {output:?}");
}

struct Stage {
    executable: PathBuf,
    input: &'static str,
    output: &'static str,
}

impl Stage {
    fn build(scratch: &Scratch, source: &Path, input: &'static str, output: &'static str) -> Self {
        let executable = scratch
            .0
            .join(source.file_stem().unwrap())
            .with_extension("exe");
        build(source, &executable, "evolution");
        Self {
            executable,
            input,
            output,
        }
    }

    fn execute(
        &self,
        scratch: &Scratch,
        id: &str,
        input_name: &str,
        input: &[u8],
        stdout: &[u8],
    ) -> (Output, Vec<u8>) {
        let output_name = format!("{id}.{}", self.output);
        let input_grant = format!("entry::{}={input_name}", self.input);
        let output_grant = format!("entry::{}={output_name}", self.output);
        assert_eq!(scratch.read(input_name), input, "{id}: input before launch");
        let native = run(
            &self.executable,
            &["--input", &input_grant, "--output", &output_grant],
        );
        assert_native(&native, 0, stdout, b"", &format!("{id}/{}", self.output));
        assert_eq!(scratch.read(input_name), input, "{id}: input after launch");
        (native, scratch.read(&output_name))
    }
}

#[derive(Default)]
struct Observation {
    result: String,
    display: Vec<u8>,
    bytes: Vec<u8>,
    allocations: usize,
    frees: usize,
    loans: usize,
    loan_ends: usize,
}

fn observe(
    program: &Program,
    bundle: Option<&[u8]>,
    grant_output: bool,
    fail: usize,
    fuel: Option<usize>,
) -> Observation {
    let mut files = ByteFiles::new();
    if let Some(input) = bundle {
        files.insert(BUNDLE.into(), ByteFile::Input(input.to_vec()));
    }
    if grant_output {
        files.insert(RESOLVED.into(), ByteFile::Output(Vec::new()));
    }
    let mut heap = Resources::default();
    heap.fail = fail;
    let mut display = Vec::new();
    let result = match fuel {
        None => {
            observe_resources_with_files(program, &mut &[][..], &mut display, &mut heap, &mut files)
        }
        Some(fuel) => observe_resources_with_files_bounded(
            program,
            &mut &[][..],
            &mut display,
            &mut heap,
            &mut files,
            fuel,
        ),
    };
    let count = |kinds: &[char]| {
        heap.events
            .iter()
            .filter(|(kind, _)| kinds.contains(kind))
            .count()
    };
    let allocated: BTreeSet<_> = heap
        .events
        .iter()
        .filter(|(kind, _)| *kind == 'A')
        .map(|(_, id)| id)
        .collect();
    let freed: BTreeSet<_> = heap
        .events
        .iter()
        .filter(|(kind, _)| *kind == 'F')
        .map(|(_, id)| id)
        .collect();
    assert_eq!(allocated, freed, "{result}: observer allocation identities");
    let allocations = count(&['A']);
    let frees = count(&['F']);
    let loans = count(&['B', 'X', 'Y', 'L', 'P', 'Q']);
    let loan_ends = count(&['E']);
    assert_eq!(allocations, frees, "{result}: observer allocation balance");
    assert_eq!(loans, loan_ends, "{result}: observer loan balance");
    let bytes = match files.remove(RESOLVED) {
        Some(ByteFile::Output(bytes)) if grant_output => bytes,
        None if !grant_output => Vec::new(),
        _ => panic!("{result}: observer output capability changed"),
    };
    Observation {
        result,
        display,
        bytes,
        allocations,
        frees,
        loans,
        loan_ends,
    }
}

fn hex(bytes: &[u8]) -> String {
    if bytes.is_empty() {
        return "-".into();
    }
    let mut encoded = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        write!(encoded, "{byte:02x}").unwrap();
    }
    encoded
}

#[derive(Default)]
struct Evidence<'a> {
    source: &'a [u8],
    tape: &'a [u8],
    tree: &'a [u8],
    bundle: &'a [u8],
    native: Option<&'a Output>,
    sylr: &'a [u8],
    observed: Option<&'a Observation>,
}

struct Ledger(Option<(PathBuf, String)>);

impl Ledger {
    fn new() -> Self {
        Self(env::var_os("SYLE_SEMANTIC_RESULTS").map(|path| {
            (PathBuf::from(path), concat!(
                "id\tcategory\ttarget\tsource_hex\ttape_hex\ttree_hex\tbundle_hex\tnative_status\t",
                "native_stdout_hex\tnative_stderr_hex\tsylr_hex\tp32_yield\tp32_display_hex\t",
                "p32_sylr_hex\tp32_allocs\tp32_frees\tp32_loans\tp32_loan_ends\texpected\n",
            ).into())
        }))
    }

    fn push(
        &mut self,
        id: &str,
        category: &str,
        width: Option<u8>,
        data: Evidence<'_>,
        expected: &str,
    ) {
        let Some((_, raw)) = &mut self.0 else { return };
        let target = width.map_or_else(|| "-".into(), |width| format!("p{width}"));
        let (status, stdout, stderr) = data.native.map_or_else(
            || ("-".into(), "-".into(), "-".into()),
            |native| {
                (
                    native.status.code().unwrap().to_string(),
                    hex(&native.stdout),
                    hex(&native.stderr),
                )
            },
        );
        let (result, display, observed, allocations, frees, loans, ends) =
            data.observed.map_or_else(
                || {
                    (
                        "-",
                        "-".into(),
                        "-".into(),
                        "-".into(),
                        "-".into(),
                        "-".into(),
                        "-".into(),
                    )
                },
                |o| {
                    (
                        o.result.as_str(),
                        hex(&o.display),
                        hex(&o.bytes),
                        o.allocations.to_string(),
                        o.frees.to_string(),
                        o.loans.to_string(),
                        o.loan_ends.to_string(),
                    )
                },
            );
        writeln!(raw, "{id}\t{category}\t{target}\t{}\t{}\t{}\t{}\t{status}\t{stdout}\t{stderr}\t{}\t{result}\t{display}\t{observed}\t{allocations}\t{frees}\t{loans}\t{ends}\t{expected}",
            hex(data.source), hex(data.tape), hex(data.tree), hex(data.bundle), hex(data.sylr)).unwrap();
    }

    fn save(self) {
        if let Some((path, raw)) = self.0 {
            fs::write(path, raw).unwrap();
        }
    }
}

fn u16_at(bytes: &[u8], start: usize) -> u16 {
    u16::from_le_bytes(bytes[start..start + 2].try_into().unwrap())
}

fn check_resolved(
    sylr: &[u8],
    width: u8,
    source: &[u8],
    tree: &[u8],
    case: &SourceCase,
    target: usize,
) {
    let label = format!("{} p{width}", case.id);
    assert_eq!(
        &sylr[..8],
        &[b'S', b'Y', b'L', b'R', 1, 0, width, 1],
        "{label}"
    );
    assert_eq!(usize::from(u16_at(sylr, 8)), source.len(), "{label}");
    let count = usize::from(u16_at(sylr, 10));
    assert_eq!(count, usize::from(u16_at(tree, 8)), "{label}");
    if let Some(expected) = case.nodes {
        assert_eq!(count, expected, "{label}");
    }
    assert_eq!(sylr.len(), 16 + source.len() + 20 * count, "{label}");
    assert_eq!(tree.len(), 10 + 9 * count, "{label}");
    assert_eq!(&sylr[12..12 + source.len()], source, "{label}");
    assert_eq!(&sylr[sylr.len() - 4..], b"DONE", "{label}");
    let mut bindings = Vec::new();
    let mut literals = Vec::new();
    let records = &sylr[12 + source.len()..sylr.len() - 4];
    for (record, node) in records
        .as_chunks::<20>()
        .0
        .iter()
        .zip(tree[10..].as_chunks::<9>().0)
    {
        assert_eq!(record[0], node[0], "{label}: node kind");
        assert_eq!(record[1], 1, "{label}: normalized Int type");
        assert_eq!(&record[2..10], &node[1..9], "{label}: spans and children");
        let binding = u16_at(record, 10);
        if matches!(record[0], 2 | 5) {
            assert!(binding < 169, "{label}: binding index");
            bindings.push(binding);
        } else {
            assert_eq!(binding, u16::MAX, "{label}: absent binding index");
        }
        let literal = i64::from_le_bytes(record[12..20].try_into().unwrap());
        if record[0] == 1 {
            literals.push(literal);
        } else {
            assert_eq!(literal, 0, "{label}: absent literal");
        }
    }
    match &case.targets[target] {
        Judgment::Bindings(expected) => assert_eq!(&bindings, expected, "{label}: binding IDs"),
        Judgment::Literals(expected) => assert_eq!(&literals, expected, "{label}: decoded limbs"),
        Judgment::Resolved => {}
        Judgment::Reject(expected) => panic!("{label}: resolved instead of {expected}"),
    }
}

fn expected_output(diagnostic: Option<&str>) -> (String, &'static str) {
    diagnostic.map_or_else(
        || (String::new(), "0"),
        |error| (format!("ERROR {error}\n"), "1"),
    )
}

struct Analysis<'a> {
    scratch: &'a Scratch,
    native: &'a Stage,
    observer: &'a Program,
}

impl Analysis<'_> {
    fn run(
        &self,
        id: &str,
        bundle: &[u8],
        diagnostic: Option<&str>,
        fuel: Option<usize>,
    ) -> (Output, Vec<u8>, Observation) {
        let input = format!("{id}.bundle");
        self.scratch.put(&input, bundle);
        let (display, result) = expected_output(diagnostic);
        let stdout = format!("{display}{result}\n");
        let (native, bytes) =
            self.native
                .execute(self.scratch, id, &input, bundle, stdout.as_bytes());
        assert_eq!(
            bytes.is_empty(),
            diagnostic.is_some(),
            "{id}: output publication"
        );
        let observed =
            std::panic::catch_unwind(|| observe(self.observer, Some(bundle), true, 0, fuel))
                .unwrap_or_else(|error| {
                    let message = error
                        .downcast_ref::<String>()
                        .map(String::as_str)
                        .or_else(|| error.downcast_ref::<&str>().copied())
                        .unwrap_or("unknown observer panic");
                    panic!("{id}: {message}");
                });
        assert_eq!(observed.result, result, "{id}: P32 result");
        assert_eq!(observed.display, display.as_bytes(), "{id}: P32 display");
        assert_eq!(observed.bytes, bytes, "{id}: P32 output bytes");
        (native, bytes, observed)
    }
}

fn runtime_case(scratch: &Scratch, case: &SourceCase, source_name: &str, ledger: &mut Ledger) {
    if let Some(expected) = case.runtime[0] {
        let program = compile(&case.source, Profile::P32, &mut Timings::default()).unwrap();
        let observed = observe(&program, None, false, 0, None);
        assert_eq!(observed.result, expected, "{}: runtime observer", case.id);
        assert!(
            observed.display.is_empty(),
            "{}: runtime observer stdout",
            case.id
        );
        ledger.push(
            &case.id,
            "runtime-execution",
            Some(32),
            Evidence {
                source: &case.source,
                observed: Some(&observed),
                ..Evidence::default()
            },
            expected,
        );
    }
    if let Some(expected) = case.runtime[1] {
        let executable = scratch.0.join(format!("{}.exe", case.id));
        build(&scratch.0.join(source_name), &executable, "genesis");
        let native = run(&executable, &[]);
        let line = format!("{expected}\n");
        if expected.starts_with('R') {
            assert_native(&native, 1, b"", line.as_bytes(), &case.id);
        } else {
            assert_native(&native, 0, line.as_bytes(), b"", &case.id);
        }
        ledger.push(
            &case.id,
            "runtime-execution",
            Some(64),
            Evidence {
                source: &case.source,
                native: Some(&native),
                ..Evidence::default()
            },
            expected,
        );
    }
}

fn authority_and_faults(
    analysis: &Analysis<'_>,
    bundle: &[u8],
    expected: &[u8],
    ledger: &mut Ledger,
) {
    let scratch = analysis.scratch;
    let stage = analysis.native;
    scratch.put("authority.bundle", bundle);
    for (id, grants, input, output) in [
        (
            "no-input-grant",
            &["--output", "entry::resolved=denied.resolved"][..],
            None,
            true,
        ),
        (
            "no-output-grant",
            &["--input", "entry::bundle=authority.bundle"][..],
            Some(bundle),
            false,
        ),
        (
            "wrong-direction",
            &["--input", "entry::resolved=authority.bundle"][..],
            None,
            false,
        ),
    ] {
        let native = run(&stage.executable, grants);
        assert_native(&native, 1, b"", b"R009\n", id);
        if output {
            assert!(
                scratch.read("denied.resolved").is_empty(),
                "{id}: empty output"
            );
            scratch.assert_renamable("denied.resolved");
        }
        let observed = observe(analysis.observer, input, output, 0, None);
        assert_eq!(observed.result, "R009", "{id}: observer fault");
        assert!(
            observed.display.is_empty() && observed.bytes.is_empty(),
            "{id}: observer output"
        );
        ledger.push(
            id,
            "authority",
            Some(64),
            Evidence {
                bundle,
                native: Some(&native),
                observed: Some(&observed),
                ..Evidence::default()
            },
            "R009",
        );
    }
    assert_eq!(scratch.read("authority.bundle"), bundle);
    scratch.assert_renamable("authority.bundle");

    let baseline = observe(analysis.observer, Some(bundle), true, 0, None);
    assert_eq!(baseline.bytes, expected);
    assert!(baseline.allocations > 4);
    for (id, fail) in [
        ("first-allocation", 1),
        ("late-allocation", baseline.allocations - 1),
    ] {
        let observed = observe(analysis.observer, Some(bundle), true, fail, None);
        assert_eq!(observed.result, "R006", "{id}");
        assert_eq!(observed.allocations, fail - 1, "{id}: allocated prefix");
        assert!(observed.display.is_empty(), "{id}: observer display");
        assert!(
            expected.starts_with(&observed.bytes),
            "{id}: exact output prefix"
        );
        assert!(!observed.bytes.ends_with(b"DONE"), "{id}: no commit marker");
        assert_eq!(
            observed.bytes.is_empty(),
            fail == 1,
            "{id}: publication timing"
        );
        ledger.push(
            id,
            "fault-injection",
            Some(64),
            Evidence {
                bundle,
                observed: Some(&observed),
                ..Evidence::default()
            },
            "R006",
        );
    }
}

#[test]
fn bootstrap_semantic_matches_production_and_defends_its_transport() {
    let scratch = Scratch::new();
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/evolution/bootstrap");
    let scanner = Stage::build(&scratch, &directory.join("scan-tape.syl"), "source", "tape");
    let parser = Stage::build(&scratch, &directory.join("parse-tape.syl"), "tape", "tree");
    let analyzer_path = directory.join("analyze-tree.syl");
    let analyzer = Stage::build(&scratch, &analyzer_path, "bundle", "resolved");
    let observer = compile_project(
        &analyzer_path,
        &fs::read(&analyzer_path).unwrap(),
        Profile::P32,
        Edition::Evolution,
        &mut Timings::default(),
        |dependency| fs::read(directory.join(dependency)),
    )
    .unwrap_or_else(|error| panic!("analyzer P32 compilation failed: {}", error.render()));
    observer.validate().unwrap();
    let capabilities: BTreeSet<_> = (0..observer.file_capabilities().len())
        .map(|id| observer.capability_key(id))
        .collect();
    assert_eq!(
        capabilities,
        [BUNDLE.to_owned(), RESOLVED.to_owned()]
            .into_iter()
            .collect()
    );
    let analysis = Analysis {
        scratch: &scratch,
        native: &analyzer,
        observer: &observer,
    };
    let mut ledger = Ledger::new();

    let cases = source_cases();
    assert_eq!(
        cases
            .iter()
            .map(|case| &case.source)
            .collect::<BTreeSet<_>>()
            .len(),
        cases.len()
    );
    assert!(cases.iter().filter(|case| case.category == "name").count() >= 50);
    assert!(
        cases
            .iter()
            .filter(|case| case.category == "literal")
            .count()
            >= 50
    );
    assert_eq!(
        cases.iter().filter(|case| case.category == "seed").count(),
        64
    );
    for case in &cases {
        let source_name = format!("{}.syl", case.id);
        let tape_name = format!("{}.tape", case.id);
        scratch.put(&source_name, &case.source);
        let (_, tape) = scanner.execute(&scratch, &case.id, &source_name, &case.source, b"0\n");
        let (_, tree) = parser.execute(&scratch, &case.id, &tape_name, &tape, b"0\n");
        assert_eq!(&tree[..6], b"SYLA\x01\x00", "{}", case.id);
        assert_eq!(
            usize::from(u16_at(&tree, 6)),
            case.source.len(),
            "{}",
            case.id
        );
        for (target, (width, profile)) in TARGETS.into_iter().enumerate() {
            let id = format!("{}-p{width}", case.id);
            let expected = match &case.targets[target] {
                Judgment::Reject(diagnostic) => Some(diagnostic.as_str()),
                _ => None,
            };
            let bundle = pack(&case.source, &tree, width);
            let fuel = case
                .nodes
                .filter(|&nodes| nodes >= 340)
                .map(|_| CEILING_OBSERVER_FUEL);
            let (native, bytes, observed) = analysis.run(&id, &bundle, expected, fuel);
            match semantic_reference::resolved(&case.source, profile) {
                Ok(reference) => {
                    assert!(expected.is_none(), "{id}: unexpected production success");
                    assert_eq!(bytes, reference, "{id}: exact production projection");
                    check_resolved(&bytes, width, &case.source, &tree, case, target);
                }
                Err(error) => assert_eq!(
                    Some(semantic_reference::diagnostic(&error).as_str()),
                    expected,
                    "{id}: production diagnostic"
                ),
            }
            ledger.push(
                &case.id,
                case.category,
                Some(width),
                Evidence {
                    source: &case.source,
                    tape: &tape,
                    tree: &tree,
                    bundle: &bundle,
                    native: Some(&native),
                    sylr: &bytes,
                    observed: Some(&observed),
                },
                expected.unwrap_or("resolved"),
            );
            if case.id == "name-0-independent" && width == 64 {
                scratch.assert_renamable(&format!("{id}.bundle"));
                scratch.assert_renamable(&format!("{id}.resolved"));
                authority_and_faults(&analysis, &bundle, &bytes, &mut ledger);
            }
        }
        runtime_case(&scratch, case, &source_name, &mut ledger);
    }

    for (id, source, diagnostic) in lexical_cases() {
        let source_name = format!("lexical-{id}.source");
        let stage_id = format!("lexical-{id}");
        scratch.put(&source_name, source);
        let (_, tape) = scanner.execute(&scratch, &stage_id, &source_name, source, b"0\n");
        let parse_output = format!("ERROR {diagnostic}\n1\n");
        let (native, tree) = parser.execute(
            &scratch,
            &stage_id,
            &format!("{stage_id}.tape"),
            &tape,
            parse_output.as_bytes(),
        );
        assert!(
            tree.is_empty(),
            "{id}: lexical diagnostic produced AST bytes"
        );
        for (_, profile) in TARGETS {
            let error = semantic_reference::resolved(source, profile).unwrap_err();
            assert_eq!(
                semantic_reference::diagnostic(&error),
                format!("{diagnostic} 65535 65535"),
                "{id}: production lexical diagnostic"
            );
        }
        ledger.push(
            id,
            "lexical",
            None,
            Evidence {
                source,
                tape: &tape,
                native: Some(&native),
                ..Evidence::default()
            },
            diagnostic,
        );
    }

    let malformed = malformed_bundles();
    assert!(malformed.len() >= 30);
    assert_eq!(
        malformed
            .iter()
            .map(|(_, bytes)| bytes)
            .collect::<BTreeSet<_>>()
            .len(),
        malformed.len()
    );
    for (id, bundle) in malformed {
        let stage_id = format!("bad-{id}");
        let (native, bytes, observed) =
            analysis.run(&stage_id, &bundle, Some(INVALID_BUNDLE), None);
        let width = bundle
            .get(6)
            .copied()
            .filter(|width| matches!(width, 32 | 64));
        ledger.push(
            &id,
            "malformed",
            width,
            Evidence {
                bundle: &bundle,
                native: Some(&native),
                sylr: &bytes,
                observed: Some(&observed),
                ..Evidence::default()
            },
            INVALID_BUNDLE,
        );
        if id == "bad-literal-label" {
            scratch.assert_renamable(&format!("{stage_id}.bundle"));
            scratch.assert_renamable(&format!("{stage_id}.resolved"));
        }
    }
    ledger.save();
}
