use std::{
    collections::BTreeMap,
    fs, io,
    path::{Path, PathBuf},
    process::Command,
};

use syle::{
    Edition, Timings, compile_edition, compile_project, formatter,
    ir::{Profile, Program},
    same_meaning,
};

fn compile(source: &str, edition: Edition, profile: Profile) -> Program {
    compile_edition(source.as_bytes(), profile, edition, &mut Timings::default()).unwrap()
}

#[test]
fn canonical_surface_preservation() {
    let cases = [
        (
            Edition::Genesis,
            "  Let   left be  7\t right=5\r\n\r\n Yield if left exceeds right then left else 0  ",
            "Let left be 7\nright = 5\n\nYield if left exceeds right then left else 0\n",
        ),
        (
            Edition::Genesis,
            "n=-9  q=n/2. Yield q.",
            "n = -9\nq = n / 2.\nYield q.\n",
        ),
        (
            Edition::Evolution,
            "Function add(a:Int,b:Int) returns Int Return a+b End function Yield add(7,5)",
            "Function add(a: Int, b: Int) returns Int\n    Return a + b\nEnd function\nYield add(7, 5)\n",
        ),
        (
            Edition::Evolution,
            "x=0 While x<3 do If x==1 then Set x to x plus 1 else Set x to x+1 End if End while Yield x",
            "x = 0\nWhile x < 3 do\n    If x == 1 then\n        Set x to x plus 1\n    else\n        Set x to x + 1\n    End if\nEnd while\nYield x\n",
        ),
        (
            Edition::Evolution,
            r#"message="é  // # /* \"q\" \\ \n"   Display  message Yield 0"#,
            "message = \"é  // # /* \\\"q\\\" \\\\ \\n\"\nDisplay message\nYield 0\n",
        ),
        (
            Edition::Evolution,
            "x= - 7 y=-8 Yield x-y",
            "x = - 7\ny = -8\nYield x - y\n",
        ),
        (
            Edition::Evolution,
            "For=1 Repeat=2 Display For+Repeat Yield 0",
            "For = 1\nRepeat = 2\nDisplay For + Repeat\nYield 0\n",
        ),
    ];
    for (edition, input, expected) in cases {
        let formatted = formatter::format_unit(input.as_bytes(), edition, true).unwrap();
        assert_eq!(formatted, expected, "{input}");
        assert_eq!(
            formatter::format_unit(formatted.as_bytes(), edition, true).unwrap(),
            formatted
        );
        for profile in [Profile::P32, Profile::P64] {
            assert!(same_meaning(
                &compile(input, edition, profile),
                &compile(&formatted, edition, profile)
            ));
        }
    }
}

fn evidence_dir(name: &str) -> Option<PathBuf> {
    std::env::var_os("SYLE_FORMATTER_EVIDENCE").map(|path| {
        let directory = PathBuf::from(path).join(name);
        fs::create_dir(&directory).unwrap();
        directory
    })
}

fn record_pair(directory: Option<&Path>, id: usize, original: &[u8], formatted: &[u8]) {
    if let Some(directory) = directory {
        for (suffix, bytes) in [("before", original), ("after", formatted)] {
            let path = directory.join(format!("{id:05}.{suffix}"));
            let mut file = fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(path)
                .unwrap();
            use std::io::Write;
            file.write_all(bytes).unwrap();
        }
    }
}

fn collect(dir: &Path, out: &mut Vec<PathBuf>) {
    if !dir.exists() {
        return;
    }
    for item in fs::read_dir(dir).unwrap() {
        let item = item.unwrap();
        let name = item.path();
        if item.file_type().unwrap().is_dir() {
            collect(&name, out);
        } else if name.extension().is_some_and(|e| e == "syl") {
            out.push(name);
        }
    }
}

