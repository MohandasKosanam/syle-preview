//! SYL-032 bootstrap evidence for SYL-COMP-001, SYL-STD-005 and SYL-SEC-001.
use std::{
    collections::BTreeSet,
    env,
    fmt::Write as _,
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};
use syle::{
    Edition, Timings, compile_project,
    ir::{self, Profile, Program},
};

#[path = "support/bootstrap_cases.rs"]
mod bootstrap_cases;
#[path = "support/observer.rs"]
mod observer;
use bootstrap_cases::{Expectation, cases, tree_bytes};
use observer::{ByteFile, ByteFiles, observe_resources_with_files, resources::Resources};

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let directory = env::temp_dir().join(format!(
            "syle bootstrap pipeline {} {stamp}",
            std::process::id()
        ));
        fs::create_dir(&directory).unwrap();
        Self(directory)
    }

    fn put(&self, filename: &str, bytes: &[u8]) -> PathBuf {
        let path = self.0.join(filename);
        fs::write(&path, bytes).unwrap();
        path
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

fn assert_native(output: &Output, status: i32, stdout: &[u8], stderr: &[u8], label: &str) {
    assert_eq!(output.status.code(), Some(status), "{label}: {output:?}");
    assert_eq!(output.stdout, stdout, "{label}: {output:?}");
    assert_eq!(output.stderr, stderr, "{label}: {output:?}");
}

fn hex(bytes: &[u8]) -> String {
    let mut result = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        write!(result, "{byte:02x}").unwrap();
    }
    result
}

fn optional_hex(bytes: &[u8]) -> String {
    if bytes.is_empty() {
        "-".into()
    } else {
        hex(bytes)
    }
}

fn assert_renamable(path: &Path) {
    let renamed = path.with_extension("released");
    fs::rename(path, &renamed).unwrap_or_else(|error| panic!("{path:?}: {error}"));
    fs::rename(renamed, path).unwrap();
}

struct Stage {
    executable: PathBuf,
    semantic: Program,
    input: &'static str,
    output: &'static str,
}

struct Product {
    path: PathBuf,
    bytes: Vec<u8>,
}

impl Stage {
    fn build(scratch: &Scratch, name: &str, input: &'static str, output: &'static str) -> Self {
        let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/evolution/bootstrap");
        let source = directory.join(format!("{name}.syl"));
        let executable = scratch.0.join(format!("{name}.exe"));
        let built = cli()
            .args(["build", "--edition", "evolution"])
            .arg(&source)
            .arg("-o")
            .arg(&executable)
            .output()
            .unwrap();
        assert_native(&built, 0, b"", b"", name);
        let semantic = compile_project(
            &source,
            &fs::read(&source).unwrap(),
            Profile::P32,
            Edition::Evolution,
            &mut Timings::default(),
            |dependency| fs::read(directory.join(dependency)),
        )
        .unwrap_or_else(|error| panic!("{name}: {error:?}"));
        semantic.validate().unwrap();
        Self {
            executable,
            semantic,
            input,
            output,
        }
    }

    fn run_native(&self, grants: &[&str]) -> Output {
        cli()
            .arg("run")
            .arg(&self.executable)
            .args(grants)
            .output()
            .unwrap()
    }

