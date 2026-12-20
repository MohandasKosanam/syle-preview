//! SYL-036 evidence for SYL-COMP-002, SYL-MEM-002, SYL-EXEC-001, SYL-SEC-001 and SYL-STD-005.
#![cfg(windows)]

use std::{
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
    bootstrap_scanner_wire::{decode, decode_nominal_for_observation, decode_wide_for_observation},
    compile_edition,
    ir::{self, Instruction, Origin, Profile, Program},
};

#[path = "support/bootstrap_cases.rs"]
mod bootstrap_cases;
#[path = "support/observer.rs"]
mod observer;
use observer::{ByteFile, ByteFiles, observe_resources_with_files, resources::Resources};

const ORIGINAL_SHA256: &str = "cc8b32aac5841eb3b5bf359bee1e644602c3b0b29b904bd2452b681e381b42b5";
const SUCCESS: &[u8] = b"0\n";
const MALFORMED: &[u8] = b"ERROR B109 0 0 65535 65535\n1\n";
const TAPE_KEY: &str = "entry::tape";

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = env::temp_dir().canonicalize().unwrap();
        Self::create(root.join(format!("syle scanner {} {stamp}", std::process::id())))
    }

    fn create(path: PathBuf) -> Self {
        fs::create_dir(&path).unwrap();
        Self(path)
    }

    fn child(&self, name: &str) -> Self {
        Self::create(self.0.join(name))
    }

    fn capture(&self, name: &str, bytes: Vec<u8>) -> Artifact {
        fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(self.0.join(name))
            .unwrap()
            .write_all(&bytes)
            .unwrap();
        Artifact {
            name: name.into(),
            bytes,
        }
    }

    fn read(&self, name: &str) -> Vec<u8> {
        fs::read(self.0.join(name)).unwrap()
    }

    fn cli(&self) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_syle"));
        command.current_dir(&self.0).env_remove("SYLE_TIMINGS");
        command
    }

    fn build(&self, source: &Path, executable: &Path) {
        let compiled = self
            .cli()
            .args(["build", "--edition", "evolution"])
            .arg(source)
            .arg("-o")
            .arg(executable)
            .output()
            .unwrap();
        assert_channels(&source.display().to_string(), &compiled, 0, b"", b"");
    }

    fn sha256(&self, name: &str) -> String {
        let output = Command::new("certutil.exe")
            .current_dir(&self.0)
            .args(["-hashfile", name, "SHA256"])
            .output()
            .unwrap();
        assert!(output.status.success(), "{name}: {output:?}");
        String::from_utf8_lossy(&output.stdout)
            .lines()
            .map(|line| line.replace(' ', "").to_ascii_lowercase())
            .find(|line| is_digest(line))
            .unwrap_or_else(|| panic!("{name}: missing SHA-256 in {output:?}"))
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

struct Artifact {
    name: String,
    bytes: Vec<u8>,
}

struct Stage<'a> {
    scratch: &'a Scratch,
    executable: PathBuf,
    name: &'static str,
    output: &'static str,
}

impl<'a> Stage<'a> {
    fn build(scratch: &'a Scratch, root: &Path, name: &'static str, output: &'static str) -> Self {
        let executable = scratch.0.join(format!("{name}.exe"));
        let source = root.join(format!("{name}.syl"));
        scratch.build(&source, &executable);
        Self {
            scratch,
            executable,
            name,
            output,
        }
    }

    fn run(
        &self,
        id: &str,
        inputs: &[(&str, &Artifact)],
        stdout: &[u8],
        ledger: &mut Ledger,
    ) -> Artifact {
        let label = format!("{id}/{}", self.name);
        let name = format!("{id}.{}", self.output);
        assert!(!self.scratch.0.join(&name).exists(), "{label}");
        let mut command = self.scratch.cli();
        command.arg("run").arg(&self.executable);
        for (capability, input) in inputs {
            assert_eq!(self.scratch.read(&input.name), input.bytes, "{label}");
            command.args(["--input", &format!("entry::{capability}={}", input.name)]);
        }
        let output = command
            .args(["--output", &format!("entry::{}={name}", self.output)])
            .output()
            .unwrap();
        assert_channels(&label, &output, 0, stdout, b"");
        for (_, input) in inputs {
            assert_eq!(self.scratch.read(&input.name), input.bytes, "{label}");
        }
        let bytes = self.scratch.read(&name);
        assert_eq!(bytes.is_empty(), stdout != SUCCESS, "{label}: artifact");
        ledger.record(id, self.name, 0, &output.stdout, &output.stderr, &bytes);
        Artifact { name, bytes }
    }
}

fn assert_channels(label: &str, output: &Output, status: i32, stdout: &[u8], stderr: &[u8]) {
    assert_eq!(output.status.code(), Some(status), "{label}: {output:?}");
    assert_eq!(output.stdout, stdout, "{label}: {output:?}");
    assert_eq!(output.stderr, stderr, "{label}: {output:?}");
}

fn word(bytes: &[u8], offset: usize) -> usize {
    usize::from(u16::from_le_bytes(
        bytes[offset..offset + 2].try_into().unwrap(),
    ))
}