fn compare_unit(
    path: &Path,
    edition: Edition,
    source: &[u8],
    formatted: &[u8],
    entry: bool,
    profile: Profile,
) -> Result<bool, String> {
    if edition == Edition::Genesis {
        let before = match compile_edition(source, profile, edition, &mut Timings::default()) {
            Ok(program) => program,
            Err(error) => {
                let other = compile_edition(formatted, profile, edition, &mut Timings::default())
                    .unwrap_err();
                assert_eq!(error.code, other.code);
                return Ok(false);
            }
        };
        let after = compile_edition(formatted, profile, edition, &mut Timings::default())
            .map_err(|e| e.render(path, formatted))?;
        return if same_meaning(&before, &after) {
            Ok(true)
        } else {
            Err("canonical Genesis instructions changed".into())
        };
    }
    let name = path.file_name().unwrap().to_str().unwrap();
    let synthetic = path.with_file_name("<format-corpus>");
    let root = if entry { path } else { &synthetic };
    let module_source = format!("Import \"{name}\" as corpus_module\nYield 0\n");
    let first = if entry {
        source
    } else {
        module_source.as_bytes()
    };
    let second = if entry {
        formatted
    } else {
        module_source.as_bytes()
    };
    let mut snapshots = BTreeMap::new();
    let parent = path.parent().unwrap();
    let before = compile_project(
        root,
        first,
        profile,
        edition,
        &mut Timings::default(),
        |requested| {
            if !entry && requested == name {
                return Ok(source.to_vec());
            }
            let data = fs::read(parent.join(requested))?;
            snapshots.insert(requested.to_owned(), data.clone());
            Ok(data)
        },
    );
    let after = compile_project(
        root,
        second,
        profile,
        edition,
        &mut Timings::default(),
        |requested| {
            if !entry && requested == name {
                return Ok(formatted.to_vec());
            }
            snapshots
                .get(requested)
                .cloned()
                .ok_or_else(|| io::Error::other("missing snapshot"))
        },
    );
    match (before, after) {
        (Ok(a), Ok(b)) if same_meaning(&a, &b) => Ok(true),
        (Ok(_), Ok(_)) => Err("canonical project changed".into()),
        (Err(a), Err(b)) if a.diagnostic.code == b.diagnostic.code => Ok(false),
        (a, b) => Err(format!("different project admission: {a:?} vs {b:?}")),
    }
}

#[test]
fn retained_source_corpus() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();
    collect(&root.join("examples"), &mut files);
    collect(&root.join("library"), &mut files);
    files.sort();
    let evidence = evidence_dir("corpus");
    let mut formatted_files = 0;
    let mut verified_profiles = 0;
    let mut rejected_profiles = 0;
    let mut invalid_syntax = 0;
    for file in files {
        let relative = file.strip_prefix(root).unwrap();
        // Decimal is a separately selected revision. This task covers frozen
        // Genesis and ordinary Evolution, including their archived source.
        if relative
            .components()
            .any(|name| name.as_os_str() == "decimal")
        {
            continue;
        }
        let edition =
            if relative.starts_with("examples/evolution") || relative.starts_with("library") {
                Edition::Evolution
            } else {
                Edition::Genesis
            };
        let original = fs::read(&file).unwrap();
        let (formatted, entry) = match formatter::format_unit(&original, edition, true) {
            Ok(value) => (value, true),
            Err(error) if edition == Edition::Evolution => {
                match formatter::format_unit(&original, edition, false) {
                    Ok(value) => (value, false),
                    Err(_) => {
                        for profile in [Profile::P32, Profile::P64] {
                            for role in [true, false] {
                                assert!(
                                    !compare_unit(
                                        &file, edition, &original, &original, role, profile
                                    )
                                    .unwrap(),
                                    "formatter refused accepted source {}",
                                    relative.display()
                                );
                            }
                        }
                        invalid_syntax += 1;
                        eprintln!(
                            "FORMAT_SYNTAX_REJECTION\t{}\t{}",
                            relative.display(),
                            error.code
                        );
                        continue;
                    }
                }
            }
            Err(error) => {
                for profile in [Profile::P32, Profile::P64] {
                    assert!(
                        !compare_unit(&file, edition, &original, &original, true, profile).unwrap(),
                        "formatter refused accepted source {}",
                        relative.display()
                    );
                }
                invalid_syntax += 1;
                eprintln!(
                    "FORMAT_SYNTAX_REJECTION\t{}\t{}",
                    relative.display(),
                    error.code
                );
                continue;
            }
        };
        let again = formatter::format_unit(formatted.as_bytes(), edition, entry).unwrap();
        assert_eq!(again, formatted, "not idempotent: {}", relative.display());
        formatted_files += 1;
        record_pair(
            evidence.as_deref(),
            formatted_files,
            &original,
            formatted.as_bytes(),
        );
        for profile in [Profile::P32, Profile::P64] {
            match compare_unit(
                &file,
                edition,
                &original,
                formatted.as_bytes(),
                entry,
                profile,
            ) {
                Ok(true) => {
                    verified_profiles += 1;
                    eprintln!("FORMAT_PROFILE\t{formatted_files}\t{profile:?}\tACCEPT");
                }
                Ok(false) => {
                    rejected_profiles += 1;
                    eprintln!("FORMAT_PROFILE\t{formatted_files}\t{profile:?}\tREJECT");
                }
                Err(error) => panic!("{} {profile:?}: {error}", relative.display()),
            }
        }
        eprintln!(
            "FORMAT_SOURCE\t{formatted_files}\t{}\t{}\t{}",
            relative.display(),
            original.len(),
            formatted.len()
        );
    }
    assert!(formatted_files >= 300);
    assert!(verified_profiles >= 550);
    eprintln!(
        "FORMAT_TOTAL\t{formatted_files}\t{verified_profiles}\t{rejected_profiles}\t{invalid_syntax}"
    );
}

