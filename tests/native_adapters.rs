//! SYL-INTEROP-001, SYL-SEC-001/002, SYL-EXEC-001 and SYL-COMP-002.
//! Compiled C fixtures exercise the real Windows CLI, static boundary and ABI.

#![cfg(all(windows, target_arch = "x86_64"))]

use std::{
    env,
    fmt::Write as _,
    fs,
    io::Write as _,
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
    time::{SystemTime, UNIX_EPOCH},
};

use syle::{Edition, Timings, compile_project, ir};

#[path = "../src/msvc.rs"]
mod msvc;
#[path = "support/observer.rs"]
mod observer;

const BOUND: &str = r#"External Function bound() returns Int From "alpha" symbol "syle_ext_bound" ABI "windows-x64-c-v1" End external."#;
const FIVE: &str = r#"Export External Function five(a:Int,b:Int,c:Int,d:Int,e:Int) returns Int From "zeta" symbol "syle_ext_five" ABI "windows-x64-c-v1" End external"#;
const EIGHT: &str = r#"Export External Function eight(a:Int,b:Int,c:Int,d:Int,e:Int,f:Int,g:Int,h:Int) returns Int From "zeta" symbol "syle_ext_eight" ABI "windows-x64-c-v1" End external"#;
const TURN: &str = r#"Export External Function turn(a:Int) returns Int From "zeta" symbol "syle_ext_turn" ABI "windows-x64-c-v1" End external"#;
const ALPHA: &str = "alpha=objects/alpha.obj";
const ZETA: &str = "zeta=objects/zeta.obj";
const IMAGE: &str = "native observation.exe";

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = env::temp_dir().join(format!(
            "Syle native adapters {} {stamp}",
            std::process::id()
        ));
        fs::create_dir(&root).unwrap();
        fs::create_dir_all(root.join("project/objects")).unwrap();
        Self(root)
    }

    fn project(&self) -> PathBuf {
        self.0.join("project")
    }

    fn write(&self, file: &str, bytes: impl AsRef<[u8]>) {
        fs::write(self.project().join(file), bytes).unwrap();
    }

    fn cli(&self, verb: &str, edition: &str, source: &str) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_syle"));
        command
            .current_dir(&self.0)
            .env_remove("SYLE_TIMINGS")
            .args([verb, "--edition", edition])
            .arg(self.project().join(source));
        command
    }

    fn build_command(&self, source: &str, grants: &[&str]) -> Command {
        let mut command = self.cli("build", "evolution", source);
        command.arg("-o").arg(self.project().join(IMAGE));
        for grant in grants {
            command.args(["--adapter", grant]);
        }
        command
    }

    fn build(&self, source: &str, grants: &[&str]) -> Output {
        self.build_command(source, grants).output().unwrap()
    }

    fn assert_no_stage(&self) {
        assert!(fs::read_dir(self.project()).unwrap().all(|entry| {
            !entry
                .unwrap()
                .file_name()
                .to_string_lossy()
                .starts_with(".syle-build-")
        }));
    }

    fn assert_rejected_build(&self, source: &str, grants: &[&str], status: i32, code: &str) {
        let output = self.build(source, grants);
        rejected(&output, status, code);
        assert!(!self.project().join(IMAGE).exists(), "{output:?}");
        self.assert_no_stage();
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn compile_object(scratch: &Scratch, name: &str, source: &str) {
    let cl = msvc::tool_dir("cl.exe").unwrap().join("cl.exe");
    let headers = cl.ancestors().nth(4).unwrap().join("include");
    scratch.write(&format!("objects/{name}.c"), source);
    let output = Command::new(&cl)
        .current_dir(scratch.project().join("objects"))
        .env_remove("CL")
        .env_remove("_CL_")
        .args([
            "/nologo", "/c", "/O1", "/Zl", "/GS", "/Gy", "/W4", "/WX", "/X", "/I",
        ])
        .arg(headers)
        .arg(format!("/Fo{name}.obj"))
        .arg(format!("{name}.c"))
        .output()
        .unwrap();
    assert!(output.status.success(), "MSVC {name}: {output:?}");
}

fn sha256(path: &Path) -> String {
    // Verify the CLI receipt with Windows' independent hash utility.
    let certutil = PathBuf::from(env::var_os("SystemRoot").unwrap()).join("System32/certutil.exe");
    let output = Command::new(certutil)
        .arg("-hashfile")
        .arg(path)
        .arg("SHA256")
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(|line| line.split_ascii_whitespace().collect::<String>())
        .find(|line| line.len() == 64 && line.bytes().all(|byte| byte.is_ascii_hexdigit()))
        .unwrap_or_else(|| panic!("missing SHA-256 digest: {output:?}"))
        .to_ascii_lowercase()
}

fn rejected(output: &Output, status: i32, code: &str) -> String {
    assert_eq!(output.status.code(), Some(status), "{output:?}");
    assert!(output.stdout.is_empty(), "{output:?}");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains(code), "{code}: {output:?}");
    assert!(!stderr.contains("staged=adapter-"), "{output:?}");
    stderr.into_owned()
}