fn check_frame(
    artifact: &Artifact,
    magic: &[u8; 4],
    width: u8,
    source_len: usize,
    row_len: usize,
) -> usize {
    let Artifact { name, bytes } = artifact;
    assert!(bytes.len() >= 16, "{name}");
    assert_eq!(&bytes[..4], magic, "{name}: magic");
    assert_eq!(
        &bytes[4..8],
        &[2, 2, width, 1],
        "{name}: version/profile/target/status"
    );
    assert_eq!(word(bytes, 8), source_len, "{name}: source length");
    assert!(bytes.ends_with(b"DONE"), "{name}: trailer");
    let count = word(bytes, 10);
    if magic == b"SYEI" {
        assert!(bytes.len() >= 20 + row_len * count, "{name}: metadata");
    } else {
        assert_eq!(bytes.len(), 16 + row_len * count, "{name}: frame length");
    }
    count
}

fn compare_code(
    label: &str,
    actual: (&[Instruction], &[Origin]),
    expected: (&[Instruction], &[Origin]),
) {
    assert_eq!(
        actual.0.len(),
        expected.0.len(),
        "{label}: instruction count"
    );
    assert_eq!(actual.1.len(), expected.1.len(), "{label}: origin count");
    for (index, (actual, expected)) in actual.0.iter().zip(expected.0).enumerate() {
        assert_eq!(actual, expected, "{label}: instruction {index}");
    }
    for (index, (actual, expected)) in actual.1.iter().zip(expected.1).enumerate() {
        assert_eq!(actual, expected, "{label}: origin {index}");
    }
}

fn compare_program(id: &str, source: &[u8], actual: &Program, expected: &Program) {
    assert_eq!(actual.profile(), expected.profile(), "{id}: target profile");
    compare_code(
        &format!("{id}/entry"),
        (actual.instructions(), actual.origins()),
        (expected.instructions(), expected.origins()),
    );
    assert_eq!(
        actual.signatures(),
        expected.signatures(),
        "{id}: signatures"
    );
    assert_eq!(
        actual.functions().len(),
        expected.functions().len(),
        "{id}: functions"
    );
    for (actual, expected) in actual.functions().iter().zip(expected.functions()) {
        assert_eq!(actual.name, expected.name, "{id}: function name");
        let name = std::str::from_utf8(&source[expected.name.start..expected.name.end]).unwrap();
        let label = format!("{id}/{name}");
        assert_eq!(
            actual.parameters, expected.parameters,
            "{label}: parameters"
        );
        assert_eq!(actual.module, expected.module, "{label}: module");
        assert_eq!(actual.exported, expected.exported, "{label}: export");
        assert_eq!(
            actual.specialization, expected.specialization,
            "{label}: specialization"
        );
        assert_eq!(actual.external, expected.external, "{label}: external");
        compare_code(
            &label,
            (&actual.code, &actual.origins),
            (&expected.code, &expected.origins),
        );
    }
    assert_eq!(
        actual.records().len(),
        expected.records().len(),
        "{id}: records"
    );
    for (actual, expected) in actual.records().iter().zip(expected.records()) {
        assert_eq!(actual.name, expected.name, "{id}: record name");
        assert_eq!(actual.fields, expected.fields, "{id}: record fields");
    }
    assert_eq!(actual.literals(), expected.literals(), "{id}: literals");
    assert_eq!(
        actual.file_capabilities(),
        expected.file_capabilities(),
        "{id}: capabilities"
    );
    assert_eq!(actual.modules().len(), 1, "{id}: module count");
    let (actual, expected) = (&actual.modules()[0], &expected.modules()[0]);
    assert!(
        actual.imports.is_empty() && expected.imports.is_empty(),
        "{id}"
    );
    assert_eq!(
        actual.source_len,
        source.len(),
        "{id}: module source length"
    );
    assert_eq!(
        actual.functions, expected.functions,
        "{id}: module functions"
    );
    assert_eq!(actual.records, expected.records, "{id}: module records");
    assert_eq!(actual.literals, expected.literals, "{id}: module literals");
    assert_eq!(
        actual.file_capabilities, expected.file_capabilities,
        "{id}: module capabilities"
    );
}

#[derive(Debug, PartialEq, Eq)]
struct Observation {
    status: i32,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
    tape: Vec<u8>,
}

fn observe(
    program: &Program,
    input_key: &str,
    source: Option<&[u8]>,
    tape_granted: bool,
) -> Observation {
    observe_ports(program, input_key, source, tape_granted.then_some(TAPE_KEY)).0
}

fn observe_ports(
    program: &Program,
    input_key: &str,
    source: Option<&[u8]>,
    output_key: Option<&str>,
) -> (Observation, Vec<(char, i128)>) {
    let mut files = ByteFiles::new();
    if let Some(source) = source {
        files.insert(input_key.into(), ByteFile::Input(source.to_vec()));
    }
    if let Some(key) = output_key {
        files.insert(key.into(), ByteFile::Output(Vec::new()));
    }
    let mut stdout = Vec::new();
    let mut resources = Resources::default();
    let result = observe_resources_with_files(
        program,
        &mut &[][..],
        &mut stdout,
        &mut resources,
        &mut files,
    );
    let mut result = result.into_bytes();
    result.push(b'\n');
    let (status, stderr) = if result.starts_with(b"R") {
        (1, result)
    } else {
        stdout.extend(result);
        (0, Vec::new())
    };
    let tape = match output_key.and_then(|key| files.remove(key)) {
        Some(ByteFile::Output(bytes)) => bytes,
        None => Vec::new(),
        _ => unreachable!(),
    };
    (
        Observation {
            status,
            stdout,
            stderr,
            tape,
        },
        resources.events,
    )
}

fn historical_tape(source: &[u8], tokens: &[(u8, u16, u16)]) -> Vec<u8> {
    let source_len = u16::try_from(source.len()).unwrap();
    let mut tape = b"SYLT\x01\x00".to_vec();
    tape.extend(source_len.to_le_bytes());
    for &(kind, start, end) in tokens.iter().chain(&[(0, source_len, source_len)]) {
        tape.push(kind);
        tape.extend(start.to_le_bytes());
        tape.extend(end.to_le_bytes());
    }
    tape
}