#[test]
fn formatting_limits_and_original_diagnostics() {
    for (edition, source) in [
        (Edition::Genesis, "Yield 01"),
        (Edition::Genesis, "Yield 1 // comment"),
        (Edition::Evolution, "Yield 1 # comment"),
        (Edition::Evolution, "Yield 1 /* comment */"),
        (Edition::Evolution, "While true do Yield 0"),
        (
            Edition::Evolution,
            "Function f(x: Int) returns Int Return x Yield 0",
        ),
    ] {
        let before = compile_edition(
            source.as_bytes(),
            Profile::P64,
            edition,
            &mut Timings::default(),
        )
        .unwrap_err();
        let error = formatter::format_unit(source.as_bytes(), edition, true).unwrap_err();
        assert_eq!(
            (error.code, error.span),
            (before.code, before.span),
            "{source}"
        );
    }
    let exact_source = " ".repeat(syle::source::MAX_BYTES - 7) + "Yield 0";
    assert_eq!(
        formatter::format_unit(exact_source.as_bytes(), Edition::Genesis, true).unwrap(),
        "Yield 0\n"
    );
    assert_eq!(
        formatter::format_unit((exact_source + " ").as_bytes(), Edition::Genesis, true)
            .unwrap_err()
            .code,
        "C001"
    );

    let nested = "If true then ".repeat(48) + "Display 1 " + &"End if ".repeat(48) + "Yield 0";
    let canonical = formatter::format_unit(nested.as_bytes(), Edition::Evolution, true).unwrap();
    assert_eq!(
        formatter::format_unit(canonical.as_bytes(), Edition::Evolution, true).unwrap(),
        canonical
    );
    assert_eq!(
        formatter::format_unit(
            ("If true then ".repeat(49) + "Display 1 " + &"End if ".repeat(49) + "Yield 0")
                .as_bytes(),
            Edition::Evolution,
            true
        )
        .unwrap_err()
        .code,
        "C001"
    );
    let expanded = "If true then ".repeat(48)
        + &"Display 0 ".repeat(12_000)
        + &"End if ".repeat(48)
        + "Yield 0";
    assert_eq!(
        formatter::format_unit(expanded.as_bytes(), Edition::Evolution, true)
            .unwrap_err()
            .code,
        "C001"
    );
    let text = "Display \"".to_owned() + &"x".repeat(65_536) + "\" Yield 0";
    let canonical = formatter::format_unit(text.as_bytes(), Edition::Evolution, true).unwrap();
    assert!(canonical.contains(&"x".repeat(65_536)));
    let negative = "x=-2147483648 Yield x";
    let formatted = formatter::format_unit(negative.as_bytes(), Edition::Evolution, true).unwrap();
    assert!(same_meaning(
        &compile(negative, Edition::Evolution, Profile::P32),
        &compile(&formatted, Edition::Evolution, Profile::P32)
    ));
}