    fn execute(
        &self,
        id: &str,
        input_path: &Path,
        input_bytes: &[u8],
        diagnostic: Option<&str>,
        raw: &mut String,
    ) -> Product {
        let label = format!("{id}/{}", self.output);
        let output_filename = format!("{id}.{}", self.output);
        let path = self.executable.with_file_name(&output_filename);
        let relative_input = input_path.file_name().unwrap().to_str().unwrap();
        let input_grant = format!("entry::{}={relative_input}", self.input);
        let output_grant = format!("entry::{}={output_filename}", self.output);
        let native = self.run_native(&["--input", &input_grant, "--output", &output_grant]);
        let display = diagnostic.map_or_else(String::new, |error| format!("ERROR {error}\n"));
        let result = if diagnostic.is_some() { "1" } else { "0" };
        let stdout = format!("{display}{result}\n");
        assert_native(&native, 0, stdout.as_bytes(), b"", &label);

        let key = format!("entry::{}", self.output);
        let mut files = ByteFiles::from([
            (
                format!("entry::{}", self.input),
                ByteFile::Input(input_bytes.to_vec()),
            ),
            (key.clone(), ByteFile::Output(Vec::new())),
        ]);
        let mut heap = Resources::default();
        let mut observed_display = Vec::new();
        let observed_result = observe_resources_with_files(
            &self.semantic,
            &mut &[][..],
            &mut observed_display,
            &mut heap,
            &mut files,
        );
        assert_eq!(observed_result, result, "{label}");
        assert_eq!(observed_display, display.as_bytes(), "{label}");
        let count = |kinds: &[char]| {
            heap.events
                .iter()
                .filter(|(kind, _)| kinds.contains(kind))
                .count()
        };
        let allocations = count(&['A']);
        let frees = count(&['F']);
        let loans = count(&['B', 'X', 'Y', 'L', 'P', 'Q']);
        let loan_ends = count(&['E']);
        assert_eq!(allocations, frees, "{label}: observer allocation balance");
        assert_eq!(loans, loan_ends, "{label}: observer loan balance");
        let Some(ByteFile::Output(observed_bytes)) = files.remove(&key) else {
            panic!("{label}: missing virtual output grant");
        };
        let bytes = fs::read(&path).unwrap();
        assert_eq!(bytes, observed_bytes, "{label}: output bytes");
        assert_eq!(
            bytes.is_empty(),
            diagnostic.is_some(),
            "{label}: empty output"
        );

        let renamed = self.output == "tree" && matches!(id, "integer" | "forged-magic");
        if renamed {
            assert_renamable(input_path);
            assert_renamable(&path);
        }
        writeln!(
            raw,
            "{id}\t{}\t{}\t{}\t{}\t{}\t{observed_result}\t{}\t{}\t{allocations}\t{frees}\t{loans}\t{loan_ends}\t{}\t{}",
            self.output,
            native.status.code().unwrap(),
            optional_hex(&native.stdout),
            optional_hex(&native.stderr),
            optional_hex(&bytes),
            optional_hex(&observed_display),
            optional_hex(&observed_bytes),
            if renamed { "PASS" } else { "-" },
            optional_hex(input_bytes),
        )
        .unwrap();
        Product { path, bytes }
    }
}

fn tape(source_length: u16, records: &[(u8, u16, u16)]) -> Vec<u8> {
    let mut bytes = b"SYLT\x01\x00".to_vec();
    bytes.extend(source_length.to_le_bytes());
    for &(kind, start, end) in records {
        bytes.push(kind);
        bytes.extend(start.to_le_bytes());
        bytes.extend(end.to_le_bytes());
    }
    bytes
}