fn historical_bundle(source: &[u8], tree: &[u8], width: u8) -> Vec<u8> {
    let mut header = vec![b'S', b'Y', b'L', b'S', 1, 0, width, 0];
    for size in [source.len(), tree.len()] {
        header.extend(u16::try_from(size).unwrap().to_le_bytes());
    }
    let (low, high) = header
        .iter()
        .chain(source)
        .chain(tree)
        .fold((0u32, 0u32), |(a, b), byte| {
            let a = (a + u32::from(*byte)) % 65_521;
            (a, (b + a) % 65_521)
        });
    header.extend((low as u16).to_le_bytes());
    header.extend((high as u16).to_le_bytes());
    [header.as_slice(), source, tree].concat()
}

fn is_digest(text: &str) -> bool {
    text.len() == 64
        && text
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

fn check_observations(id: &str, actual: &Program, expected: &Program, ledger: &mut Ledger) {
    let fixtures = bootstrap_cases::cases();
    let find = |name| fixtures.iter().find(|case| case.id == name).unwrap();
    let input = &find("integer").source;
    assert!(
        matches!(&find("integer").expectation, bootstrap_cases::Expectation::ExactTree(bytes) if !bytes.is_empty())
    );
    let mut check = |name: &str,
                     source: Option<&[u8]>,
                     tape_granted,
                     status,
                     stdout: &[u8],
                     stderr: &[u8],
                     tape| {
        let label = format!("{id}/{name}");
        let expected_channels = Observation {
            status,
            stdout: stdout.into(),
            stderr: stderr.into(),
            tape,
        };
        let observation = observe(actual, "entry::source", source, tape_granted);
        assert_eq!(
            observation,
            observe(expected, "entry::source", source, tape_granted),
            "{label}: production observer"
        );
        assert_eq!(
            observation, expected_channels,
            "{label}: historical scanner contract"
        );
        ledger.record(
            &label,
            "observer",
            observation.status,
            &observation.stdout,
            &observation.stderr,
            &observation.tape,
        );
    };
    check(
        "empty",
        Some(b""),
        true,
        0,
        SUCCESS,
        b"",
        historical_tape(b"", &[]),
    );
    check(
        "integer",
        Some(input),
        true,
        0,
        SUCCESS,
        b"",
        historical_tape(input, &[(6, 0, 5), (2, 6, 8), (7, 8, 9)]),
    );
    for (name, code, kind) in [
        ("lexical-precedence", "G006", 240),
        ("utf8-four", "G007", 241),
        ("integer-suffix", "G008", 242),
    ] {
        let fixture = find(name);
        let bootstrap_cases::Expectation::Diagnostic(actual_code, start, end) = fixture.expectation
        else {
            panic!("{name}: missing historical diagnostic");
        };
        assert_eq!(actual_code, code, "{name}: historical diagnostic");
        let mut tokens = vec![(6, 0, 5)];
        if kind == 240 {
            tokens.push((8, 6, 7));
        } else if kind == 241 {
            tokens.push((2, 6, 7));
        }
        tokens.push((kind, start.try_into().unwrap(), end.try_into().unwrap()));
        check(
            name,
            Some(&fixture.source),
            true,
            0,
            SUCCESS,
            b"",
            historical_tape(&fixture.source, &tokens),
        );
    }

    let mut ceiling = vec![b' '; 2048];
    ceiling[63..65].copy_from_slice(b"\r\n");
    ceiling[2041..].copy_from_slice(b"Yield 7");
    check(
        "source-ceiling-split-crlf",
        Some(&ceiling),
        true,
        0,
        SUCCESS,
        b"",
        historical_tape(&ceiling, &[(6, 2041, 2046), (2, 2047, 2048)]),
    );

    let mut oversized = vec![b' '; 2049];
    oversized[0] = b'@';
    let too_many_records = format!("Yield 1{}", "+1".repeat(255));
    for (name, source) in [
        ("source-overflow", &oversized[..]),
        ("record-overflow", too_many_records.as_bytes()),
    ] {
        check(
            name,
            Some(source),
            true,
            0,
            b"ERROR B101 0 0\n1\n",
            b"",
            Vec::new(),
        );
    }
    check("missing-input", None, true, 1, b"", b"R009\n", Vec::new());
    check(
        "missing-output",
        Some(input),
        false,
        1,
        b"",
        b"R009\n",
        Vec::new(),
    );
}

struct Ledger(Option<(PathBuf, String)>);

impl Ledger {
    fn new() -> Self {
        Self::from_env("SYLE_BOOTSTRAP_SCANNER_RESULTS")
    }

    fn from_env(variable: &str) -> Self {
        Self(env::var_os(variable).map(|path| {
            (
                PathBuf::from(path),
                "id\tstage\tstatus\tstdout_hex\tstderr_hex\tartifact_hex\n".into(),
            )
        }))
    }

    fn record(
        &mut self,
        id: &str,
        stage: &str,
        status: i32,
        stdout: &[u8],
        stderr: &[u8],
        artifact: &[u8],
    ) {
        if let Some((_, raw)) = &mut self.0 {
            write!(raw, "{id}\t{stage}\t{status}").unwrap();
            for stream in [stdout, stderr, artifact] {
                raw.push('\t');
                if stream.is_empty() {
                    raw.push_str("empty");
                }
                for byte in stream {
                    write!(raw, "{byte:02x}").unwrap();
                }
            }
            raw.push('\n');
        }
    }

    fn finish(self) {
        if let Some((path, raw)) = self.0 {
            fs::write(path, raw).unwrap();
        }
    }
}

#[test]
fn wide_bootstrap_matches_production_at_the_source_boundary() {
    const SOURCE_LIMIT: usize = 36_855;
    let scratch = Scratch::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/evolution/bootstrap");
    let original = fs::read(root.join("scan-tape.syl")).unwrap();
    let mut padded = vec![b' '; SOURCE_LIMIT - original.len()];
    padded.extend_from_slice(&original);
    let source = scratch.capture("wide-original.syl", padded);
    let stages = root.join("scanner");
    let scan = Stage::build(&scratch, &stages, "scan-wide", "tokens");
    let parse = Stage::build(&scratch, &stages, "parse", "parsed");
    let analyze = Stage::build(&scratch, &stages, "analyze", "resolved");
    let lower = Stage::build(&scratch, &stages, "lower", "ir");
    let mut ledger = Ledger::from_env("SYLE_BOOTSTRAP_WIDE_RESULTS");
    let tokens = scan.run(
        "wide-original",
        &[("source", &source)],
        SUCCESS,
        &mut ledger,
    );
    let tree = parse.run(
        "wide-original",
        &[("tokens", &tokens)],
        SUCCESS,
        &mut ledger,
    );
    assert_eq!(&tokens.bytes[..8], b"SYET\x03\x02\x00\x01");
    assert_eq!(&tree.bytes[..8], b"SYEP\x03\x02\x00\x01");
    assert_eq!(word(&tokens.bytes, 8), SOURCE_LIMIT);
    assert_eq!(word(&tree.bytes, 10), 1359);

    for (width, profile) in [(32, Profile::P32), (64, Profile::P64)] {
        let id = format!("wide-original-p{width}");
        let target = scratch.capture(&format!("wide-p{width}.target"), vec![width]);
        let resolved = analyze.run(
            &id,
            &[("source", &source), ("parsed", &tree), ("target", &target)],
            SUCCESS,
            &mut ledger,
        );
        assert_eq!(
            &resolved.bytes[..8],
            &[b'S', b'Y', b'E', b'R', 3, 2, width, 1]
        );
        let image = lower.run(
            &id,
            &[("source", &source), ("resolved", &resolved)],
            SUCCESS,
            &mut ledger,
        );
        let actual = decode_wide_for_observation(&image.bytes).unwrap();
        let expected = compile_edition(
            &source.bytes,
            profile,
            Edition::Evolution,
            &mut Timings::default(),
        )
        .unwrap();
        compare_program(&id, &source.bytes, &actual, &expected);
        check_observations(&id, &actual, &expected, &mut ledger);
        assert!(decode(&image.bytes).is_err());
    }
    ledger.finish();
}

#[test]
fn nominal_bootstrap_matches_production_and_preserves_authority() {
    let scratch = Scratch::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/evolution/bootstrap/scanner");
    let tools = scratch.child("nominal-tools");
    for name in [
        "scan-wide.syl",
        "source-pages.syl",
        "storage.syl",
        "code-pages.syl",
        "parse.syl",
        "analyze.syl",
        "lower.syl",
    ] {
        tools.capture(name, fs::read(root.join(name)).unwrap());
    }
    tools.capture(
        "token-profile.syl",
        fs::read(root.join("token-profile-nominal.syl")).unwrap(),
    );
    let scan = Stage::build(&scratch, &tools.0, "scan-wide", "tokens");
    let parse = Stage::build(&scratch, &tools.0, "parse", "parsed");
    let analyze = Stage::build(&scratch, &tools.0, "analyze", "resolved");
    let lower = Stage::build(&scratch, &tools.0, "lower", "ir");
    let p32 = scratch.capture("nominal-p32.target", vec![32]);
    let p64 = scratch.capture("nominal-p64.target", vec![64]);
    let mut ledger = Ledger::from_env("SYLE_BOOTSTRAP_NOMINAL_RESULTS");
    let arithmetic = bootstrap_cases::cases()
        .into_iter()
        .find(|row| row.id == "integer")
        .unwrap();
    let expected_tree = match arithmetic.expectation {
        bootstrap_cases::Expectation::ExactTree(bytes) => bytes,
        _ => panic!("missing frozen tree"),
    };
    let old_tape = historical_tape(&arithmetic.source, &[(6, 0, 5), (2, 6, 8), (7, 8, 9)]);
    let mut inputs = [old_tape.clone(), old_tape];
    for (component, filename, rows, input_key, output_key) in [
        (
            "parser",
            "parse-tape.syl",
            1607,
            "entry::tape",
            "entry::tree",
        ),
        (
            "analyzer",
            "analyze-tree.syl",
            2699,
            "entry::bundle",
            "entry::resolved",
        ),
        (
            "lowerer",
            "lower-ir.syl",
            2313,
            "entry::resolved",
            "entry::ir",
        ),
    ] {
        let original = root.parent().unwrap().join(filename);
        let source = scratch.capture(
            &format!("full-original-{component}.syl"),
            fs::read(original).unwrap(),
        );
        let id = &format!("full-original-{component}");
        let tokens = scan.run(id, &[("source", &source)], SUCCESS, &mut ledger);
        let parsed = parse.run(id, &[("tokens", &tokens)], SUCCESS, &mut ledger);
        assert_eq!(word(&parsed.bytes, 10), rows);
        for (index, (name, target, profile, width)) in [
            ("p32", &p32, Profile::P32, 32),
            ("p64", &p64, Profile::P64, 64),
        ]
        .into_iter()
        .enumerate()
        {
            let id = format!("full-original-{component}-{name}");
            let resolved = analyze.run(
                &id,
                &[("source", &source), ("parsed", &parsed), ("target", target)],
                SUCCESS,
                &mut ledger,
            );
            let image = lower.run(
                &id,
                &[("source", &source), ("resolved", &resolved)],
                SUCCESS,
                &mut ledger,
            );
            let actual = decode_nominal_for_observation(&image.bytes)
                .unwrap_or_else(|error| panic!("{id}: {error}"));
            let reference = compile_edition(
                &source.bytes,
                profile,
                Edition::Evolution,
                &mut Timings::default(),
            )
            .unwrap();
            compare_program(&id, &source.bytes, &actual, &reference);
            let mut accepted = None;
            for (label, input, output) in [
                ("accepted", Some(inputs[index].as_slice()), Some(output_key)),
                ("empty-input", Some(b"".as_slice()), Some(output_key)),
                ("missing-input", None, Some(output_key)),
                ("missing-output", Some(inputs[index].as_slice()), None),
            ] {
                let result = observe_ports(&actual, input_key, input, output);
                assert_eq!(
                    result,
                    observe_ports(&reference, input_key, input, output),
                    "{id}/{label}"
                );
                let result = result.0;
                if label == "accepted" {
                    assert_eq!(
                        (
                            result.status,
                            result.stdout.as_slice(),
                            result.stderr.as_slice()
                        ),
                        (0, b"0\n".as_slice(), b"".as_slice()),
                        "{id}"
                    );
                    if component == "parser" {
                        assert_eq!(result.tape, expected_tree);
                    }
                    accepted = Some(result.tape.clone());
                }
                ledger.record(
                    &format!("{id}/{label}"),
                    "observer",
                    result.status,
                    &result.stdout,
                    &result.stderr,
                    &result.tape,
                );
            }
            let accepted = accepted.unwrap();
            inputs[index] = if component == "parser" {
                historical_bundle(&arithmetic.source, &accepted, width)
            } else {
                accepted
            };
            if component == "lowerer" {
                let application = syle::bootstrap_ir_wire::decode(&inputs[index]).unwrap();
                let observed = observe(&application, "entry::unused", None, false);
                let expected = compile_edition(
                    &arithmetic.source,
                    profile,
                    Edition::Genesis,
                    &mut Timings::default(),
                )
                .unwrap();
                assert_eq!(observed, observe(&expected, "entry::unused", None, false));
                ledger.record(
                    &id,
                    "composed-arithmetic-observer",
                    observed.status,
                    &observed.stdout,
                    &observed.stderr,
                    &observed.tape,
                );
            }
        }
    }
    let mut seed = 0x0381_d642u32;
    for index in 0..64 {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let a = 1 + (seed >> 24) % 43;
        let b = 1 + (seed >> 16) % 59;
        let (target, profile) = if index % 2 == 0 {
            (&p32, Profile::P32)
        } else {
            (&p64, Profile::P64)
        };
        let id = format!("nominal-{index:02}");
        let source = format!(
            "Record Left(value: Int, flag: Bool)\n\
             Record Right(value: Int, flag: Bool)\n\
             Function combine(original: Left, other: Right) returns Left\n\
                 copy = cloneLeft(original)\n\
                 Set Field named value of copy to Field named value of copy + Field named value of other\n\
                 Return copy\n\
             End function\n\
             Function cloneLeft(value: Left) returns Left Return value End function\n\
             left = New record Left({a}, true)\n\
             right = New record Right({b}, false)\n\
             changed = combine(left, right)\n\
             Yield Field named value of changed + Field named value of left\n"
        );
        let source = scratch.capture(&format!("{id}.syl"), source.into_bytes());
        let tokens = scan.run(&id, &[("source", &source)], SUCCESS, &mut ledger);
        let parsed = parse.run(&id, &[("tokens", &tokens)], SUCCESS, &mut ledger);
        let resolved = analyze.run(
            &id,
            &[("source", &source), ("parsed", &parsed), ("target", target)],
            SUCCESS,
            &mut ledger,
        );
        let image = lower.run(
            &id,
            &[("source", &source), ("resolved", &resolved)],
            SUCCESS,
            &mut ledger,
        );
        let wide = decode_nominal_for_observation(&image.bytes)
            .unwrap_or_else(|reason| panic!("{id}: {reason}"));
        let reference = compile_edition(
            &source.bytes,
            profile,
            Edition::Evolution,
            &mut Timings::default(),
        )
        .unwrap();
        compare_program(&id, &source.bytes, &wide, &reference);
        let result = observe(&wide, "entry::unused", None, false);
        assert_eq!(result, observe(&reference, "entry::unused", None, false));
        assert_eq!(result.status, 0, "{id}");
        assert_eq!(
            result.stdout,
            format!("{}\n", a * 2 + b).into_bytes(),
            "{id}"
        );
        assert!(result.stderr.is_empty(), "{id}");
        ledger.record(
            &id,
            "observer",
            result.status,
            &result.stdout,
            &result.stderr,
            &result.tape,
        );
        if index == 1 {
            assert!(decode(&image.bytes).is_err());
            assert!(decode_wide_for_observation(&image.bytes).is_err());
            let count = word(&image.bytes, 10);
            for (id, op, position) in [
                ("invalid-layout", 39, 14),
                ("invalid-field", 61, 12),
                ("invalid-param-layout", 26, 14),
            ] {
                let mut forged = image.bytes.clone();
                let row = forged[12..12 + count * 18]
                    .as_chunks::<18>()
                    .0
                    .iter()
                    .position(|row| row[0] == op)
                    .unwrap();
                let offset = 12 + row * 18 + position;
                forged[offset..offset + 2].copy_from_slice(&u16::MAX.to_le_bytes());
                let reason = decode_nominal_for_observation(&forged).expect_err(id);
                ledger.record(id, "decode", 1, b"", reason.as_bytes(), &forged);
            }
        }
    }
    for (id, source) in [
        (
            "duplicate-layout",
            "Record Thing(value: Int) Record Thing(flag: Bool) Yield 0",
        ),
        (
            "duplicate-field",
            "Record Thing(value: Int, value: Int) Yield 0",
        ),
        (
            "nominal-argument",
            "Record A(value: Int) Record B(value: Int) Function get(arg: A) returns Int Return Field named value of arg End function other = New record B(7) Yield get(other)",
        ),
        (
            "unknown-field",
            "Record Thing(value: Int) item = New record Thing(0) Yield Field named missing of item",
        ),
    ] {
        let reference = compile_edition(
            source.as_bytes(),
            Profile::P64,
            Edition::Evolution,
            &mut Timings::default(),
        )
        .unwrap_err();
        let (start, end) = reference
            .related
            .map_or((65535, 65535), |(span, _)| (span.start, span.end));
        let expected = format!(
            "ERROR {} {} {} {start} {end}\n1\n",
            reference.code, reference.span.start, reference.span.end
        );
        let source = scratch.capture(&format!("{id}.syl"), source.as_bytes().to_vec());
        let tokens = scan.run(id, &[("source", &source)], SUCCESS, &mut ledger);
        let parsed = parse.run(id, &[("tokens", &tokens)], SUCCESS, &mut ledger);
        analyze.run(
            id,
            &[("source", &source), ("parsed", &parsed), ("target", &p64)],
            expected.as_bytes(),
            &mut ledger,
        );
    }
    for (id, source) in [
        ("reserved-record-name", "Record Text(value: Int) Yield 0"),
        ("recursive-record-field", "Record Tree(value: Tree) Yield 0"),
    ] {
        let reference = compile_edition(
            source.as_bytes(),
            Profile::P64,
            Edition::Evolution,
            &mut Timings::default(),
        )
        .unwrap_err();
        let expected = format!(
            "ERROR {} {} {} 65535 65535\n1\n",
            reference.code, reference.span.start, reference.span.end
        );
        let source = scratch.capture(&format!("{id}.syl"), source.as_bytes().to_vec());
        let tokens = scan.run(id, &[("source", &source)], SUCCESS, &mut ledger);
        parse.run(id, &[("tokens", &tokens)], expected.as_bytes(), &mut ledger);
    }
    for (id, divisor) in [("owned-array-return", 2), ("array-initialization-fault", 0)] {
        let source = format!(
            "Function make(divisor: Int) returns Array<Int>\n\
                 owned = [7, 10 / divisor, 2]\n\
                 Return owned\n\
             End function\n\
             values = make({divisor})\n\
             answer = values[0] + values[1] + length(values)\n\
             Decrease answer by 1\n\
             Yield answer\n"
        );
        let source = scratch.capture(&format!("{id}.syl"), source.into_bytes());
        let tokens = scan.run(id, &[("source", &source)], SUCCESS, &mut ledger);
        let parsed = parse.run(id, &[("tokens", &tokens)], SUCCESS, &mut ledger);
        let resolved = analyze.run(
            id,
            &[("source", &source), ("parsed", &parsed), ("target", &p64)],
            SUCCESS,
            &mut ledger,
        );
        let image = lower.run(
            id,
            &[("source", &source), ("resolved", &resolved)],
            SUCCESS,
            &mut ledger,
        );
        let program = decode_nominal_for_observation(&image.bytes).unwrap();
        let reference = compile_edition(
            &source.bytes,
            Profile::P64,
            Edition::Evolution,
            &mut Timings::default(),
        )
        .unwrap();
        compare_program(id, &source.bytes, &program, &reference);
        let result = observe(&program, "entry::unused", None, false);
        assert_eq!(result, observe(&reference, "entry::unused", None, false));
        assert_eq!(result.status, i32::from(divisor == 0), "{id}");
        ledger.record(
            id,
            "observer",
            result.status,
            &result.stdout,
            &result.stderr,
            &result.tape,
        );
    }
    for (id, divisor) in [("multipart-text", 2), ("multipart-fault", 0)] {
        let source = format!(
            "prefix = \"before\"\n\
             If true then Set prefix to \"after\" End if\n\
             Display \"[\", prefix, \"]\", 10 / {divisor}\n\
             Display prefix\n\
             Yield 0\n"
        );
        let source = scratch.capture(&format!("{id}.syl"), source.into_bytes());
        let tokens = scan.run(id, &[("source", &source)], SUCCESS, &mut ledger);
        let parsed = parse.run(id, &[("tokens", &tokens)], SUCCESS, &mut ledger);
        let resolved = analyze.run(
            id,
            &[("source", &source), ("parsed", &parsed), ("target", &p64)],
            SUCCESS,
            &mut ledger,
        );
        let image = lower.run(
            id,
            &[("source", &source), ("resolved", &resolved)],
            SUCCESS,
            &mut ledger,
        );
        let program = decode_nominal_for_observation(&image.bytes).unwrap();
        let reference = compile_edition(
            &source.bytes,
            Profile::P64,
            Edition::Evolution,
            &mut Timings::default(),
        )
        .unwrap();
        compare_program(id, &source.bytes, &program, &reference);
        let result = observe(&program, "entry::unused", None, false);
        assert_eq!(result, observe(&reference, "entry::unused", None, false));
        assert_eq!(
            result.stdout,
            if divisor == 0 {
                b"[after]".as_slice()
            } else {
                b"[after]5\nafter\n0\n".as_slice()
            }
        );
        ledger.record(
            id,
            "observer",
            result.status,
            &result.stdout,
            &result.stderr,
            &result.tape,
        );
    }
    ledger.finish();
}

fn wrong_version(frame: &Artifact) -> Vec<u8> {
    let mut bytes = frame.bytes.clone();
    bytes[4] = 1;
    bytes
}

fn check_bad_ir(frame: &Artifact, count: usize, ledger: &mut Ledger) {
    let mut bad_profile = frame.bytes.clone();
    bad_profile[5] = 1;
    let mut bad_capability = frame.bytes.clone();
    bad_capability[12 + 18 * count + 6] = b'/';
    let mut bad_display = frame.bytes.clone();
    let display = bad_display[12..12 + count * 18]
        .as_chunks::<18>()
        .0
        .iter()
        .position(|row| row[0] == 55)
        .expect("original scanner has a static Display");
    let end_field = 12 + display * 18 + 4;
    let short_end = u16::try_from(word(&bad_display, end_field) - 1).unwrap();
    bad_display[end_field..end_field + 2].copy_from_slice(&short_end.to_le_bytes());
    for (id, bytes) in [
        ("version", wrong_version(frame)),
        ("profile", bad_profile),
        ("capability", bad_capability),
        ("display-origin-width", bad_display),
        ("truncated", frame.bytes[..frame.bytes.len() - 1].into()),
        ("trailing", [&frame.bytes[..], &[0]].concat()),
    ] {
        let label = format!("{}/{id}", frame.name);
        let error = decode(&bytes).expect_err(&label);
        ledger.record(&label, "decode", 1, b"", error.as_bytes(), &bytes);
    }
}

fn compile_sample(
    stages: [&Stage<'_>; 4],
    id: &str,
    source: Vec<u8>,
    target: &Artifact,
    ledger: &mut Ledger,
) -> (Program, Program) {
    let [scan, parse, analyze, lower] = stages;
    let source = scan.scratch.capture(&format!("{id}.syl"), source);
    let tokens = scan.run(id, &[("source", &source)], SUCCESS, ledger);
    let parsed = parse.run(id, &[("tokens", &tokens)], SUCCESS, ledger);
    let resolved = analyze.run(
        id,
        &[("source", &source), ("parsed", &parsed), ("target", target)],
        SUCCESS,
        ledger,
    );
    let image = lower.run(
        id,
        &[("source", &source), ("resolved", &resolved)],
        SUCCESS,
        ledger,
    );
    let actual = decode(&image.bytes).unwrap_or_else(|error| panic!("{id}: {error}"));
    let expected = compile_edition(
        &source.bytes,
        Profile::P64,
        Edition::Evolution,
        &mut Timings::default(),
    )
    .unwrap();
    compare_program(id, &source.bytes, &actual, &expected);
    (actual, expected)
}

fn check_structured_corpus(stages: [&Stage<'_>; 4], target: &Artifact, ledger: &mut Ledger) {
    const INPUT: &[u8] = &[19, 254, 2, 11, 7];
    const CONTEXTUAL: &[u8] = b"Require input file if\n\
Display = 7\n\
Require = 2\n\
Repeat = 3\n\
bytes = Read bytes from if at offset 0 up to 5 End read\n\
Yield Display + Require + Repeat + length(bytes)\n";
    let id = "contextual-names";
    let (actual, reference) = compile_sample(stages, id, CONTEXTUAL.to_vec(), target, ledger);
    let result = observe(&actual, "entry::if", Some(INPUT), false);
    assert_eq!(result, observe(&reference, "entry::if", Some(INPUT), false));
    assert_eq!(result.status, 0, "{id}");
    assert_eq!(result.stdout, b"17\n", "{id}");
    assert!(result.stderr.is_empty() && result.tape.is_empty(), "{id}");
    ledger.record(
        id,
        "observer",
        result.status,
        &result.stdout,
        &result.stderr,
        &result.tape,
    );

    let mut seed = 0x3630_d295u32;
    for index in 0..64 {
        // Fixed LCG, using its high bits for the representative choices below.
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let id = format!("structured-{index:02}");
        let offset = ((seed >> 12) % 3) as usize;
        let size = 2 + ((seed >> 19) & 1) as usize;
        let bias = ((seed >> 24) & 127) as u8;
        let steps = 1 + ((seed >> 8) & 3) as usize;
        let increment = 1 + ((seed >> 5) & 3) as usize;
        let enabled = seed >> 31 == 1;
        let add = if index % 2 == 0 { "+" } else { "plus" };
        let source = format!(
            r#"Require input file source
Require output file tape
Record Item(total: Int, enabled: Bool)
Function adjust(bytes: borrow mutable Array<Int>, bias: Int) returns Int
    first = bytes[0]
    Set bytes[0] to (first {add} bias) % 256
    Return bytes[0]
End function
Function countBytes(bytes: borrow Array<Int>) returns Int
    total = 0
    For each value in bytes do
        Increase total by value
    End for
    Return total
End function
bytes = Read bytes from source at offset {offset} up to {size} End read
first = adjust(bytes, {bias})
item = New record Item(countBytes(bytes), {enabled})
position = 0
While true do
    Increase position by 1
    If position < {steps} then Continue loop End if
    Exit loop
End while
total = Field named total of item
Repeat position do
    Increase total by {increment}
End repeat
If Field named enabled of item then
    Display "kept"
else
    Display ""
End if
Write bytes from bytes to tape End write
Yield total {add} first
"#
        );
        let source = if index % 4 == 0 {
            source.replace('\n', "\r\n")
        } else {
            source
        };
        let (actual, reference) = compile_sample(stages, &id, source.into_bytes(), target, ledger);
        let result = observe(&actual, "entry::source", Some(INPUT), true);
        assert_eq!(
            result,
            observe(&reference, "entry::source", Some(INPUT), true),
            "{id}"
        );
        let mut tape = INPUT[offset..offset + size].to_vec();
        tape[0] = tape[0].wrapping_add(bias);
        let total = tape.iter().copied().map(usize::from).sum::<usize>() + steps * increment;
        let prefix = if enabled { "kept" } else { "" };
        let stdout = format!("{prefix}\n{}\n", total + usize::from(tape[0])).into_bytes();
        assert_eq!(
            result,
            Observation {
                status: 0,
                stdout,
                stderr: vec![],
                tape
            },
            "{id}"
        );
        ledger.record(
            &id,
            "observer",
            result.status,
            &result.stdout,
            &result.stderr,
            &result.tape,
        );
    }
}

#[test]
fn scanner_bootstrap_matches_production_on_the_frozen_scanner() {
    let scratch = Scratch::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/evolution/bootstrap");
    let source = scratch.capture(
        "original.syl",
        fs::read(root.join("scan-tape.syl")).unwrap(),
    );
    assert_eq!(scratch.sha256(&source.name), ORIGINAL_SHA256);
    assert_eq!(source.bytes.len(), 8347);
    let stages = root.join("scanner");
    let scan = Stage::build(&scratch, &stages, "scan", "tokens");
    let parse = Stage::build(&scratch, &stages, "parse", "parsed");
    let analyze = Stage::build(&scratch, &stages, "analyze", "resolved");
    let lower = Stage::build(&scratch, &stages, "lower", "ir");
    let mut ledger = Ledger::new();
    let tokens = scan.run("original", &[("source", &source)], SUCCESS, &mut ledger);
    assert_eq!(
        check_frame(&tokens, b"SYET", 0, source.bytes.len(), 5),
        1837
    );
    let eof = tokens.bytes.len() - 9;
    assert_eq!(tokens.bytes[eof], 0, "original EOF kind");
    assert_eq!(
        word(&tokens.bytes, eof + 1),
        source.bytes.len(),
        "original EOF start"
    );
    assert_eq!(
        word(&tokens.bytes, eof + 3),
        source.bytes.len(),
        "original EOF end"
    );
    let parsed = parse.run("original", &[("tokens", &tokens)], SUCCESS, &mut ledger);
    let rows = check_frame(&parsed, b"SYEP", 0, source.bytes.len(), 18);
    assert!(
        parsed.bytes.len() > 12_288,
        "parsed rows must cross the packed page boundary"
    );

    let bad_tokens = scratch.capture("bad.tokens", wrong_version(&tokens));
    parse.run(
        "bad-token-version",
        &[("tokens", &bad_tokens)],
        MALFORMED,
        &mut ledger,
    );
    for (width, profile) in [(32, Profile::P32), (64, Profile::P64)] {
        let id = format!("original-p{width}");
        let target = scratch.capture(&format!("p{width}.target"), vec![width]);
        let resolved = analyze.run(
            &id,
            &[
                ("source", &source),
                ("parsed", &parsed),
                ("target", &target),
            ],
            SUCCESS,
            &mut ledger,
        );
        assert_eq!(
            check_frame(&resolved, b"SYER", width, source.bytes.len(), 18),
            rows
        );
        let image = lower.run(
            &id,
            &[("source", &source), ("resolved", &resolved)],
            SUCCESS,
            &mut ledger,
        );
        let image_rows = check_frame(&image, b"SYEI", width, source.bytes.len(), 18);
        let actual = decode(&image.bytes).unwrap_or_else(|error| panic!("{id}: {error}"));
        let expected = compile_edition(
            &source.bytes,
            profile,
            Edition::Evolution,
            &mut Timings::default(),
        )
        .unwrap();
        compare_program(&id, &source.bytes, &actual, &expected);
        check_observations(&id, &actual, &expected, &mut ledger);
        check_bad_ir(&image, image_rows, &mut ledger);

        if width == 64 {
            check_structured_corpus([&scan, &parse, &analyze, &lower], &target, &mut ledger);
            let bad_parsed = scratch.capture("bad.parsed", wrong_version(&parsed));
            analyze.run(
                "bad-parsed-version",
                &[
                    ("source", &source),
                    ("parsed", &bad_parsed),
                    ("target", &target),
                ],
                MALFORMED,
                &mut ledger,
            );
            let bad_target = scratch.capture("bad.target", vec![64, 0]);
            analyze.run(
                "bad-target-size",
                &[
                    ("source", &source),
                    ("parsed", &parsed),
                    ("target", &bad_target),
                ],
                MALFORMED,
                &mut ledger,
            );
            let bad_resolved = scratch.capture("bad.resolved", wrong_version(&resolved));
            lower.run(
                "bad-resolved-version",
                &[("source", &source), ("resolved", &bad_resolved)],
                MALFORMED,
                &mut ledger,
            );
        }
    }
    assert_eq!(scratch.sha256(&source.name), ORIGINAL_SHA256);
    ledger.finish();
}