#[test]
#[cfg(windows)]
fn cli_check_write_and_invalid_refusal() {
    let scratch = std::env::temp_dir().join(format!("syle-fmt-test-{}", std::process::id()));
    fs::create_dir(&scratch).unwrap();
    let cli = env!("CARGO_BIN_EXE_syle");
    let source = scratch.join("main.syl");
    let original = b"x=7 y=5 Yield x+y";
    fs::write(&source, original).unwrap();
    let run = |flags: &[&str]| {
        Command::new(cli)
            .arg("fmt")
            .args(flags)
            .arg(&source)
            .output()
            .unwrap()
    };
    let check = run(&["--check"]);
    assert_eq!(check.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&check.stderr).contains("FMT001"));
    assert_eq!(fs::read(&source).unwrap(), original);
    let written = run(&[]);
    assert!(
        written.status.success(),
        "{}",
        String::from_utf8_lossy(&written.stderr)
    );
    assert_eq!(fs::read(&source).unwrap(), b"x = 7\ny = 5\nYield x + y\n");
    let time = fs::metadata(&source).unwrap().modified().unwrap();
    assert!(run(&["--check"]).status.success());
    assert!(run(&[]).status.success());
    assert_eq!(fs::metadata(&source).unwrap().modified().unwrap(), time);

    for invalid in [
        b"Yield unknown".as_slice(),
        b"Yield true".as_slice(),
        b"Yield 7 // comment".as_slice(),
    ] {
        fs::write(&source, invalid).unwrap();
        for flags in [&[][..], &["--check"][..]] {
            assert!(!run(flags).status.success());
            assert_eq!(fs::read(&source).unwrap(), invalid);
        }
    }

    // Refuse collateral writes through hard links, readonly sources, and
    // alternate stream names. No system policy is changed for these probes.
    fs::write(&source, original).unwrap();
    let alias = scratch.join("alias.syl");
    fs::hard_link(&source, &alias).unwrap();
    assert!(!run(&[]).status.success());
    assert_eq!(fs::read(&source).unwrap(), original);
    assert_eq!(fs::read(&alias).unwrap(), original);
    fs::remove_file(alias).unwrap();
    let original_permissions = fs::metadata(&source).unwrap().permissions();
    let mut permissions = original_permissions.clone();
    permissions.set_readonly(true);
    fs::set_permissions(&source, permissions.clone()).unwrap();
    assert!(!run(&[]).status.success());
    assert_eq!(fs::read(&source).unwrap(), original);
    fs::set_permissions(&source, original_permissions).unwrap();
    let stream = PathBuf::from(format!("{}:hidden.syl", source.display()));
    fs::write(&stream, original).unwrap();
    let denied = Command::new(cli).arg("fmt").arg(&stream).output().unwrap();
    assert!(!denied.status.success());
    assert_eq!(fs::read(&stream).unwrap(), original);
    assert_eq!(fs::read(&source).unwrap(), original);
    fs::remove_file(stream).unwrap();

    fs::write(&source, b"Import \"rules.syl\" as r Yield r::add(5)").unwrap();
    let rules = scratch.join("rules.syl");
    fs::write(
        &rules,
        b"Export Function add(n:Int) returns Int Return n+1 End function",
    )
    .unwrap();
    let native = |path: &Path, command: &str, extra: &[&str]| {
        Command::new(cli)
            .arg(command)
            .args(["--edition", "evolution"])
            .arg(path)
            .args(extra)
            .output()
            .unwrap()
    };
    let before = scratch.join("before.exe");
    let after = scratch.join("after.exe");
    assert!(
        native(&source, "build", &["-o", before.to_str().unwrap()])
            .status
            .success()
    );
    let formatted = native(&rules, "fmt", &[]);
    assert!(
        formatted.status.success(),
        "{}",
        String::from_utf8_lossy(&formatted.stderr)
    );
    let formatted = native(&source, "fmt", &[]);
    assert!(
        formatted.status.success(),
        "{}",
        String::from_utf8_lossy(&formatted.stderr)
    );
    assert!(native(&source, "fmt", &["--check"]).status.success());
    assert!(native(&rules, "fmt", &["--check"]).status.success());
    assert!(
        native(&source, "build", &["-o", after.to_str().unwrap()])
            .status
            .success()
    );
    for exe in [before, after] {
        let output = Command::new(exe).output().unwrap();
        assert_eq!(output.status.code(), Some(0));
        assert_eq!(output.stdout, b"6\n");
        assert!(output.stderr.is_empty());
    }
    assert!(fs::read_dir(&scratch).unwrap().all(|entry| {
        !entry
            .unwrap()
            .file_name()
            .to_string_lossy()
            .starts_with(".syle-fmt-")
    }));
    fs::remove_dir_all(scratch).unwrap();
}

