//! SYL-035 differential evidence for SYL-COMP-002, SYL-EXEC-001, SYL-SEC-001 and SYL-STD-005.
#![cfg(windows)]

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
    bootstrap_evolution_wire::decode,
    compile_edition,
    ir::{self, Profile, Program},
    source::Diagnostic,
};

#[path = "support/bootstrap_evolution_cases.rs"]
mod cases;
#[path = "support/observer.rs"]
mod observer;

const TARGETS: [(u8, Profile); 2] = [(32, Profile::P32), (64, Profile::P64)];
const SUCCESS: &[u8] = b"0\n";
const MALFORMED: &[u8] = b"ERROR B109 0 0 65535 65535\n1\n";

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let physical_temp = env::temp_dir().canonicalize().unwrap();
        Self::create(physical_temp.join(format!("syle evolution {} {stamp}", std::process::id())))
    }

    fn create(path: PathBuf) -> Self {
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

fn assert_channels(output: &Output, status: i32, stdout: &[u8], stderr: &[u8], label: &str) {
    assert_eq!(output.status.code(), Some(status), "{label}: {output:?}");
    assert_eq!(output.stdout, stdout, "{label}: {output:?}");
    assert_eq!(output.stderr, stderr, "{label}: {output:?}");
}

fn build(scratch: &Scratch, source: &Path, exe: &Path) {
    let output = scratch
        .cli()
        .args(["build", "--edition", "evolution"])
        .arg(source)
        .arg("-o")
        .arg(exe)
        .output()
        .unwrap();
    assert_channels(&output, 0, b"", b"", &source.display().to_string());
}

struct Artifact {
    name: String,
    bytes: Vec<u8>,
}

impl Artifact {
    fn write(scratch: &Scratch, name: String, bytes: &[u8]) -> Self {
        scratch.put(&name, bytes);
        Self {
            name,
            bytes: bytes.to_vec(),
        }
    }
}

struct Stage<'a> {
    scratch: &'a Scratch,
    name: &'static str,
    executable: PathBuf,
    inputs: &'static [&'static str],
    output: &'static str,
}

impl<'a> Stage<'a> {
    fn build(
        scratch: &'a Scratch,
        directory: &Path,
        name: &'static str,
        inputs: &'static [&'static str],
        output: &'static str,
    ) -> Self {
        let source = directory.join(format!("{name}.syl"));
        let executable = scratch.0.join(format!("{name}.exe"));
        let checked = scratch
            .cli()
            .args(["check", "--edition", "evolution"])
            .arg(&source)
            .args(["--target", "p32"])
            .output()
            .unwrap();
        assert_channels(&checked, 0, b"", b"", &format!("{name} P32 check"));
        build(scratch, &source, &executable);
        Self {
            scratch,
            name,
            executable,
            inputs,
            output,
        }
    }

    fn run(&self, id: &str, inputs: &[&Artifact], expected: &[u8]) -> (Output, Artifact) {
        let label = format!("{id}/{}", self.name);
        assert_eq!(inputs.len(), self.inputs.len(), "{label}");
        let mut command = self.scratch.cli();
        command.arg("run").arg(&self.executable);
        for (capability, input) in self.inputs.iter().zip(inputs) {
            assert_eq!(self.scratch.read(&input.name), input.bytes, "{label} input");
            command.args(["--input", &format!("entry::{capability}={}", input.name)]);
        }
        let name = format!("{id}.{}", self.output);
        assert!(!self.scratch.0.join(&name).exists(), "{label}");
        let output = command
            .args(["--output", &format!("entry::{}={name}", self.output)])
            .output()
            .unwrap();
        assert_channels(&output, 0, expected, b"", &label);
        for input in inputs {
            assert_eq!(self.scratch.read(&input.name), input.bytes, "{label} input");
        }
        let bytes = self.scratch.read(&name);
        assert_eq!(bytes.is_empty(), expected != SUCCESS, "{label} artifact");
        (output, Artifact { name, bytes })
    }
}