fn validate_tree(tree: &[u8], source_length: usize, id: &str) {
    assert_eq!(&tree[..6], b"SYLA\x01\x00", "{id}");
    let word = |bytes: &[u8]| usize::from(u16::from_le_bytes(bytes.try_into().unwrap()));
    assert_eq!(word(&tree[6..8]), source_length, "{id}");
    let count = word(&tree[8..10]);
    assert!((2..=512).contains(&count), "{id}");
    assert_eq!(tree.len(), 10 + 9 * count, "{id}");
    let (nodes, remainder) = tree[10..].as_chunks::<9>();
    assert!(remainder.is_empty(), "{id}: incomplete AST node");
    let mut operand_used = vec![false; count];
    for (index, node) in nodes.iter().enumerate() {
        let start = word(&node[1..3]);
        let end = word(&node[3..5]);
        assert!(
            start < end && end <= source_length,
            "{id}: AST node {}",
            index + 1
        );
        let left = word(&node[5..7]);
        let right = word(&node[7..9]);
        let operand_count = match node[0] {
            1 | 2 => 0,
            3 | 4 => 2,
            5 | 6 => 1,
            kind => panic!("{id}: unknown AST kind {kind}"),
        };
        assert_eq!(node[0] == 6, index + 1 == count, "{id}: terminal Yield");
        for (position, child) in [left, right].into_iter().enumerate() {
            if position < operand_count {
                assert!((1..=index).contains(&child), "{id}: earlier operand");
                assert!(!operand_used[child - 1], "{id}: operand used twice");
                operand_used[child - 1] = true;
            } else {
                assert_eq!(child, 0, "{id}: absent operand");
            }
        }
    }
    for (index, node) in nodes.iter().enumerate() {
        assert_eq!(operand_used[index], node[0] < 5, "{id}: statement roots");
    }
}

fn source_and_record_limits(scratch: &Scratch, scan: &Stage, parse: &Stage, raw: &mut String) {
    let mut source = vec![b' '; 2048];
    source[2041..].copy_from_slice(b"Yield 7");
    let id = "source-ceiling";
    let path = scratch.put("source-ceiling.source", &source);
    let tokens = scan.execute(id, &path, &source, None, raw);
    assert_eq!(
        tokens.bytes,
        tape(2048, &[(6, 2041, 2046), (2, 2047, 2048), (0, 2048, 2048)])
    );
    let tree = parse.execute(id, &tokens.path, &tokens.bytes, None, raw);
    validate_tree(&tree.bytes, source.len(), id);

    source.push(b' ');
    source[0] = b'@';
    let path = scratch.put("source-overflow.source", &source);
    scan.execute("source-overflow", &path, &source, Some("B101 0 0"), raw);

    let mut source = format!("Yield 1{}.", "+1".repeat(254)).into_bytes();
    let id = "record-ceiling";
    let path = scratch.put("record-ceiling.source", &source);
    let tokens = scan.execute(id, &path, &source, None, raw);
    assert_eq!(tokens.bytes.len(), 2568);
    let tree = parse.execute(id, &tokens.path, &tokens.bytes, None, raw);
    assert_eq!(tree.bytes.len(), 4600);
    validate_tree(&tree.bytes, source.len(), id);
    for (id, excess) in [
        ("tape-overflow-partial", &[0][..]),
        (
            "tape-overflow-framed",
            &tokens.bytes[tokens.bytes.len() - 5..],
        ),
    ] {
        let mut oversized = tokens.bytes.clone();
        oversized.extend_from_slice(excess);
        let path = scratch.put(&format!("{id}.input"), &oversized);
        parse.execute(id, &path, &oversized, Some("B102 0 0"), raw);
    }

    source.pop();
    source.extend_from_slice(b"+1");
    let path = scratch.put("record-overflow.source", &source);
    scan.execute("record-overflow", &path, &source, Some("B101 0 0"), raw);

    for (depth, diagnostic) in [(24, None), (25, Some("B101 30 31"))] {
        let id = format!("depth-{depth}");
        let source = format!("Yield {}1{}", "(".repeat(depth), ")".repeat(depth));
        let path = scratch.put(&format!("{id}.source"), source.as_bytes());
        let tokens = scan.execute(&id, &path, source.as_bytes(), None, raw);
        let tree = parse.execute(&id, &tokens.path, &tokens.bytes, diagnostic, raw);
        if diagnostic.is_none() {
            assert_eq!(
                tree.bytes,
                tree_bytes(55, &[(1, 30, 31, 0, 0), (6, 6, 55, 1, 0)])
            );
        }
    }
}