fn escaped_source(text: &str) -> Vec<u8> {
    if text == "<empty>" {
        Vec::new()
    } else if let Some(hex) = text.strip_prefix("raw hex ") {
        hex.split_whitespace()
            .map(|x| u8::from_str_radix(x, 16).unwrap())
            .collect()
    } else {
        text.replace("\\r", "\r")
            .replace("\\n", "\n")
            .replace("\\t", "\t")
            .into_bytes()
    }
}

#[test]
fn historical_fixture_ledgers_preserve_canonical_ir() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let files = [
        "genesis",
        "evolution",
        "control-flow",
        "io",
        "functions",
        "ownership",
        "borrowing",
        "arrays",
        "exclusive-borrowing",
        "runtime-arrays",
        "for-each",
        "aggregation",
        "indexed-traversal",
        "records",
        "text-operations",
        "advanced-algorithms",
        "computational-equivalence",
    ];
    let evidence = evidence_dir("ledger");
    let mut case_index = 0;
    let mut accepted = 0;
    let mut rejected = 0;
    for name in files {
        let table = fs::read_to_string(root.join(format!("tests/data/{name}.tsv"))).unwrap();
        for row in table.lines().skip(1) {
            let fields = row.split('\t').collect::<Vec<_>>();
            let id = fields[0];
            let (edition, source) = match name {
                "genesis" => (Edition::Genesis, escaped_source(fields[7])),
                "control-flow" | "evolution" => (
                    if fields[1] == "genesis" {
                        Edition::Genesis
                    } else {
                        Edition::Evolution
                    },
                    escaped_source(fields[6]),
                ),
                _ => (
                    if fields[1] == "genesis" {
                        Edition::Genesis
                    } else {
                        Edition::Evolution
                    },
                    match fields[2].strip_prefix('@') {
                        Some(file) => {
                            fs::read(root.join(format!("examples/evolution/{file}.syl"))).unwrap()
                        }
                        None => fields[2].as_bytes().to_vec(),
                    },
                ),
            };
            let formatted = formatter::format_unit(&source, edition, true);
            case_index += 1;
            if let Ok(value) = &formatted {
                record_pair(evidence.as_deref(), case_index, &source, value.as_bytes());
            }
            eprintln!(
                "FORMAT_LEDGER_SOURCE\t{case_index}\t{name}\t{id}\t{}",
                formatted.is_ok()
            );
            for profile in [Profile::P32, Profile::P64] {
                match compile_edition(&source, profile, edition, &mut Timings::default()) {
                    Ok(before) => {
                        let formatted = formatted
                            .as_ref()
                            .unwrap_or_else(|e| panic!("{name}/{id} {profile:?}: {e:?}"));
                        assert_eq!(
                            formatter::format_unit(formatted.as_bytes(), edition, true).unwrap(),
                            *formatted,
                            "{id}"
                        );
                        let after = compile(formatted, edition, profile);
                        assert!(same_meaning(&before, &after), "{name}/{id} {profile:?}");
                        accepted += 1;
                        eprintln!("FORMAT_LEDGER_PROFILE\t{case_index}\t{profile:?}\tACCEPT");
                    }
                    Err(original) => {
                        match &formatted {
                            Ok(formatted) => {
                                let after = compile_edition(
                                    formatted.as_bytes(),
                                    profile,
                                    edition,
                                    &mut Timings::default(),
                                )
                                .unwrap_err();
                                assert_eq!(original.code, after.code, "{name}/{id} {profile:?}");
                            }
                            Err(error) => {
                                assert_eq!(
                                    (original.code, original.span),
                                    (error.code, error.span),
                                    "{name}/{id} {profile:?}"
                                );
                            }
                        }
                        rejected += 1;
                        eprintln!(
                            "FORMAT_LEDGER_PROFILE\t{case_index}\t{profile:?}\tREJECT:{}",
                            original.code
                        );
                    }
                }
            }
        }
    }
    eprintln!("FORMAT_LEDGER_TOTAL\t{accepted}\t{rejected}");
    assert!(accepted > 1000 && rejected > 100);
}