fn check_frame(id: &str, artifact: &Artifact, magic: &[u8], width: u8, size: usize, row: usize) {
    let bytes = &artifact.bytes;
    assert!(bytes.len() >= 16, "{id}: {}", artifact.name);
    assert_eq!(&bytes[..4], magic, "{id}: {}", artifact.name);
    assert_eq!(&bytes[4..8], &[1, 1, width, 1], "{id}: {}", artifact.name);
    let word = |offset| usize::from(u16::from_le_bytes([bytes[offset], bytes[offset + 1]]));
    assert_eq!(word(8), size, "{id}: {}", artifact.name);
    assert_eq!(bytes.len(), 16 + row * word(10), "{id}: {}", artifact.name);
    assert!(bytes.ends_with(b"DONE"), "{id}: {}", artifact.name);
}

fn production(source: &[u8], profile: Profile) -> Result<Program, Diagnostic> {
    compile_edition(source, profile, Edition::Evolution, &mut Timings::default())
}

fn diagnostic(error: &Diagnostic) -> String {
    let (related_start, related_end) = error
        .related
        .map_or((65535, 65535), |(span, _)| (span.start, span.end));
    format!(
        "ERROR {} {} {} {related_start} {related_end}\n1\n",
        error.code, error.span.start, error.span.end
    )
}

fn observe(program: &Program) -> String {
    let mut display = Vec::new();
    let mut resources = observer::resources::Resources::default();
    let result = observer::observe_resources(program, &mut &[][..], &mut display, &mut resources);
    assert!(display.is_empty());
    assert!(resources.events.is_empty());
    result
}

fn compare_program(
    id: &str,
    source: &[u8],
    profile: Profile,
    bytes: &[u8],
    expected: &Program,
) -> String {
    let actual = decode(bytes).unwrap_or_else(|error| panic!("{id}: {error}"));
    assert_eq!(actual.profile(), profile, "{id}: profile");
    assert_eq!(
        actual.instructions(),
        expected.instructions(),
        "{id}: root instructions"
    );
    assert_eq!(actual.origins(), expected.origins(), "{id}: root origins");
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
        assert_eq!(actual.name, expected.name, "{id}: function name span");
        assert_eq!(
            actual.parameters, expected.parameters,
            "{id}: parameter spans"
        );
        assert_eq!(actual.code, expected.code, "{id}: function instructions");
        assert_eq!(actual.origins, expected.origins, "{id}: function origins");
        assert_eq!(actual.module, expected.module, "{id}: function module");
        assert!(
            !actual.exported && actual.specialization.is_none() && actual.external.is_none(),
            "{id}"
        );
    }
    assert_eq!(actual.modules().len(), 1, "{id}");
    assert_eq!(actual.modules()[0].source_len, source.len(), "{id}");
    assert!(actual.modules()[0].imports.is_empty(), "{id}");
    assert!(actual.file_capabilities().is_empty(), "{id}");
    assert!(
        actual.records().is_empty() && actual.literals().is_empty(),
        "{id}"
    );
    let result = observe(&actual);
    assert_eq!(result, observe(expected), "{id}: observer result");
    result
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

struct Ledger(Option<(PathBuf, String)>);

impl Ledger {
    fn new() -> Self {
        Self(env::var_os("SYLE_BOOTSTRAP_EVOLUTION_RESULTS").map(|path| {
            let mut raw =
                "id\tprofile\tstage\tstatus\tstdout_hex\tstderr_hex\tartifact_hex\tobservation\n"
                    .to_owned();
            raw.reserve(512 * 1024);
            (PathBuf::from(path), raw)
        }))
    }

    fn stage(
        &mut self,
        id: &str,
        profile: &str,
        name: &str,
        output: &Output,
        artifact: &[u8],
        result: &str,
    ) {
        if let Some((_, raw)) = &mut self.0 {
            writeln!(
                raw,
                "{id}\t{profile}\t{name}\t{}\t{}\t{}\t{}\t{result}",
                output.status.code().unwrap(),
                hex(&output.stdout),
                hex(&output.stderr),
                hex(artifact)
            )
            .unwrap();
        }
    }

    fn finish(self) {
        if let Some((path, raw)) = self.0 {
            fs::write(path, raw).unwrap();
        }
    }
}

struct Pipeline<'a> {
    scratch: &'a Scratch,
    scan: Stage<'a>,
    parse: Stage<'a>,
    analyze: Stage<'a>,
    lower: Stage<'a>,
}

