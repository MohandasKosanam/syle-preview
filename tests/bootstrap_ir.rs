//! SYL-034 differential evidence for SYL-COMP-002, SYL-EXEC-001, SYL-SEC-001 and SYL-STD-005.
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
    Edition, Timings,
    bootstrap_ir_wire::decode,
    compile, compile_project,
    ir::{self, Profile, Program},
};

#[path = "support/bootstrap_ir_cases.rs"]
mod cases;
#[path = "support/observer.rs"]
mod observer;
#[path = "support/bootstrap_ir_reference.rs"]
mod reference;
#[allow(dead_code)] // Share the established source/tree bundle format.
#[path = "support/semantic_cases.rs"]
mod semantic_cases;
#[path = "support/semantic_reference.rs"]
mod semantic_reference;

use cases::{Expectation, addition_source, binding_source, source_cases};
use observer::{
    ByteFile, ByteFiles, observe_resources, observe_resources_with_files_bounded,
    resources::Resources,
};

const TARGETS: [(u8, Profile); 2] = [(32, Profile::P32), (64, Profile::P64)];
const SUCCESS: &[u8] = b"0\n";
const INVALID: &[u8] = b"ERROR B106 0 0 65535 65535\n1\n";
const RESOLVED: &str = "entry::resolved";
const IR: &str = "entry::ir";

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = env::temp_dir().join(format!("syle ir {} {stamp}", std::process::id()));
        fs::create_dir(&path).unwrap();
        Self(path)
    }

    fn put(&self, name: &str, bytes: &[u8]) {
        fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(self.0.join(name))
            .unwrap()
            .write_all(bytes)
            .unwrap();
    }

    fn read(&self, name: &str) -> Vec<u8> {
        fs::read(self.0.join(name)).unwrap()
    }

    fn cli(&self) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_syle"));
        command.current_dir(&self.0).env_remove("SYLE_TIMINGS");
        command
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn assertion(output: &Output, status: i32, stdout: &[u8], stderr: &[u8], label: &str) {
    assert_eq!(output.status.code(), Some(status), "{label}: {output:?}");
    assert_eq!(output.stdout, stdout, "{label}: {output:?}");
    assert_eq!(output.stderr, stderr, "{label}: {output:?}");
}

struct Stage<'a> {
    scratch: &'a Scratch,
    executable: PathBuf,
    input: &'static str,
    output: &'static str,
}

impl<'a> Stage<'a> {
    fn build(
        scratch: &'a Scratch,
        source: &Path,
        input: &'static str,
        output: &'static str,
    ) -> Self {
        let executable = scratch
            .0
            .join(source.file_stem().unwrap())
            .with_extension("exe");
        let built = scratch
            .cli()
            .args(["build", "--edition", "evolution"])
            .arg(source)
            .arg("-o")
            .arg(&executable)
            .output()
            .unwrap();
        assertion(&built, 0, b"", b"", &source.display().to_string());
        Self {
            scratch,
            executable,
            input,
            output,
        }
    }

    fn run(&self, grants: &[&str]) -> Output {
        self.scratch
            .cli()
            .arg("run")
            .arg(&self.executable)
            .args(grants)
            .output()
            .unwrap()
    }

    fn execute(
        &self,
        id: &str,
        input_file: &str,
        input: &[u8],
        stdout: &[u8],
    ) -> (Output, Vec<u8>) {
        let output_file = format!("{id}.{}", self.output);
        assert_eq!(
            self.scratch.read(input_file),
            input,
            "{id} input before {}",
            self.output
        );
        let native = self.run(&[
            "--input",
            &format!("entry::{}={input_file}", self.input),
            "--output",
            &format!("entry::{}={output_file}", self.output),
        ]);
        assertion(&native, 0, stdout, b"", &format!("{id}/{}", self.output));
        assert_eq!(
            self.scratch.read(input_file),
            input,
            "{id} input after {}",
            self.output
        );
        (native, self.scratch.read(&output_file))
    }
}

struct Lowerer<'a> {
    native: Stage<'a>,
    p32: Program,
}

#[derive(Debug, PartialEq, Eq)]
struct Observation {
    result: String,
    display: Vec<u8>,
}