fn unsupported_arithmetic_tokens(scratch: &Scratch, scan: &Stage, parse: &Stage, raw: &mut String) {
    for (index, spelling) in [">", "exceeds", "if", "then", "else", "true", "false"]
        .into_iter()
        .enumerate()
    {
        let id = format!("unsupported-{}", 14 + index);
        let source = format!("Yield 1 {spelling}");
        let path = scratch.put(&format!("{id}.source"), source.as_bytes());
        let tokens = scan.execute(&id, &path, source.as_bytes(), None, raw);
        let length = source.len() as u16;
        assert_eq!(
            tokens.bytes,
            tape(
                length,
                &[
                    (6, 0, 5),
                    (2, 6, 7),
                    (14 + index as u8, 8, length),
                    (0, length, length)
                ]
            )
        );
        let diagnostic = format!("B103 8 {length}");
        parse.execute(&id, &tokens.path, &tokens.bytes, Some(&diagnostic), raw);
    }
    let source = b"Yield 1 true @";
    let id = "lexical-before-unsupported";
    let path = scratch.put("lexical-before-unsupported.source", source);
    let tokens = scan.execute(id, &path, source, None, raw);
    parse.execute(id, &tokens.path, &tokens.bytes, Some("G006 13 14"), raw);
}

fn forged_tapes(scratch: &Scratch, parse: &Stage, raw: &mut String) {
    let valid = tape(7, &[(6, 0, 5), (2, 6, 7), (0, 7, 7)]);
    let mutate = |offset, value| {
        let mut mutated = valid.clone();
        mutated[offset] = value;
        mutated
    };
    let mut trailing = valid.clone();
    trailing.push(0);
    let malformed = [
        ("empty-tape", Vec::new()),
        ("short-header", valid[..7].to_vec()),
        ("header-only", valid[..8].to_vec()),
        ("magic", mutate(0, b'X')),
        ("version", mutate(4, 2)),
        ("profile", mutate(5, 1)),
        ("partial-record", valid[..22].to_vec()),
        ("trailing-byte", trailing),
        ("no-eof", valid[..18].to_vec()),
        ("source-ceiling", tape(2049, &[(0, 2049, 2049)])),
        ("eof-start", mutate(19, 6)),
        ("eof-end", mutate(21, 6)),
        ("early-eof", tape(7, &[(0, 7, 7), (2, 6, 7)])),
        ("duplicate-eof", tape(7, &[(0, 7, 7), (0, 7, 7)])),
        ("unknown-kind", mutate(13, 22)),
        ("unknown-error", mutate(13, 243)),
        ("zero-width", tape(7, &[(1, 6, 6), (0, 7, 7)])),
        ("reversed", tape(7, &[(1, 6, 5), (0, 7, 7)])),
        ("beyond-source", tape(7, &[(1, 6, 8), (0, 7, 7)])),
        ("overlap", tape(7, &[(6, 0, 5), (2, 4, 7), (0, 7, 7)])),
        ("wrong-keyword-width", mutate(11, 4)),
        ("wrong-operator-width", tape(7, &[(13, 0, 1), (0, 7, 7)])),
        (
            "early-lexical-error",
            tape(7, &[(240, 0, 1), (2, 6, 7), (0, 7, 7)]),
        ),
        (
            "duplicate-lexical-error",
            tape(7, &[(241, 2, 4), (242, 4, 7), (0, 7, 7)]),
        ),
        (
            "punctuation-error-width",
            tape(7, &[(240, 0, 2), (0, 7, 7)]),
        ),
        ("unicode-error-width", tape(7, &[(241, 0, 5), (0, 7, 7)])),
        ("integer-error-width", tape(7, &[(242, 0, 1), (0, 7, 7)])),
        (
            "malformed-before-lexical",
            tape(7, &[(240, 0, 1), (0, 6, 6)]),
        ),
        ("malformed-before-syntax", tape(7, &[(7, 0, 1), (0, 6, 6)])),
        (
            "malformed-before-unsupported",
            tape(7, &[(14, 0, 1), (0, 6, 6)]),
        ),
    ];
    for (name, bytes) in malformed {
        let id = format!("forged-{name}");
        let path = scratch.put(&format!("{id}.input"), &bytes);
        parse.execute(&id, &path, &bytes, Some("B102 0 0"), raw);
    }

    // Structurally valid gaps demonstrate that the parser needs only the tape grant.
    let gapped = tape(2048, &[(6, 250, 255), (2, 256, 257), (0, 2048, 2048)]);
    let path = scratch.put("forged-gapped.input", &gapped);
    let tree = parse.execute("forged-gapped", &path, &gapped, None, raw);
    assert_eq!(
        tree.bytes,
        tree_bytes(2048, &[(1, 256, 257, 0, 0), (6, 256, 257, 1, 0)])
    );
}