#[test]
#[cfg(windows)]
fn native_runtime_preserves_results_effects_and_faults() {
    use std::{io::Write, process::Stdio};
    let scratch = std::env::temp_dir().join(format!("syle-fmt-native-{}", std::process::id()));
    fs::create_dir(&scratch).unwrap();
    let cli = env!("CARGO_BIN_EXE_syle");
    let cases = [
        (
            "genesis",
            "Let left be 7 right=5 Yield if left plus right exceeds 10 then left plus right else 0",
            "",
            "12\n",
            "",
            0,
        ),
        (
            "genesis",
            "left=7 right=5 Yield if left+right>10 then left+right else 0",
            "",
            "12\n",
            "",
            0,
        ),
        (
            "genesis",
            "Yield 9007199254740993 plus 2",
            "",
            "9007199254740995\n",
            "",
            0,
        ),
        (
            "evolution",
            "total=0 While total<5 do Increase total by 1 End while Yield total",
            "",
            "5\n",
            "",
            0,
        ),
        (
            "evolution",
            "Function f(n:Int) returns Int Return if n<=1 then 1 else n*f(n-1) End function Yield f(5)",
            "",
            "120\n",
            "",
            0,
        ),
        (
            "evolution",
            "Function show(text:borrow Text) returns Int Display text Return 0 End function message=\"é // #\" code=show(message) Display message Yield code",
            "",
            "é // #\né // #\n0\n",
            "",
            0,
        ),
        (
            "evolution",
            "Read amount as Int Display amount Yield amount*2",
            "21\n",
            "21\n42\n",
            "",
            0,
        ),
        (
            "evolution",
            "Display \"prefix\" Yield 1/0",
            "",
            "prefix\n",
            "R002\n",
            1,
        ),
    ];
    for (index, (edition, input, stdin, stdout, stderr, status)) in cases.into_iter().enumerate() {
        let src = scratch.join(format!("case-{index}.syl"));
        fs::write(&src, input).unwrap();
        for phase in ["before", "after"] {
            if phase == "after" {
                let output = Command::new(cli)
                    .args(["fmt", "--edition", edition])
                    .arg(&src)
                    .output()
                    .unwrap();
                assert!(
                    output.status.success(),
                    "{}",
                    String::from_utf8_lossy(&output.stderr)
                );
            }
            let exe = scratch.join(format!("case-{index}-{phase}.exe"));
            let built = Command::new(cli)
                .args(["build", "--edition", edition])
                .arg(&src)
                .arg("-o")
                .arg(&exe)
                .output()
                .unwrap();
            assert!(
                built.status.success(),
                "{}",
                String::from_utf8_lossy(&built.stderr)
            );
            let mut child = Command::new(exe)
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .unwrap();
            child
                .stdin
                .take()
                .unwrap()
                .write_all(stdin.as_bytes())
                .unwrap();
            let result = child.wait_with_output().unwrap();
            assert_eq!(result.status.code(), Some(status));
            assert_eq!(result.stdout, stdout.as_bytes());
            assert_eq!(result.stderr, stderr.as_bytes());
        }
        eprintln!("FORMAT_NATIVE_PAIR\t{index}\t{edition}");
    }
    fs::remove_dir_all(scratch).unwrap();
}