impl Lowerer<'_> {
    fn execute(
        &self,
        id: &str,
        resolved_file: &str,
        sylr: &[u8],
        stdout: &[u8],
    ) -> (Output, Vec<u8>, Observation) {
        let (native, syli) = self.native.execute(id, resolved_file, sylr, stdout);
        let (observed, bytes) = self.observe(Some(sylr), true);
        let (result, display) = if stdout == SUCCESS {
            ("0", &b""[..])
        } else {
            ("1", stdout.strip_suffix(b"1\n").unwrap())
        };
        assert_eq!(observed.result, result, "{id}: P32 lowerer yield");
        assert_eq!(observed.display, display, "{id}: P32 lowerer display");
        assert_eq!(bytes, syli, "{id}: P32 lowerer bytes versus native P64");
        (native, syli, observed)
    }

    fn observe(&self, input: Option<&[u8]>, grant_output: bool) -> (Observation, Vec<u8>) {
        let mut files = ByteFiles::new();
        if let Some(input) = input {
            files.insert(RESOLVED.into(), ByteFile::Input(input.to_vec()));
        }
        if grant_output {
            files.insert(IR.into(), ByteFile::Output(Vec::new()));
        }
        let mut heap = Resources::default();
        let mut display = Vec::new();
        let result = observe_resources_with_files_bounded(
            &self.p32,
            &mut &[][..],
            &mut display,
            &mut heap,
            &mut files,
            8_000_000,
        );
        let bytes = match files.remove(IR) {
            Some(ByteFile::Output(bytes)) if grant_output => bytes,
            None if !grant_output => Vec::new(),
            _ => panic!("observer output capability changed"),
        };
        let balance = |kinds: &[char]| {
            heap.events
                .iter()
                .filter(|(kind, _)| kinds.contains(kind))
                .count()
        };
        assert_eq!(
            balance(&['A']),
            balance(&['F']),
            "{result}: allocation balance"
        );
        assert_eq!(
            balance(&['B', 'X', 'Y', 'L', 'P', 'Q']),
            balance(&['E']),
            "{result}: loan balance"
        );
        (Observation { result, display }, bytes)
    }
}

fn observe(program: &Program) -> Observation {
    let mut display = Vec::new();
    let mut heap = Resources::default();
    let result = observe_resources(program, &mut &[][..], &mut display, &mut heap);
    assert!(display.is_empty());
    assert!(heap.events.is_empty());
    Observation { result, display }
}

fn check_program(id: &str, source: &[u8], profile: Profile, syli: &[u8]) -> Observation {
    let expected = reference::export(source, profile)
        .unwrap_or_else(|e| panic!("{id}: {}", semantic_reference::diagnostic(&e)));
    assert_eq!(syli, expected, "{id}: exact production IR projection");
    let decoded = decode(syli).unwrap_or_else(|error| panic!("{id}: {error}"));
    let production = compile(source, profile, &mut Timings::default()).unwrap();
    assert_eq!(decoded.profile(), profile, "{id}: decoded profile");
    assert_eq!(
        decoded.instructions(),
        production.instructions(),
        "{id}: decoded instructions"
    );
    assert_eq!(
        decoded.origins(),
        production.origins(),
        "{id}: decoded origins"
    );
    assert!(decoded.file_capabilities().is_empty() && decoded.functions().is_empty());
    let observation = observe(&decoded);
    assert_eq!(
        observation,
        observe(&production),
        "{id}: decoded execution versus production"
    );
    observation
}

fn hex(bytes: &[u8]) -> String {
    if bytes.is_empty() {
        return "-".into();
    }
    let mut result = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        write!(result, "{byte:02x}").unwrap();
    }
    result
}

#[derive(Default)]
struct Evidence<'a> {
    source: &'a [u8],
    sylr: &'a [u8],
    syli: &'a [u8],
    native: [Option<&'a Output>; 4],
    p32_lower: Option<&'a Observation>,
    observation: Option<&'a Observation>,
}

struct Ledger(Option<(PathBuf, String)>);

impl Ledger {
    fn new() -> Self {
        Self(env::var_os("SYLE_BOOTSTRAP_IR_RESULTS").map(|path| (PathBuf::from(path), concat!(
            "id\tcategory\ttarget\tsource_hex\tsylr_hex\tsyli_hex\t",
            "scan_status\tscan_stdout_hex\tscan_stderr_hex\tparse_status\tparse_stdout_hex\tparse_stderr_hex\t",
            "analyze_status\tanalyze_stdout_hex\tanalyze_stderr_hex\tlower_status\tlower_stdout_hex\tlower_stderr_hex\t",
            "p32_lower_yield\tp32_lower_display_hex\tobserved_yield\tobserved_display_hex\texpected\n",
        ).into())))
    }

