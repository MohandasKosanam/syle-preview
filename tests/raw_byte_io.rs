//! SYL-SEC-001, SYL-EXEC-001, SYL-MEM-002 and SYL-GRAM-003.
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
    Edition, Timings, compile_edition, compile_project,
    ir::{self, Profile, Program},
};

#[path = "support/observer.rs"]
mod observer;
use observer::{ByteFile, ByteFiles, observe_resources_with_files, resources::Resources};

const SCANNER: &[u8] = include_bytes!("../examples/evolution/bootstrap/scan-bytes.syl");
const SEED: u64 = 0x031a_78d2_b46c_5e9f;
const PUNCTUATION: &[u8] = b"()+=,.[]";

struct Scratch(PathBuf);

impl Scratch {
    fn new(label: &str) -> Self {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let directory = env::temp_dir().join(format!(
            "syle byte files {label} {} {stamp}",
            std::process::id()
        ));
        fs::create_dir(&directory).unwrap();
        Self(directory)
    }

    fn put(&self, name: &str, bytes: &[u8]) -> PathBuf {
        let path = self.0.join(name);
        fs::write(&path, bytes).unwrap();
        path
    }

    fn build(&self, source: &Path, filename: &str) -> PathBuf {
        let executable = self.0.join(filename);
        let built = cli()
            .args(["build", "--edition", "evolution"])
            .arg(source)
            .arg("-o")
            .arg(&executable)
            .output()
            .unwrap();
        assert_native(&built, 0, b"", b"", "build");
        executable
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

fn assert_host_denied(output: &Output, label: &str) {
    assert!(!output.status.success(), "{label}: {output:?}");
    assert!(output.stdout.is_empty(), "{label}: {output:?}");
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("H003"),
        "{label}: {output:?}"
    );
}

fn compile(source: &[u8], profile: Profile) -> Program {
    let program = compile_edition(source, profile, Edition::Evolution, &mut Timings::default())
        .unwrap_or_else(|error| panic!("{}", error.render(Path::new("main.syl"), source)));
    program.validate().unwrap();
    program
}

fn check_observer(
    program: &Program,
    files: &mut ByteFiles,
    stdout: &[u8],
    result: &str,
    label: &str,
) -> Resources {
    let mut heap = Resources::default();
    let mut displayed = Vec::new();
    assert_eq!(
        observe_resources_with_files(program, &mut &[][..], &mut displayed, &mut heap, files),
        result,
        "{label} {:?}",
        program.profile()
    );
    assert_eq!(displayed, stdout, "{label} {:?}", program.profile());
    heap
}

fn virtual_input(key: &str, bytes: &[u8]) -> (String, ByteFile) {
    (key.into(), ByteFile::Input(bytes.to_vec()))
}

fn virtual_output(key: &str) -> (String, ByteFile) {
    (key.into(), ByteFile::Output(Vec::new()))
}

fn written<'a>(files: &'a ByteFiles, key: &str) -> &'a [u8] {
    let ByteFile::Output(bytes) = &files[key] else {
        panic!("{key} is not an output fixture");
    };
    bytes
}

fn scan_reference(bytes: &[u8]) -> (String, usize) {
    fn identifier_start(byte: u8) -> bool {
        byte.is_ascii_alphabetic() || byte == b'_'
    }

    let mut lines = String::new();
    let mut remaining = bytes;
    let mut tokens = 0;
    while let Some((&byte, tail)) = remaining.split_first() {
        let start = bytes.len() - remaining.len();
        let (kind, width) = match byte {
            b' ' | b'\t' | b'\n' => {
                remaining = tail;
                continue;
            }
            b'\r' if tail.starts_with(b"\n") => {
                remaining = &tail[1..];
                continue;
            }
            byte if identifier_start(byte) => (
                "identifier",
                1 + tail
                    .iter()
                    .take_while(|&&byte| identifier_start(byte) || byte.is_ascii_digit())
                    .count(),
            ),
            b'0'..=b'9' => (
                "decimal",
                1 + tail.iter().take_while(|b| b.is_ascii_digit()).count(),
            ),
            byte if PUNCTUATION.contains(&byte) => ("punctuation", 1),
            _ => ("unsupported", 1),
        };
        writeln!(lines, "{kind} {start} {}", start + width).unwrap();
        tokens += 1;
        remaining = &remaining[width..];
    }
    (lines, tokens)
}