fn execute(scratch: &Scratch, input: &[u8]) -> Output {
    let mut child = Command::new(scratch.project().join(IMAGE))
        .current_dir(&scratch.0)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(input).unwrap();
    child.wait_with_output().unwrap()
}

fn input(mode: i64, lanes: &[i64; 8]) -> String {
    let mut input = format!("{mode}\n");
    for lane in lanes {
        writeln!(&mut input, "{lane}").unwrap();
    }
    input
}

fn hex(bytes: &[u8]) -> String {
    if bytes.is_empty() {
        return "-".into();
    }
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn process_result(status: i32, stdout: &[u8], stderr: &[u8]) -> String {
    format!(
        "exit={status} stdout={} stderr={}",
        hex(stdout),
        hex(stderr)
    )
}

fn runtime_observation(
    scratch: &Scratch,
    rows: &mut String,
    id: &str,
    input: &str,
    expected: (i32, &str, &str),
) {
    let observed = execute(scratch, input.as_bytes());
    assert_eq!(
        observed.status.code(),
        Some(expected.0),
        "{id}: {observed:?}"
    );
    assert_eq!(observed.stdout, expected.1.as_bytes(), "{id}: {observed:?}");
    assert_eq!(observed.stderr, expected.2.as_bytes(), "{id}: {observed:?}");
    let expected = process_result(expected.0, expected.1.as_bytes(), expected.2.as_bytes());
    let actual = process_result(
        observed.status.code().unwrap(),
        &observed.stdout,
        &observed.stderr,
    );
    writeln!(
        rows,
        "{id}\tevolution\tP64\tWindows native execution\t{}\t{expected}\t{actual}\tPASS",
        hex(input.as_bytes())
    )
    .unwrap();
}

fn generated_lanes(seed: u64) -> [i64; 8] {
    let mut state = seed ^ 0x9e37_79b9_7f4a_7c15;
    std::array::from_fn(|_| {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (state >> 16) as i64 - (1_i64 << 47)
    })
}

fn dot(values: &[i64], weights: &[i64]) -> i64 {
    assert_eq!(values.len(), weights.len());
    let result: i128 = values
        .iter()
        .zip(weights)
        .map(|(&value, &weight)| i128::from(value) * i128::from(weight))
        .sum();
    i64::try_from(result).unwrap()
}

#[test]
fn win64_native_calls_agree_with_sixty_four_independent_sequences() {
    let scratch = Scratch::new();
    scratch.write("lanes.syl", format!("{FIVE}\n{EIGHT}\n{TURN}\n"));
    scratch.write(
        "main.syl",
        format!(
            r#"Import "lanes.syl" as lanes
Define expression scaled version 1 "the scaled value of {{value}}" using lanes::turn(value) End expression
Use expression scaled version 1
{BOUND}
Function note(value:Int) returns Int
    Display value
    Return value
End function
Function callAtDepth(level:Int) returns Int
    Return if level == 1 then bound() else callAtDepth(level - 1)
End function
Read mode as Int
Read a as Int
Read b as Int
Read c as Int
Read d as Int
Read e as Int
Read f as Int
Read g as Int
Read h as Int
Display callAtDepth(if mode == 2 then {next} else {limit})
Display lanes::five(note(a),note(b),note(c),note(d),note(e))
Display the scaled value of note(h)
Yield if mode == 1 then lanes::eight(note(a),note(b),note(c),note(d),1 / (e-e),note(f),note(g),note(h))
    else lanes::eight(note(a),note(b),note(c),note(d),note(e),note(f),note(g),note(h))
"#,
            limit = ir::MAX_CALL_DEPTH,
            next = ir::MAX_CALL_DEPTH + 1,
        ),
    );
    compile_object(
        &scratch,
        "alpha",
        include_str!("support/native_adapter_bound.c"),
    );
    compile_object(
        &scratch,
        "zeta",
        include_str!("support/native_adapter_lanes.c"),
    );

    // Grants arrive in reverse ID order. The receipt follows the actual staging order.
    let built = scratch.build("main.syl", &[ZETA, ALPHA]);
    assert!(
        built.status.success() && built.stdout.is_empty(),
        "{built:?}"
    );
    let alpha_hash = sha256(&scratch.project().join("objects/alpha.obj"));
    let zeta_hash = sha256(&scratch.project().join("objects/zeta.obj"));
    let expected = format!(
        "adapter alpha path=objects/alpha.obj staged=adapter-00.obj sha256={alpha_hash}\n\
         adapter zeta path=objects/zeta.obj staged=adapter-01.obj sha256={zeta_hash}\n"
    );
    assert_eq!(built.stderr, expected.as_bytes(), "{built:?}");
    scratch.assert_no_stage();
    let mut rows =
        String::from("id\tedition\tprofile\tstage\tstdin_hex\texpected\tobserved\tresult\n");
    writeln!(
        &mut rows,
        "native-adapter-link\tevolution\tP64\tWindows compiler\t-\t{}\t{}\tPASS",
        process_result(0, b"", expected.as_bytes()),
        process_result(built.status.code().unwrap(), &built.stdout, &built.stderr)
    )
    .unwrap();

    for seed in 0..64 {
        let lanes = generated_lanes(seed);
        let five = dot(&lanes[..5], &[1, -3, 5, -7, 11]);
        let eight = dot(&lanes, &[2, 3, -5, 7, -11, 13, -17, 19]);
        let mut expected = format!("{}\n", i64::MIN);
        for value in &lanes[..5] {
            writeln!(&mut expected, "{value}").unwrap();
        }
        writeln!(&mut expected, "{five}").unwrap();
        writeln!(&mut expected, "{}\n{}", lanes[7], 3 * lanes[7] - 7).unwrap();
        for value in lanes {
            writeln!(&mut expected, "{value}").unwrap();
        }
        writeln!(&mut expected, "{eight}").unwrap();
        runtime_observation(
            &scratch,
            &mut rows,
            &format!("native-adapter-seed-{seed:02}"),
            &input(0, &lanes),
            (0, &expected, ""),
        );
    }

    let lanes = [1, 2, 3, 4, 5, 6, 7, 8];
    runtime_observation(
        &scratch,
        &mut rows,
        "native-adapter-argument-fault",
        &input(1, &lanes),
        (
            1,
            &format!("{}\n1\n2\n3\n4\n5\n37\n8\n17\n1\n2\n3\n4\n", i64::MIN),
            "R002\n",
        ),
    );
    runtime_observation(
        &scratch,
        &mut rows,
        "native-adapter-syle-depth-limit",
        &input(2, &lanes),
        (1, "", "R005\n"),
    );
    if let Some(path) = env::var_os("SYLE_NATIVE_ADAPTER_RESULTS") {
        fs::write(path, rows).unwrap();
    }
}

#[test]
fn native_grants_and_object_boundaries_reject_before_publication() {
    let scratch = Scratch::new();
    scratch.write(
        "main.syl",
        format!("{BOUND}\nYield if false then bound() else 0"),
    );
    scratch.write("lanes.syl", format!("{FIVE}\n{EIGHT}\n{TURN}\n"));
    scratch.write("imported.syl", "Import \"lanes.syl\" as lanes\nYield 0");
    scratch.write("one.syl", format!("{FIVE}\nYield 0"));
    scratch.write("plain.syl", "Yield 0");

    // The check path has no object files and a deliberately unusable linker setting.
    let checked = scratch
        .cli("check", "evolution", "imported.syl")
        .env("SYLE_LINK_EXE", "relative/link.exe")
        .output()
        .unwrap();
    assert!(
        checked.status.success() && checked.stdout.is_empty() && checked.stderr.is_empty(),
        "{checked:?}"
    );
    let p32 = scratch
        .cli("check", "evolution", "imported.syl")
        .args(["--target", "p32"])
        .output()
        .unwrap();
    rejected(&p32, 1, "F003");
    let check_grant = scratch
        .cli("check", "evolution", "main.syl")
        .args(["--adapter", ALPHA])
        .output()
        .unwrap();
    rejected(&check_grant, 2, "F005:");
    let genesis_grant = scratch
        .cli("build", "genesis", "plain.syl")
        .args(["--adapter", ALPHA])
        .output()
        .unwrap();
    rejected(&genesis_grant, 2, "F005:");
    let p32_grant = scratch
        .build_command("main.syl", &[ALPHA])
        .args(["--target", "p32"])
        .output()
        .unwrap();
    rejected(&p32_grant, 2, "Windows x86-64 P64");
    assert!(!scratch.project().join(IMAGE).exists());

    for (source, grants, status, diagnostic) in [
        (
            "main.syl",
            &[][..],
            1,
            "missing explicit adapter grant for alpha",
        ),
        (
            "imported.syl",
            &[][..],
            1,
            "missing explicit adapter grant for zeta",
        ),
        (
            "plain.syl",
            &[ALPHA][..],
            1,
            "unused adapter grant for alpha",
        ),
        (
            "main.syl",
            &[ALPHA, ZETA][..],
            1,
            "unused adapter grant for zeta",
        ),
        (
            "main.syl",
            &[ALPHA, "alpha=objects/other.obj"][..],
            2,
            "F005:",
        ),
        (
            "main.syl",
            &[ALPHA, "zeta=objects/alpha.obj"][..],
            2,
            "F005:",
        ),
        ("main.syl", &["alpha"][..], 2, "F005:"),
        ("main.syl", &["Alpha=objects/alpha.obj"][..], 2, "F005:"),
        ("main.syl", &["alpha=../outside.obj"][..], 2, "F005:"),
        ("main.syl", &["alpha=objects\\alpha.obj"][..], 2, "F005:"),
        ("main.syl", &["alpha=C:/alpha.obj"][..], 2, "F005:"),
        ("main.syl", &["alpha=objects/NUL.obj"][..], 2, "F005:"),
        ("main.syl", &["alpha=objects/alpha.lib"][..], 2, "F005:"),
        ("main.syl", &[ALPHA][..], 1, "F006:"),
    ] {
        scratch.assert_rejected_build(source, grants, status, diagnostic);
    }
    let excessive_grants: Vec<_> = (0..17)
        .map(|index| format!("adapter{index}=objects/file{index}.obj"))
        .collect();
    let excessive_grants: Vec<_> = excessive_grants.iter().map(String::as_str).collect();
    scratch.assert_rejected_build("main.syl", &excessive_grants, 2, "F005:");

    compile_object(
        &scratch,
        "Alpha",
        include_str!("support/native_adapter_bound.c"),
    );
    scratch.assert_rejected_build("main.syl", &[ALPHA], 1, "F006:");
    fs::hard_link(
        scratch.project().join("objects/Alpha.obj"),
        scratch.project().join("objects/alias.obj"),
    )
    .unwrap();
    scratch.assert_rejected_build("main.syl", &["alpha=objects/alias.obj"], 1, "F006:");
    fs::remove_file(scratch.project().join("objects/alias.obj")).unwrap();

    scratch.write("objects/non_coff.obj", b"not an object");
    scratch.write("objects/oversized.obj", vec![0; 1024 * 1024 + 1]);
    compile_object(
        &scratch,
        "data",
        include_str!("support/native_adapter_data.c"),
    );
    for path in ["non_coff", "oversized", "data"] {
        let grant = format!("alpha=objects/{path}.obj");
        scratch.assert_rejected_build("main.syl", &[&grant], 1, "F006:");
    }
    compile_object(
        &scratch,
        "zeta",
        include_str!("support/native_adapter_lanes.c"),
    );
    let extra = scratch.build("one.syl", &[ZETA]);
    assert!(rejected(&extra, 1, "F007:").contains("extra [\"syle_ext_eight\", \"syle_ext_turn\"]"));
    let mismatch = scratch.build("one.syl", &["zeta=objects/Alpha.obj"]);
    let stderr = rejected(&mismatch, 1, "F007:");
    assert!(stderr.contains("missing [\"syle_ext_five\"]"), "{stderr}");
    assert!(stderr.contains("extra [\"syle_ext_bound\"]"), "{stderr}");
    assert!(!scratch.project().join(IMAGE).exists());
    scratch.assert_no_stage();

    // LINK sees a genuine x64 archive, but it has no Windows runtime symbols.
    let bin = msvc::tool_dir("link.exe").unwrap();
    let archived = Command::new(bin.join("lib.exe"))
        .current_dir(scratch.project().join("objects"))
        .args(["/nologo", "/out:kernel32.lib", "Alpha.obj"])
        .env_remove("LINK")
        .env_remove("_LINK_")
        .env_remove("LIB")
        .env_remove("LIBPATH")
        .output()
        .unwrap();
    assert!(archived.status.success(), "{archived:?}");
    let link_failure = scratch
        .build_command("main.syl", &["alpha=objects/Alpha.obj"])
        .env("SYLE_LINK_EXE", bin.join("link.exe"))
        .env(
            "SYLE_KERNEL32_LIB",
            scratch.project().join("objects/kernel32.lib"),
        )
        .output()
        .unwrap();
    rejected(&link_failure, 1, "TC007:");
    assert!(!scratch.project().join(IMAGE).exists());
    scratch.assert_no_stage();

    // An earlier failure cannot modify the existing output either.
    scratch.write(IMAGE, b"existing image");
    rejected(&scratch.build("main.syl", &[]), 1, "F005:");
    assert_eq!(
        fs::read(scratch.project().join(IMAGE)).unwrap(),
        b"existing image"
    );
    scratch.assert_no_stage();
}

#[test]
fn external_declaration_syntax_signatures_and_symbols_are_checked_statically() {
    let scratch = Scratch::new();
    let check = |source: &str| {
        scratch.write("main.syl", source);
        scratch
            .cli("check", "evolution", "main.syl")
            .output()
            .unwrap()
    };
    for (declaration, code) in [
        (BOUND.replace("From", "from"), "F001"),
        (BOUND.replace("\"alpha\"", "\"Alpha\""), "F001"),
        (BOUND.replace("\"alpha\"", r#""alpha\t""#), "F001"),
        (BOUND.replace("syle_ext_bound", "ordinary_symbol"), "F001"),
        (
            BOUND.replace("windows-x64-c-v1", "windows-x64-c-v2"),
            "F001",
        ),
        (BOUND.replace("End external", "End function"), "F001"),
        (BOUND.replace("bound()", "bound(value:Bool)"), "F002"),
        (BOUND.replace("bound()", "bound(value:Text)"), "F002"),
        (BOUND.replace("bound()", "bound(value:Array<Int>)"), "F002"),
        (BOUND.replace("bound()", "bound<T>(value:Int)"), "F002"),
        (
            BOUND.replace(
                "bound()",
                "bound(a:Int,b:Int,c:Int,d:Int,e:Int,f:Int,g:Int,h:Int,i:Int)",
            ),
            "F002",
        ),
        (BOUND.replace("returns Int", "returns Bool"), "F002"),
        (BOUND.replace("returns Int", "returns Int, Int"), "F002"),
    ] {
        let source = format!("{declaration}\nYield 0");
        rejected(&check(&source), 1, &format!("error {code} "));
    }

    scratch.write(
        "duplicate.syl",
        BOUND
            .replace("bound()", "other()")
            .replace("alpha", "different"),
    );
    let duplicate = check(&format!(
        "Import \"duplicate.syl\" as duplicate\n{BOUND}\nYield 0"
    ));
    let stderr = rejected(&duplicate, 1, "error F004 ");
    assert!(
        stderr.contains("first external symbol declaration"),
        "{stderr}"
    );

    let overloaded = check(&format!(
        "{BOUND}\nFunction bound() returns Int Return 1 End function\nYield 0"
    ));
    rejected(&overloaded, 1, "error G009 ");

    let declaration_count = |count| {
        let mut source = String::new();
        for index in 0..count {
            writeln!(
                source,
                "{}",
                BOUND
                    .replace("bound()", &format!("bound{index}()"))
                    .replace("syle_ext_bound", &format!("syle_ext_bound{index}"))
            )
            .unwrap();
        }
        writeln!(source, "Yield 0").unwrap();
        source
    };
    let at_limit = check(&declaration_count(ir::MAX_FOREIGN_FUNCTIONS));
    assert!(at_limit.status.success(), "{at_limit:?}");
    rejected(
        &check(&declaration_count(ir::MAX_FOREIGN_FUNCTIONS + 1)),
        1,
        "error F002 ",
    );

    let ordinary = check(
        "External = 1. From = 2. symbol = 3. ABI = 4. external = 5. Yield External + From + symbol + ABI + external",
    );
    assert!(ordinary.status.success(), "{ordinary:?}");
}

#[test]
#[should_panic(expected = "test observer cannot execute programs with external bindings")]
fn observer_rejects_even_a_dormant_external_declaration() {
    let source = format!("{BOUND}\nYield 0");
    let program = compile_project(
        Path::new("main.syl"),
        source.as_bytes(),
        ir::Profile::P64,
        Edition::Evolution,
        &mut Timings::default(),
        |_| panic!("unexpected import"),
    )
    .unwrap();
    observer::observe_resources(
        &program,
        &mut &[][..],
        &mut Vec::new(),
        &mut observer::resources::Resources::default(),
    );
}