    fn push(
        &mut self,
        id: &str,
        category: &str,
        target: &str,
        evidence: Evidence<'_>,
        expected: &str,
    ) {
        let Some((_, raw)) = &mut self.0 else { return };
        write!(
            raw,
            "{id}\t{category}\t{target}\t{}\t{}\t{}",
            hex(evidence.source),
            hex(evidence.sylr),
            hex(evidence.syli)
        )
        .unwrap();
        for stage in evidence.native {
            if let Some(native) = stage {
                write!(
                    raw,
                    "\t{}\t{}\t{}",
                    native.status.code().unwrap(),
                    hex(&native.stdout),
                    hex(&native.stderr)
                )
                .unwrap();
            } else {
                raw.push_str("\t-\t-\t-");
            }
        }
        for stage in [evidence.p32_lower, evidence.observation] {
            if let Some(observation) = stage {
                write!(
                    raw,
                    "\t{}\t{}",
                    observation.result,
                    hex(&observation.display)
                )
                .unwrap();
            } else {
                raw.push_str("\t-\t-");
            }
        }
        writeln!(raw, "\t{expected}").unwrap();
    }

    fn save(self) {
        if let Some((path, raw)) = self.0 {
            fs::write(path, raw).unwrap();
        }
    }
}

fn put_word(bytes: &mut [u8], start: usize, word: u16) {
    bytes[start..start + 2].copy_from_slice(&word.to_le_bytes());
}

fn word_at(bytes: &[u8], start: usize) -> usize {
    usize::from(u16::from_le_bytes(
        bytes[start..start + 2].try_into().unwrap(),
    ))
}

fn patched(bytes: &[u8], offset: usize, replacement: &[u8]) -> Vec<u8> {
    let mut changed = bytes.to_vec();
    changed[offset..offset + replacement.len()].copy_from_slice(replacement);
    assert_ne!(changed, bytes);
    changed
}

fn malformed_resolved(valid: &[u8], syli: &[u8]) -> Vec<(&'static str, Vec<u8>)> {
    let record = |index: usize| 12 + word_at(valid, 8) + 20 * index;
    assert_eq!(word_at(valid, 10), 8);
    let mut cases = vec![
        ("wrong-protocol", syli.to_vec()),
        ("empty", Vec::new()),
        ("truncated-header", valid[..11].to_vec()),
        ("truncated-record", valid[..record(7) + 19].to_vec()),
        ("partial-marker", valid[..valid.len() - 1].to_vec()),
        ("trailing-byte", [valid, &[0]].concat()),
    ];
    for (id, offset, byte) in [
        ("version", 4, 2),
        ("profile", 5, 1),
        ("target", 6, 16),
        ("success-flag", 7, 0),
        ("unknown-opcode", record(0), 7),
        ("result-type", record(0) + 1, 0),
        ("literal-operand", record(0) + 6, 2),
        ("literal-binding", record(0) + 10, 0),
        ("literal-payload", record(0) + 12, 1),
        ("outer-sign-extension", record(0) + 16, 0),
        ("wrong-bind", record(1) + 10, 1),
        ("forward-read", record(2) + 10, 1),
        ("read-nonzero-payload", record(2) + 19, 1),
        ("wrong-div-left", record(5) + 6, 5),
        ("wrong-div-right", record(5) + 8, 4),
        ("wrong-add-left", record(6) + 6, 1),
        ("nonzero-operator-payload", record(6) + 12, 1),
        ("yield-not-root", record(7) + 6, 5),
        ("yield-extra-operand", record(7) + 8, 1),
        ("yield-not-final", record(1), 6),
        ("missing-yield", record(7), 5),
        (
            "changed-source-literal",
            12 + word_at(valid, record(0) + 2) + 1,
            b'2',
        ),
        ("wrong-marker", valid.len() - 1, b'X'),
    ] {
        cases.push((id, patched(valid, offset, &[byte])));
    }
    for (id, offset, word) in [
        ("source-less", 8, 0),
        ("count-small", 10, 1),
        ("count-length-mismatch", 10, 7),
        ("span-outside-source", record(7) + 4, 2049),
    ] {
        let mut changed = valid.to_vec();
        put_word(&mut changed, offset, word);
        cases.push((id, changed));
    }
    cases
}