fn next_word(state: &mut u64) -> u64 {
    // SplitMix64 keeps the corpus identical across hosts and Rust versions.
    *state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let mut value = *state;
    value = (value ^ (value >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    value = (value ^ (value >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    value ^ (value >> 31)
}

#[test]
fn bootstrap_scanner_matches_independent_byte_spans() {
    let scratch = Scratch::new("scanner");
    fs::create_dir(scratch.0.join("data")).unwrap();
    let executable = scratch.build(&scratch.put("scanner.syl", SCANNER), "scanner.exe");
    let semantic = compile(SCANNER, Profile::P32);
    let mut split_words = vec![b'_'; 65];
    split_words.extend_from_slice(b"ab9 \t");
    split_words.extend([b'7'; 70]);
    let mut split_crlf = vec![b' '; 63];
    split_crlf.extend_from_slice(b"\r\n_8\r[a]9\xFF\0\r");
    let curated = [
        ("empty", vec![], ""),
        (
            "split-words",
            split_words,
            "identifier 0 68\ndecimal 70 140\n",
        ),
        (
            "split-crlf",
            split_crlf,
            concat!(
                "identifier 65 67\nunsupported 67 68\n",
                "punctuation 68 69\nidentifier 69 70\npunctuation 70 71\n",
                "decimal 71 72\nunsupported 72 73\nunsupported 73 74\nunsupported 74 75\n"
            ),
        ),
    ];

    let mut rows = String::from("id\tseed\tinput_hex\ttokens\tP64_native\tP32_observer\n");
    let mut check = |id: &str, bytes: &[u8], spans: &str, tokens: usize| {
        let relative = format!("data/{id}.bin");
        scratch.put(&relative, bytes);
        let grant = format!("entry::source={relative}");
        let count = tokens.to_string();
        let expected = format!("{spans}{count}\n");
        let native = run(&executable, &["--input", &grant]);
        assert_native(&native, 0, expected.as_bytes(), b"", id);
        let mut files = ByteFiles::from([virtual_input("entry::source", bytes)]);
        check_observer(&semantic, &mut files, spans.as_bytes(), &count, id);
        write!(rows, "{id}\t{SEED:016x}\t").unwrap();
        for byte in bytes {
            write!(rows, "{byte:02x}").unwrap();
        }
        writeln!(rows, "\t{tokens}\tPASS\tPASS").unwrap();
    };
    for (id, bytes, spans) in curated {
        assert_eq!(scan_reference(&bytes).0, spans, "manual oracle: {id}");
        check(id, &bytes, spans, spans.lines().count());
    }

    let mut state = SEED;
    let mut distinct = BTreeSet::new();
    for case in 0..64 {
        let length = 1 + (next_word(&mut state) % 160) as usize;
        let bytes: Vec<_> = (0..length)
            .map(|_| {
                let word = next_word(&mut state);
                let index = word >> 8;
                match word % 8 {
                    0 | 1 => {
                        b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ_"
                            [(index % 53) as usize]
                    }
                    2 | 3 => b'0' + (index % 10) as u8,
                    4 => b" \t\n\r"[(index % 4) as usize],
                    5 => PUNCTUATION[(index % PUNCTUATION.len() as u64) as usize],
                    _ => index as u8,
                }
            })
            .collect();
        assert!(
            distinct.insert(bytes.clone()),
            "duplicate random fixture {case}"
        );
        let (spans, tokens) = scan_reference(&bytes);
        check(&format!("seed-{case:02}"), &bytes, &spans, tokens);
    }
    assert_eq!(distinct.len(), 64);

    let mut shared_source = vec![b' '; 63];
    shared_source.extend_from_slice(b"\r\n_name = (9 + 2)\nYield _name");
    let valid = scratch.put("shared-valid.syl", &shared_source);
    let verdict = cli()
        .args(["check", "--edition", "evolution"])
        .arg(valid)
        .output()
        .unwrap();
    assert_native(&verdict, 0, b"", b"", "production-lexer valid subset");
    check(
        "shared-valid",
        &shared_source,
        concat!(
            "identifier 65 70\npunctuation 71 72\npunctuation 73 74\n",
            "decimal 74 75\npunctuation 76 77\ndecimal 78 79\npunctuation 79 80\n",
            "identifier 81 86\nidentifier 87 92\n"
        ),
        9,
    );

    let marker = shared_source.len() + 1;
    shared_source.extend_from_slice(b"\n$\n");
    let invalid = scratch.put("shared-invalid.syl", &shared_source);
    let verdict = cli()
        .args(["check", "--edition", "evolution"])
        .arg(invalid)
        .output()
        .unwrap();
    assert_eq!(verdict.status.code(), Some(1), "{verdict:?}");
    assert!(verdict.stdout.is_empty(), "{verdict:?}");
    assert!(
        String::from_utf8_lossy(&verdict.stderr).contains(&format!(
            "bytes [{marker},{}): error G006 (lexer)",
            marker + 1
        )),
        "{verdict:?}"
    );
    let (spans, tokens) = scan_reference(&shared_source);
    assert!(spans.ends_with(&format!("unsupported {marker} {}\n", marker + 1)));
    check("shared-invalid", &shared_source, &spans, tokens);

    if let Some(path) = env::var_os("SYLE_RAW_BYTE_RESULTS") {
        fs::write(path, rows).unwrap();
    }
}

#[test]
fn positional_reads_and_sequential_writes_preserve_raw_bytes() {
    const SOURCE: &[u8] = br#"Require input file source.
Require output file sink.
Require input file unused.
Function note(value: Int) returns Int
    Display value
    Return value
End function
Display "ready"
head = Read bytes from source at offset 0 up to 4096 End read
tail = Read bytes from source at offset 4096 up to 4096 End read
peek = Read bytes from source at offset note(4095) up to note(4) End read
empty = Read bytes from source at offset 2147483647 up to 0 End read
eof = Read bytes from source at offset 4113 up to 4 End read
past = Read bytes from source at offset 4114 up to 4 End read
Assert length(head) == 4096 and length(tail) == 17
Assert length(empty) == 0 and length(eof) == 0 and length(past) == 0
Assert head[0] == 0 and head[255] == 255
Assert peek[0] == 255 and peek[3] == 2
Write bytes from head to sink End write.
Write bytes from empty to sink End write
Write bytes from tail to sink End write
Read expected as Int
Assert expected == length(head) + length(tail)
Yield expected
"#;
    let input: Vec<u8> = (0..=255).cycle().take(4113).collect();
    let scratch = Scratch::new("round-trip");
    let executable = scratch.build(&scratch.put("main.syl", SOURCE), "copy.exe");
    scratch.put("input.bin", &input);
    scratch.put("unused.bin", b"no authority from undeclared keys");
    let native = cli()
        .arg("run")
        .arg(&executable)
        .args([
            "--output",
            "entry::sink=output.bin",
            "--input",
            "entry::other=unused.bin",
            "--input",
            "entry::source=input.bin",
        ])
        .stdin(Stdio::from(
            fs::File::open(scratch.put("console-input.txt", b"4113\n")).unwrap(),
        ))
        .output()
        .unwrap();
    assert_native(&native, 0, b"ready\n4095\n4\n4113\n", b"", "raw copy");
    assert_eq!(fs::read(scratch.0.join("output.bin")).unwrap(), input);

    let semantic = compile(SOURCE, Profile::P32);
    let mut files = ByteFiles::from([
        virtual_input("entry::source", &input),
        virtual_output("entry::sink"),
    ]);
    let mut heap = Resources::default();
    let mut stdout = Vec::new();
    let yield_value = observe_resources_with_files(
        &semantic,
        &mut &b"4113\n"[..],
        &mut stdout,
        &mut heap,
        &mut files,
    );
    assert_eq!(stdout, b"ready\n4095\n4\n");
    assert_eq!(yield_value, "4113");
    assert_eq!(written(&files, "entry::sink"), input);
    assert_eq!(
        heap.events.iter().filter(|(op, _)| *op == 'J').count(),
        4117
    );
    assert_eq!(heap.events.iter().filter(|(op, _)| *op == 'A').count(), 6);
    assert_eq!(heap.events.iter().filter(|(op, _)| *op == 'F').count(), 6);
}

#[test]
fn faults_keep_visible_prefixes_and_respect_the_selected_int_width() {
    const READ: &str = "Require input file source\nDisplay \"before\"\n";
    let cases = [
        ("missing", "0", "0", false, "R009", "R009"),
        ("negative-offset", "-1", "0", false, "R010", "R010"),
        ("negative-length", "0", "-1", true, "R010", "R010"),
        ("oversized", "0", "4097", true, "R010", "R010"),
        ("width", "2147483647", "1", true, "0", "R010"),
    ];
    let scratch = Scratch::new("faults");
    scratch.put("input.bin", b"ABC");
    for (id, offset, length, granted, p64, p32) in cases {
        let source = format!(
            "{READ}data = Read bytes from source at offset {offset} up to {length} End read\nYield length(data)\n"
        );
        let source_file = scratch.put(&format!("{id}.syl"), source.as_bytes());
        let executable = scratch.build(&source_file, &format!("{id}.exe"));
        let grants = granted.then_some(["--input", "entry::source=input.bin"]);
        let native = run(
            &executable,
            grants.as_ref().map_or(&[], |value| value.as_slice()),
        );
        if p64.starts_with('R') {
            assert_native(&native, 1, b"before\n", format!("{p64}\n").as_bytes(), id);
        } else {
            assert_native(&native, 0, b"before\n0\n", b"", id);
        }
        let mut files = ByteFiles::new();
        if granted {
            files.extend([virtual_input("entry::source", b"ABC")]);
        }
        let semantic = compile(source.as_bytes(), Profile::P32);
        let heap = check_observer(&semantic, &mut files, b"before\n", p32, id);
        assert!(heap.events.iter().all(|(op, _)| *op != 'A'), "{id}");
    }

    let p64_limit = format!(
        "{READ}data = Read bytes from source at offset 9223372036854775807 up to 1 End read\nYield length(data)\n"
    );
    let source_file = scratch.put("p64-overflow.syl", p64_limit.as_bytes());
    let executable = scratch.build(&source_file, "p64-overflow.exe");
    let native = run(&executable, &[]);
    assert_native(
        &native,
        1,
        b"before\n",
        b"R010\n",
        "P64 read endpoint overflow",
    );

    let allocation = format!(
        "{READ}data = Read bytes from source at offset 0 up to 2 End read\nYield length(data)\n"
    );
    let mut files = ByteFiles::from([virtual_input("entry::source", b"ABC")]);
    let mut heap = Resources::default();
    heap.fail = 1;
    let mut stdout = Vec::new();
    assert_eq!(
        observe_resources_with_files(
            &compile(allocation.as_bytes(), Profile::P32),
            &mut &[][..],
            &mut stdout,
            &mut heap,
            &mut files,
        ),
        "R006"
    );
    assert_eq!(stdout, b"before\n");
    assert!(heap.events.is_empty(), "faulting read publishes no owner");

    let write_faults = [
        ("invalid-high", "bytes = [65, 256]", "R010"),
        ("invalid-low", "bytes = [65, -1]", "R010"),
        ("assertion", "Assert false\nbytes = [65]", "R012"),
    ];
    for (id, fault, code) in write_faults {
        let source = format!(
            "Require output file sink\nDisplay \"before\"\nprefix = [0, 255]\nWrite bytes from prefix to sink End write\n{fault}\nWrite bytes from bytes to sink End write\nYield 7\n"
        );
        let source_file = scratch.put(&format!("{id}.syl"), source.as_bytes());
        let executable = scratch.build(&source_file, &format!("{id}.exe"));
        let native = run(&executable, &["--output", &format!("entry::sink={id}.bin")]);
        assert_native(&native, 1, b"before\n", format!("{code}\n").as_bytes(), id);
        assert_eq!(
            fs::read(scratch.0.join(format!("{id}.bin"))).unwrap(),
            [0, 255]
        );

        let mut files = ByteFiles::from([virtual_output("entry::sink")]);
        let semantic = compile(source.as_bytes(), Profile::P32);
        let heap = check_observer(&semantic, &mut files, b"before\n", code, id);
        assert_eq!(written(&files, "entry::sink"), [0, 255]);
        let count = |kind| heap.events.iter().filter(|(op, _)| *op == kind).count();
        assert_eq!(count('A'), count('F'), "{id}");
        assert_eq!(count('B'), count('E'), "{id}");
    }

    let source = b"Require output file sink\nbytes = newIntArray(0, 0)\nWrite bytes from bytes to sink End write\nYield 1\n";
    let executable = scratch.build(&scratch.put("empty-write.syl", source), "empty-write.exe");
    let native = run(&executable, &[]);
    assert_native(&native, 1, b"", b"R009\n", "empty write needs a grant");
    let native = run(&executable, &["--input", "entry::sink=input.bin"]);
    assert_native(&native, 1, b"", b"R009\n", "wrong-direction grant");
    let native = run(&executable, &["--output", "entry::sink=empty.bin"]);
    assert_native(&native, 0, b"1\n", b"", "authorized empty write");
    assert!(fs::read(scratch.0.join("empty.bin")).unwrap().is_empty());
    let mut files = ByteFiles::from([virtual_input("entry::sink", b"ABC")]);
    check_observer(
        &compile(source, Profile::P32),
        &mut files,
        b"",
        "R009",
        "wrong-direction grant",
    );
}

#[test]
fn module_claims_bind_at_the_declaration_site_in_generic_specializations() {
    const ROOT: &[u8] = br#"Import "pkg/transfer.syl" as transfer
Require input file source
Require output file sink
own = Read bytes from source at offset 0 up to 1 End read
Write bytes from own to sink End write
first = transfer::copy(7)
second = transfer::copy(false)
Yield own[0] + first + second
"#;
    const MODULE: &[u8] = br#"Require input file source
Require output file sink
Function write(bytes: borrow Array<Int>) returns Int
    Write bytes from bytes to sink End write
    Return bytes[0]
End function
Export Function copy<T>(marker: T) returns Int
    data = Read bytes from source at offset 0 up to 1 End read
    Return write(data)
End function
"#;
    let scratch = Scratch::new("module-scope");
    fs::create_dir(scratch.0.join("pkg")).unwrap();
    scratch.put("pkg/transfer.syl", MODULE);
    scratch.put("entry.bin", b"A");
    scratch.put("module.bin", b"B");
    let executable = scratch.build(&scratch.put("main.syl", ROOT), "module.exe");
    let missing = run(
        &executable,
        &[
            "--input",
            "entry::source=entry.bin",
            "--output",
            "entry::sink=early.bin",
        ],
    );
    assert_native(&missing, 1, b"", b"R009\n", "module cannot use entry grant");
    assert_eq!(fs::read(scratch.0.join("early.bin")).unwrap(), b"A");

    let native = run(
        &executable,
        &[
            "--input",
            "entry::source=entry.bin",
            "--input",
            "pkg/transfer.syl::source=module.bin",
            "--output",
            "entry::sink=entry-copy.bin",
            "--output",
            "pkg/transfer.syl::sink=module-copy.bin",
        ],
    );
    assert_native(&native, 0, b"197\n", b"", "module-scoped copy");
    assert_eq!(fs::read(scratch.0.join("entry-copy.bin")).unwrap(), b"A");
    assert_eq!(fs::read(scratch.0.join("module-copy.bin")).unwrap(), b"BB");

    let program = compile_project(
        Path::new("main.syl"),
        ROOT,
        Profile::P32,
        Edition::Evolution,
        &mut Timings::default(),
        |path| {
            assert_eq!(path, "pkg/transfer.syl");
            Ok(MODULE.to_vec())
        },
    )
    .unwrap_or_else(|error| panic!("{}", error.render()));
    program.validate().unwrap();
    let keys: BTreeSet<_> = (0..program.file_capabilities().len())
        .map(|id| program.capability_key(id))
        .collect();
    assert_eq!(
        keys,
        [
            "entry::source",
            "entry::sink",
            "pkg/transfer.syl::source",
            "pkg/transfer.syl::sink"
        ]
        .map(str::to_owned)
        .into_iter()
        .collect()
    );
    let mut files = ByteFiles::from([
        virtual_input("entry::source", b"A"),
        virtual_input("pkg/transfer.syl::source", b"B"),
        virtual_output("entry::sink"),
        virtual_output("pkg/transfer.syl::sink"),
    ]);
    check_observer(&program, &mut files, b"", "197", "module-scoped copy");
    assert_eq!(written(&files, "entry::sink"), b"A");
    assert_eq!(written(&files, "pkg/transfer.syl::sink"), b"BB");
}

#[test]
fn launcher_rejects_invalid_grants_before_running_the_image() {
    let scratch = Scratch::new("host-grants");
    let executable = scratch.build(&scratch.put("main.syl", b"Yield 7\n"), "trusted image.exe");
    scratch.put("input.bin", b"input");
    scratch.put("existing.bin", b"unchanged");
    let cases: [(&str, &[&str]); 7] = [
        (
            "duplicate keys",
            &[
                "--input",
                "entry::same=input.bin",
                "--output",
                "entry::same=uncreated.bin",
            ],
        ),
        (
            "duplicate paths",
            &[
                "--output",
                "entry::first=uncreated.bin",
                "--output",
                "entry::other=uncreated.bin",
            ],
        ),
        (
            "missing input before output",
            &[
                "--output",
                "entry::sink=uncreated.bin",
                "--input",
                "entry::source=missing.bin",
            ],
        ),
        ("existing file", &["--output", "entry::sink=existing.bin"]),
        ("upward path", &["--output", "entry::sink=../uncreated.bin"]),
        (
            "missing parent",
            &["--output", "entry::sink=missing/uncreated.bin"],
        ),
        ("malformed key", &["--output", "entry::Sink=uncreated.bin"]),
    ];
    for (id, grants) in cases {
        assert_host_denied(&run(&executable, grants), id);
        assert!(!scratch.0.join("uncreated.bin").exists(), "{id}");
    }
    fs::hard_link(scratch.0.join("input.bin"), scratch.0.join("alias.bin")).unwrap();
    assert_host_denied(
        &run(
            &executable,
            &[
                "--input",
                "entry::first=input.bin",
                "--input",
                "entry::second=alias.bin",
            ],
        ),
        "alternate physical identity",
    );
    assert_eq!(
        fs::read(scratch.0.join("existing.bin")).unwrap(),
        b"unchanged"
    );
    let valid = run(&executable, &["--output", "entry::unused=unused.bin"]);
    assert_native(&valid, 0, b"7\n", b"", "unreferenced grant");
    assert!(fs::read(scratch.0.join("unused.bin")).unwrap().is_empty());
}