#[test]
fn bootstrap_pipeline_matches_reference_corpus_and_validates_tape() {
    let scratch = Scratch::new();
    let scan = Stage::build(&scratch, "scan-tape", "source", "tape");
    let parse = Stage::build(&scratch, "parse-tape", "tape", "tree");
    let mut source_rows = String::from("id\tsource_hex\ttape_hex\ttree_hex\tdiagnostic\n");
    let mut raw = String::from(
        "id\tstage_output\tnative_status\tnative_stdout_hex\tnative_stderr_hex\tnative_file_hex\tp32_yield\tp32_display_hex\tp32_file_hex\tp32_allocs\tp32_frees\tp32_loans\tp32_loan_ends\tnative_rename\tinput_file_hex\n",
    );
    let mut generated_inputs = BTreeSet::new();

    for case in cases() {
        let id = case.id.as_str();
        let source = &case.source;
        let input = scratch.put(&format!("{id}.source"), source);
        if id.starts_with("seed-") {
            assert!(
                generated_inputs.insert(source.clone()),
                "duplicate seeded case {id}"
            );
        }
        let tokens = scan.execute(id, &input, source, None, &mut raw);
        if id == "integer" {
            assert_eq!(
                tokens.bytes,
                tape(9, &[(6, 0, 5), (2, 6, 8), (7, 8, 9), (0, 9, 9)])
            );
        }
        let diagnostic = match &case.expectation {
            Expectation::Diagnostic(code, start, end) => Some(format!("{code} {start} {end}")),
            _ => None,
        };
        let tree = parse.execute(
            id,
            &tokens.path,
            &tokens.bytes,
            diagnostic.as_deref(),
            &mut raw,
        );
        match case.expectation {
            Expectation::ExactTree(expected) => assert_eq!(tree.bytes, expected, "{id}"),
            Expectation::Valid => validate_tree(&tree.bytes, source.len(), id),
            Expectation::Diagnostic(..) => assert!(tree.bytes.is_empty(), "{id}"),
        }
        writeln!(
            source_rows,
            "{id}\t{}\t{}\t{}\t{}",
            hex(source),
            hex(&tokens.bytes),
            optional_hex(&tree.bytes),
            diagnostic.as_deref().unwrap_or("-"),
        )
        .unwrap();
    }
    assert_eq!(generated_inputs.len(), 64);
    source_and_record_limits(&scratch, &scan, &parse, &mut raw);
    unsupported_arithmetic_tokens(&scratch, &scan, &parse, &mut raw);
    forged_tapes(&scratch, &parse, &mut raw);
    if let Some(path) = env::var_os("SYLE_BOOTSTRAP_NATIVE_RESULTS") {
        fs::write(path, &source_rows).unwrap();
    }
    if let Some(path) = env::var_os("SYLE_BOOTSTRAP_RAW_RESULTS") {
        fs::write(path, raw).unwrap();
    }
    if let Some(path) = env::var_os("SYLE_BOOTSTRAP_CHECKED_REFERENCE") {
        assert_eq!(
            source_rows,
            fs::read_to_string(path).unwrap(),
            "production Genesis differential receipt"
        );
    }
}