fn malformed_ir(valid: &[u8], sylr: &[u8]) -> Vec<(&'static str, Vec<u8>)> {
    let record = |index: usize| 12 + 18 * index;
    let mut cases = vec![
        ("wrong-protocol", sylr.to_vec()),
        ("empty", Vec::new()),
        ("truncated-header", valid[..11].to_vec()),
        ("truncated-record", valid[..record(7) + 17].to_vec()),
        ("partial-marker", valid[..valid.len() - 1].to_vec()),
        ("trailing-byte", [valid, &[0]].concat()),
    ];
    for (id, offset, bytes) in [
        ("version", 4, &[2][..]),
        ("reserved", 5, &[1]),
        ("target", 6, &[16]),
        ("success-flag", 7, &[0]),
        ("source-less", 8, &[0, 0]),
        ("count-small", 10, &[1, 0]),
        ("count-length-mismatch", 10, &[7, 0]),
        ("unknown-opcode", record(0), &[7]),
        ("result-type", record(0) + 1, &[0]),
        ("literal-operand", record(0) + 6, &[2]),
        ("sign-extension", record(0) + 14, &[0]),
        ("wrong-bind", record(1) + 10, &[1]),
        ("bind-reserved-payload", record(1) + 12, &[1]),
        ("forward-read", record(2) + 10, &[1]),
        ("read-reserved-payload", record(2) + 17, &[1]),
        ("wrong-div-left", record(5) + 6, &[5]),
        ("wrong-div-right", record(5) + 8, &[4]),
        ("wrong-add-left", record(6) + 6, &[1]),
        ("nonzero-operator-payload", record(6) + 10, &[1]),
        ("yield-not-root", record(7) + 6, &[5]),
        ("yield-extra-operand", record(7) + 8, &[1]),
        ("yield-typed-result", record(7) + 1, &[1]),
        ("yield-nonzero-payload", record(7) + 10, &[1]),
        ("yield-not-final", record(1), &[6]),
        ("missing-yield", record(7), &[5]),
        ("span-outside-source", record(7) + 4, &[1, 8]),
        ("wrong-marker", valid.len() - 1, b"X"),
    ] {
        cases.push((id, patched(valid, offset, bytes)));
    }
    cases
}

fn check_rejections(
    lowerer: &Lowerer<'_>,
    ledger: &mut Ledger,
    source: &[u8],
    sylr: &[u8],
    syli: &[u8],
) {
    for (id, malformed) in malformed_resolved(sylr, syli) {
        let id = format!("bad-sylr-{id}");
        let file = format!("{id}.resolved");
        lowerer.native.scratch.put(&file, &malformed);
        let (native, bytes, observed) = lowerer.execute(&id, &file, &malformed, INVALID);
        assert!(
            bytes.is_empty(),
            "{id}: published bytes on application rejection"
        );
        ledger.push(
            &id,
            "lower-rejection",
            "p32",
            Evidence {
                source,
                sylr: &malformed,
                syli: &bytes,
                native: [None, None, None, Some(&native)],
                p32_lower: Some(&observed),
                ..Evidence::default()
            },
            "B106 0 0 65535 65535",
        );
    }
    for (id, malformed) in malformed_ir(syli, sylr) {
        let id = format!("bad-syli-{id}");
        assert!(
            decode(&malformed).is_err(),
            "{id}: decoder accepted malformed input"
        );
        ledger.push(
            &id,
            "decode-rejection",
            "p32",
            Evidence {
                source,
                syli: &malformed,
                ..Evidence::default()
            },
            "invalid SYLI",
        );
    }
}