impl Pipeline<'_> {
    fn parse(&self, id: &str, source: &Artifact, ledger: &mut Ledger) -> (Artifact, Artifact) {
        let (receipt, tokens) = self.scan.run(id, &[source], SUCCESS);
        check_frame(id, &tokens, b"SYET", 0, source.bytes.len(), 5);
        ledger.stage(id, "-", "scan", &receipt, &tokens.bytes, "-");
        let (receipt, parsed) = self.parse.run(id, &[&tokens], SUCCESS);
        check_frame(id, &parsed, b"SYEP", 0, source.bytes.len(), 18);
        ledger.stage(id, "-", "parse", &receipt, &parsed.bytes, "-");
        (tokens, parsed)
    }

    fn source_rejections(&self, targets: &[Artifact], ledger: &mut Ledger) {
        let original = include_bytes!("../examples/evolution/bootstrap/scan-tape.syl");
        assert!(original.len() > 2048 && original.starts_with(b"Require"));
        let source = Artifact::write(self.scratch, "original.source".into(), original);
        let (receipt, _) =
            self.scan
                .run("original", &[&source], b"ERROR B108 0 0 65535 65535\n1\n");
        ledger.stage("original", "-", "scan", &receipt, b"", "-");

        let line_end = original.iter().position(|&byte| byte == b'\n').unwrap();
        let prefix = Artifact::write(
            self.scratch,
            "original-prefix.source".into(),
            &original[..=line_end],
        );
        let (_, tokens) = self.scan.run("original-prefix", &[&prefix], SUCCESS);
        let (receipt, _) = self.parse.run(
            "original-prefix",
            &[&tokens],
            b"ERROR B108 0 7 65535 65535\n1\n",
        );
        ledger.stage("original-prefix", "-", "parse", &receipt, b"", "-");

        for (id, bytes, expected_code, rejected_by) in [
            ("punctuation", &b"Yield + @"[..], "G006", "scan"),
            ("bare-cr", b"Yield 0\r", "G007", "scan"),
            ("numeric-suffix", b"Yield 1hello_0", "G008", "scan"),
            ("missing-paren", b"Yield (1.", "G006", "parse"),
            ("root-return", b"Return 1", "G011", "parse"),
            ("unknown-binding", b"Yield missing", "G001", "analyze"),
            ("duplicate-binding", b"x=1. x=2. Yield x", "G009", "analyze"),
            ("invalid-addition", b"Yield 1+true", "G005", "analyze"),
            (
                "literal-overflow",
                b"Yield 9223372036854775808",
                "G008",
                "analyze",
            ),
        ] {
            let source = Artifact::write(self.scratch, format!("{id}.source"), bytes);
            for (index, (width, profile)) in TARGETS.into_iter().enumerate() {
                let case = format!("{id}-p{width}");
                let target = format!("p{width}");
                let error = production(bytes, profile).unwrap_err();
                assert_eq!(error.code, expected_code, "{case}");
                let expected = diagnostic(&error);
                let expected = expected.as_bytes();
                let (receipt, tokens) = self.scan.run(
                    &case,
                    &[&source],
                    if rejected_by == "scan" {
                        expected
                    } else {
                        SUCCESS
                    },
                );
                ledger.stage(id, &target, "scan", &receipt, &tokens.bytes, "-");
                if rejected_by == "scan" {
                    continue;
                }
                let (receipt, parsed) = self.parse.run(
                    &case,
                    &[&tokens],
                    if rejected_by == "parse" {
                        expected
                    } else {
                        SUCCESS
                    },
                );
                ledger.stage(id, &target, "parse", &receipt, &parsed.bytes, "-");
                if rejected_by == "analyze" {
                    let (receipt, resolved) =
                        self.analyze
                            .run(&case, &[&source, &parsed, &targets[index]], expected);
                    ledger.stage(id, &target, "analyze", &receipt, &resolved.bytes, "-");
                }
            }
        }
    }

    fn malformed_frames(&self, target: &Artifact, ledger: &mut Ledger) {
        let id = "malformed-base";
        let source = Artifact::write(
            self.scratch,
            format!("{id}.source"),
            b"Yield if true then 1 else 0",
        );
        let (tokens, parsed) = self.parse(id, &source, ledger);
        let (_, resolved) = self.analyze.run(id, &[&source, &parsed, target], SUCCESS);
        let (_, ir) = self.lower.run(id, &[&resolved], SUCCESS);
        for (suffix, frame) in [
            ("tokens", &tokens),
            ("parsed", &parsed),
            ("resolved", &resolved),
            ("ir", &ir),
        ] {
            for (fault, bytes) in [
                ("truncated", frame.bytes[..frame.bytes.len() - 1].to_vec()),
                ("trailing", [&frame.bytes[..], &[0]].concat()),
                (
                    "version",
                    [&frame.bytes[..4], &[2], &frame.bytes[5..]].concat(),
                ),
            ] {
                let id = format!("bad-{suffix}-{fault}");
                let damaged = Artifact::write(self.scratch, format!("{id}.input"), &bytes);
                let output = match suffix {
                    "tokens" => self.parse.run(&id, &[&damaged], MALFORMED).0,
                    "parsed" => {
                        self.analyze
                            .run(&id, &[&source, &damaged, target], MALFORMED)
                            .0
                    }
                    "resolved" => self.lower.run(&id, &[&damaged], MALFORMED).0,
                    _ => {
                        assert!(decode(&bytes).is_err(), "{id}");
                        continue;
                    }
                };
                ledger.stage(&id, "p64", suffix, &output, &bytes, "-");
            }
        }
        let wrong_target = Artifact::write(self.scratch, "bad-target.input".into(), &[64, 0]);
        let (receipt, _) =
            self.analyze
                .run("bad-target", &[&source, &parsed, &wrong_target], MALFORMED);
        ledger.stage(
            "bad-target",
            "p64",
            "analyze",
            &receipt,
            &wrong_target.bytes,
            "-",
        );
    }
}