fn check_wire_limits(lowerer: &Lowerer<'_>, ledger: &mut Ledger) {
    // The bootstrap scanner allows 510 source-produced nodes. Projecting the
    // larger production tree tests the separate 512-record transport ceiling.
    let max_source = addition_source(2048, 256);
    for (width, profile) in TARGETS {
        let target = format!("p{width}");
        let id = format!("wire-max-{target}");
        let file = format!("{id}.resolved");
        let source = max_source.as_bytes();
        let sylr = semantic_reference::resolved(source, profile).unwrap();
        assert_eq!(sylr.len(), 12_304);
        assert_eq!(word_at(&sylr, 8), 2048);
        assert_eq!(word_at(&sylr, 10), 512);
        lowerer.native.scratch.put(&file, &sylr);
        let (native, syli, observed) = lowerer.execute(&id, &file, &sylr, SUCCESS);
        assert_eq!(syli.len(), 9232);
        let observation = check_program(&id, source, profile, &syli);
        assert_eq!(observation.result, "256", "{id}");
        ledger.push(
            "wire-max",
            "wire-limit",
            &target,
            Evidence {
                source,
                sylr: &sylr,
                syli: &syli,
                native: [None, None, None, Some(&native)],
                p32_lower: Some(&observed),
                observation: Some(&observation),
            },
            "256",
        );
    }

    for (id, source, field, limit) in [
        ("source-2049", addition_source(2049, 1), 8, 2049),
        ("nodes-514", addition_source(2048, 257), 10, 514),
        ("bindings-170", binding_source(170), 10, 342),
    ] {
        let source = source.as_bytes();
        let file = format!("{id}.resolved");
        let sylr = semantic_reference::resolved(source, Profile::P64).unwrap();
        assert_eq!(word_at(&sylr, field), limit);
        lowerer.native.scratch.put(&file, &sylr);
        let (native, bytes, observed) = lowerer.execute(id, &file, &sylr, INVALID);
        assert!(
            bytes.is_empty(),
            "{id}: published bytes beyond a resource limit"
        );
        ledger.push(
            id,
            "lower-limit-rejection",
            "p64",
            Evidence {
                source,
                sylr: &sylr,
                syli: &bytes,
                native: [None, None, None, Some(&native)],
                p32_lower: Some(&observed),
                ..Evidence::default()
            },
            "B106 0 0 65535 65535",
        );
        let syli = reference::export(source, Profile::P64).unwrap();
        assert!(
            decode(&syli).is_err(),
            "{id}: decoder accepted a frame beyond a resource limit"
        );
        ledger.push(
            id,
            "decode-limit-rejection",
            "p64",
            Evidence {
                source,
                syli: &syli,
                ..Evidence::default()
            },
            "invalid SYLI",
        );
    }
}

fn check_grants(lowerer: &Lowerer<'_>, ledger: &mut Ledger, file: &str, sylr: &[u8]) {
    let input = format!("{RESOLVED}={file}");
    let output = format!("{IR}=denied.ir");
    for (id, grants, input, output) in [
        (
            "missing-input",
            &["--output", output.as_str()][..],
            None,
            true,
        ),
        (
            "missing-output",
            &["--input", input.as_str()][..],
            Some(sylr),
            false,
        ),
    ] {
        let native = lowerer.native.run(grants);
        assertion(&native, 1, b"", b"R009\n", id);
        if output {
            assert!(lowerer.native.scratch.read("denied.ir").is_empty(), "{id}");
        }
        let (observed, bytes) = lowerer.observe(input, output);
        assert_eq!(observed.result, "R009", "{id}");
        assert!(observed.display.is_empty() && bytes.is_empty(), "{id}");
        assert_eq!(
            lowerer.native.scratch.read(file),
            sylr,
            "{id}: resolved input changed"
        );
        ledger.push(
            id,
            "authority",
            "p32",
            Evidence {
                sylr: input.unwrap_or_default(),
                native: [None, None, None, Some(&native)],
                p32_lower: Some(&observed),
                ..Evidence::default()
            },
            "R009",
        );
    }
}

#[test]
fn bootstrap_ir_matches_production_and_rejects_invalid_frames() {
    let scratch = Scratch::new();
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/evolution/bootstrap");
    let scanner = Stage::build(&scratch, &directory.join("scan-tape.syl"), "source", "tape");
    let parser = Stage::build(&scratch, &directory.join("parse-tape.syl"), "tape", "tree");
    let analyzer = Stage::build(
        &scratch,
        &directory.join("analyze-tree.syl"),
        "bundle",
        "resolved",
    );
    let lowerer_path = directory.join("lower-ir.syl");
    let lowerer = Lowerer {
        native: Stage::build(&scratch, &lowerer_path, "resolved", "ir"),
        p32: compile_project(
            &lowerer_path,
            &fs::read(&lowerer_path).unwrap(),
            Profile::P32,
            Edition::Evolution,
            &mut Timings::default(),
            |path| fs::read(directory.join(path)),
        )
        .unwrap_or_else(|e| panic!("P32 lowerer: {}", e.render())),
    };
    lowerer.p32.validate().unwrap();
    let keys: BTreeSet<_> = (0..lowerer.p32.file_capabilities().len())
        .map(|id| lowerer.p32.capability_key(id))
        .collect();
    assert_eq!(keys, BTreeSet::from([RESOLVED.to_owned(), IR.to_owned()]));
    let mut ledger = Ledger::new();
    let cases = source_cases();
    assert_eq!(
        cases.iter().filter(|case| case.category == "seed").count(),
        64
    );
    assert_eq!(
        cases
            .iter()
            .map(|case| &case.source)
            .collect::<BTreeSet<_>>()
            .len(),
        cases.len()
    );

    for case in cases {
        let source = case.source.as_bytes();
        let source_file = format!("{}.syl", case.id);
        scratch.put(&source_file, source);
        let (scan, tape) = scanner.execute(&case.id, &source_file, source, SUCCESS);
        let (parse, tree) = parser.execute(&case.id, &format!("{}.tape", case.id), &tape, SUCCESS);

        for (target_index, (width, profile)) in TARGETS.into_iter().enumerate() {
            let target = format!("p{width}");
            let id = format!("{}-{target}", case.id);
            let bundle = semantic_cases::pack(source, &tree, width);
            let bundle_file = format!("{id}.bundle");
            scratch.put(&bundle_file, &bundle);
            let reference = semantic_reference::resolved(source, profile);
            let expect = case.expect[target_index];
            if matches!(expect, Expectation::RangeError) {
                let error = reference.unwrap_err();
                assert_eq!(error.code, "G008", "{id}");
                assert!(reference::export(source, profile).is_err());
                let diagnostic = semantic_reference::diagnostic(&error);
                let stdout = format!("ERROR {diagnostic}\n1\n");
                let (analyze, resolved) =
                    analyzer.execute(&id, &bundle_file, &bundle, stdout.as_bytes());
                assert!(
                    resolved.is_empty(),
                    "{id}: analyzer published bytes after a static range error"
                );
                ledger.push(
                    &case.id,
                    case.category,
                    &target,
                    Evidence {
                        source,
                        native: [Some(&scan), Some(&parse), Some(&analyze), None],
                        ..Evidence::default()
                    },
                    &diagnostic,
                );
                continue;
            }
            let (analyze, sylr) = analyzer.execute(&id, &bundle_file, &bundle, SUCCESS);
            let resolved_reference = reference
                .unwrap_or_else(|e| panic!("{id}: {}", semantic_reference::diagnostic(&e)));
            assert_eq!(
                sylr, resolved_reference,
                "{id}: analyzer versus production SYLR"
            );
            if case.id == "source-2048-nodes-510" {
                assert_eq!((word_at(&sylr, 8), word_at(&sylr, 10)), (2048, 510), "{id}");
            }
            let resolved_file = format!("{id}.resolved");
            let (lower, syli, observed) = lowerer.execute(&id, &resolved_file, &sylr, SUCCESS);
            let observation = check_program(&id, source, profile, &syli);
            if let Expectation::Observe(expected) = expect {
                assert_eq!(
                    observation.result, expected,
                    "{id}: specified runtime observation"
                );
            }
            ledger.push(
                &case.id,
                case.category,
                &target,
                Evidence {
                    source,
                    sylr: &sylr,
                    syli: &syli,
                    native: [Some(&scan), Some(&parse), Some(&analyze), Some(&lower)],
                    p32_lower: Some(&observed),
                    observation: Some(&observation),
                },
                &observation.result,
            );
            if case.id == "protocol-base" && profile == Profile::P32 {
                check_rejections(&lowerer, &mut ledger, source, &sylr, &syli);
                check_grants(&lowerer, &mut ledger, &resolved_file, &sylr);
            }
        }
        assert_eq!(
            scratch.read(&source_file),
            source,
            "{}: captured source changed",
            case.id
        );
    }
    check_wire_limits(&lowerer, &mut ledger);
    ledger.save();
}