#[test]
fn bootstrap_evolution_matches_stage0_semantics() {
    let scratch = Scratch::new();
    let directory =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/evolution/bootstrap/evolution");
    let pipeline = Pipeline {
        scratch: &scratch,
        scan: Stage::build(&scratch, &directory, "scan", &["source"], "tokens"),
        parse: Stage::build(&scratch, &directory, "parse", &["tokens"], "parsed"),
        analyze: Stage::build(
            &scratch,
            &directory,
            "analyze",
            &["source", "parsed", "target"],
            "resolved",
        ),
        lower: Stage::build(&scratch, &directory, "lower", &["resolved"], "ir"),
    };
    let targets =
        TARGETS.map(|(width, _)| Artifact::write(&scratch, format!("p{width}.target"), &[width]));
    let mut ledger = Ledger::new();
    pipeline.source_rejections(&targets, &mut ledger);
    pipeline.malformed_frames(&targets[1], &mut ledger);

    let corpus = cases::corpus();
    assert_eq!(corpus.iter().filter(|case| case.native).count(), 14);
    assert_eq!(corpus.iter().filter(|case| !case.native).count(), 64);
    assert_eq!(
        corpus
            .iter()
            .map(|case| &case.source)
            .collect::<BTreeSet<_>>()
            .len(),
        corpus.len()
    );
    for case in &corpus {
        let source = Artifact::write(&scratch, format!("{}.syl", case.id), &case.source);
        let (_, parsed) = pipeline.parse(&case.id, &source, &mut ledger);
        for (index, (width, profile)) in TARGETS.into_iter().enumerate() {
            let target = format!("p{width}");
            let id = format!("{}-{target}", case.id);
            let expected = production(&case.source, profile);
            if let Err(error) = expected {
                assert!(
                    width == 32 && matches!(case.id.as_str(), "argument-order" | "p64-minimum"),
                    "{id}: {error:?}"
                );
                assert_eq!(error.code, "G008", "{id}");
                let (receipt, resolved) = pipeline.analyze.run(
                    &id,
                    &[&source, &parsed, &targets[index]],
                    diagnostic(&error).as_bytes(),
                );
                ledger.stage(&case.id, &target, "analyze", &receipt, &resolved.bytes, "-");
                continue;
            }
            let (receipt, resolved) =
                pipeline
                    .analyze
                    .run(&id, &[&source, &parsed, &targets[index]], SUCCESS);
            check_frame(&id, &resolved, b"SYER", width, case.source.len(), 18);
            ledger.stage(&case.id, &target, "analyze", &receipt, &resolved.bytes, "-");
            let (receipt, ir) = pipeline.lower.run(&id, &[&resolved], SUCCESS);
            check_frame(&id, &ir, b"SYEI", width, case.source.len(), 18);
            let result = compare_program(&id, &case.source, profile, &ir.bytes, &expected.unwrap());
            ledger.stage(&case.id, &target, "lower", &receipt, &ir.bytes, &result);
        }
    }
    ledger.finish();
}
