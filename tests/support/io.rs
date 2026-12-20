use super::{bounded, wait_for_child, workspace};
use crate::{channel, cli_diagnostic, observe_execution, range, remove_finished_image};
use std::{
    env, fs,
    path::Path,
    process::{Command, Stdio},
    time::Duration,
};
use syle::{Edition, Timings, compile_edition, ir::Profile};

fn unhex(text: &str) -> Vec<u8> {
    if text == "-" {
        return vec![];
    }
    assert!(text.len().is_multiple_of(2));
    (0..text.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&text[i..i + 2], 16).unwrap())
        .collect()
}

fn trace(tag: &str, out: &[u8]) -> String {
    let (exit, err) = if tag == "ok" {
        (0, "-".into())
    } else {
        (1, channel(format!("{tag}\n").as_bytes()))
    };
    format!("exit={exit} stdout={} stderr={err}", channel(out))
}

fn build(dir: &Path, src: &[u8], edition: &str) -> std::process::Output {
    let path = dir.join("program.syl");
    fs::write(&path, src).unwrap();
    bounded(
        Command::new(env!("CARGO_BIN_EXE_syle"))
            .args(["build", "--edition", edition])
            .arg(path)
            .arg("-o")
            .arg(dir.join("program.exe"))
            .env_remove("SYLE_TIMINGS"),
        Duration::from_secs(30),
    )
    .expect("build timeout")
}

fn run(dir: &Path, input: &[u8]) -> String {
    fs::write(dir.join("stdin"), input).unwrap();
    let mut child = Command::new(dir.join("program.exe"))
        .stdin(fs::File::open(dir.join("stdin")).unwrap())
        .stdout(fs::File::create(dir.join("stdout")).unwrap())
        .stderr(fs::File::create(dir.join("stderr")).unwrap())
        .spawn()
        .unwrap();
    assert!(
        wait_for_child(&mut child, Duration::from_secs(5)),
        "native timeout"
    );
    let status = child.wait().unwrap().code().unwrap();
    format!(
        "exit={status} stdout={} stderr={}",
        channel(&fs::read(dir.join("stdout")).unwrap()),
        channel(&fs::read(dir.join("stderr")).unwrap())
    )
}

struct Suite<'a> {
    dir: &'a Path,
    rows: String,
}
impl Suite<'_> {
    fn check(&mut self, id: &str, src: &[u8], input: &[u8], edition: &str, wants: [&str; 2]) {
        let selected = if edition == "evolution" {
            Edition::Evolution
        } else {
            assert_eq!(edition, "genesis");
            Edition::Genesis
        };
        for (index, profile) in [Profile::P32, Profile::P64].into_iter().enumerate() {
            let label = format!("{id}/{profile:?}");
            let want = wants[index];
            let program = compile_edition(src, profile, selected, &mut Timings::default());
            let (stage, expected, actual) = if let Some((code, span)) = want.split_once('@') {
                let err = program.unwrap_err();
                let (span, expected_related) = span
                    .split_once('/')
                    .map_or((span, None), |(primary, related)| (primary, Some(related)));
                let related = err.related.map_or_else(|| "-".into(), |(s, _)| range(s));
                let mut frontend = format!("{}@{}", err.code, range(err.span));
                if let Some(expected_related) = expected_related {
                    assert_eq!(related, expected_related, "{label}");
                    frontend.push('/');
                    frontend.push_str(&related);
                }
                assert_eq!(frontend, want, "{label}");
                if profile == Profile::P64 {
                    let output = build(self.dir, src, edition);
                    assert_eq!(output.status.code(), Some(1), "{label}");
                    assert!(output.stdout.is_empty() && !self.dir.join("program.exe").exists());
                    let stderr = String::from_utf8(output.stderr).unwrap();
                    let (actual, interval, cli_related) =
                        cli_diagnostic(&stderr, &self.dir.join("program.syl"));
                    assert_eq!((actual, interval.as_str()), (code, span), "{label}");
                    assert_eq!(cli_related, related, "{label}");
                }
                ("compile rejection", want.to_string(), frontend)
            } else {
                let (tag, hex) = want.split_once(':').unwrap();
                let expected = trace(tag, &unhex(hex));
                let program = program.unwrap_or_else(|e| panic!("{label}: {e:?}"));
                let mut output = vec![];
                let result = observe_execution(&program, &mut &input[..], &mut output);
                let semantic = if result.starts_with('R') {
                    trace(&result, &output)
                } else {
                    output.extend_from_slice(format!("{result}\n").as_bytes());
                    trace("ok", &output)
                };
                assert_eq!(semantic, expected, "{label} observer");
                if profile == Profile::P64 {
                    let built = build(self.dir, src, edition);
                    assert!(
                        built.status.success()
                            && built.stdout.is_empty()
                            && built.stderr.is_empty(),
                        "{label}: {}",
                        String::from_utf8_lossy(&built.stderr)
                    );
                    let actual = run(self.dir, input);
                    remove_finished_image(&self.dir.join("program.exe")).unwrap();
                    ("native PE", expected, actual)
                } else {
                    ("injected IR observer", expected, semantic)
                }
            };
            assert_eq!(actual, expected, "{label}");
            self.rows.push_str(&format!(
                "{id}\t{edition}\t{profile:?}\t{stage}\t{}\t{expected}\t{actual}\tPASS\n",
                channel(input)
            ));
        }
    }
}

#[test]
fn io_conformance_and_generated_traces() {
    let dir = workspace("io");
    let mut suite = Suite {
        dir: &dir.0,
        rows: "id\tedition\tprofile\tstage\tstdin_hex\texpected\tobserved\tdisposition\n".into(),
    };
    fixtures(&mut suite, include_str!("../data/io.tsv"));
    let read = b"x=0 Read x Yield x";
    for (id, n, ending, expected) in [
        ("IO-093", 4096, "\n", "ok:300a"),
        ("IO-094", 4096, "\r\n", "ok:300a"),
        ("IO-095", 4097, "\n", "R003:-"),
        ("IO-096", 4096, "", "ok:300a"),
        ("IO-097", 4097, "", "R003:-"),
    ] {
        let input = format!("{}{ending}", "0".repeat(n));
        suite.check(id, read, input.as_bytes(), "evolution", [expected; 2]);
    }
    for (id, src, expected) in [
        ("IO-098", &b"Display \"a\xff\" Yield 1"[..], "G007@10..11"),
        ("IO-099", &b"Display \"a\nb\" Yield 1"[..], "G014@10..11"),
        ("IO-100", &b"Display \"a\tb\" Yield 1"[..], "G014@10..11"),
        ("IO-101", &b"Display \"\xc2\x85\" Yield 1"[..], "G014@9..11"),
        ("IO-102", &b"Display \"\x00\" Yield 0"[..], "G014@9..10"),
    ] {
        suite.check(id, src, b"", "evolution", [expected; 2]);
    }
    let max = "z".repeat(65_536);
    let src = format!("Display \"{max}\" Yield 0");
    let expected = format!("ok:{}", channel(format!("{max}\n0\n").as_bytes()));
    suite.check("IO-103", src.as_bytes(), b"", "evolution", [&expected; 2]);
    let src = format!("Display \"{max}z\" Yield 0");
    suite.check(
        "IO-104",
        src.as_bytes(),
        b"",
        "evolution",
        ["C001@8..65546"; 2],
    );
    suite.check(
        "IO-105",
        "Display \"\\界\" Yield 0".as_bytes(),
        b"",
        "evolution",
        ["G014@9..13"; 2],
    );
    suite.check(
        "IO-106",
        b"Display \"\\\xff\" Yield 0",
        b"",
        "evolution",
        ["G007@10..11"; 2],
    );
    let mut seed = 0x5a1e_0011u32;
    let mut sample = || {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        i64::from((seed >> 16) % 49) - 24
    };
    for i in 0..32 {
        let a = sample();
        let b = sample();
        let k = i + 1;
        let (src, input, tag, out) = match i % 4 {
            0 => (
                format!("x=0 Read x Display x*{k} Read x Yield x+{k}"),
                format!("{a}\r\n{b}"),
                "ok",
                format!("{}\n{}\n", a * k, b + k),
            ),
            1 => (
                format!(
                    "i=0 x=0 sum={k} While i<2 do Read x Display x>=0 Set sum to sum+x Set i to i+1 End while Yield sum"
                ),
                format!("{a}\n{b}\n"),
                "ok",
                format!("{}\n{}\n{}\n", a >= 0, b >= 0, a + b + k),
            ),
            2 => (
                format!(
                    "x=0 Read x If x<0 then Display \"debit\" else Display \"credit\" End if Yield x-{k}"
                ),
                format!("{a}\n"),
                "ok",
                format!("{}\n{}\n", if a < 0 { "debit" } else { "credit" }, a - k),
            ),
            _ => (
                format!("x=0 Read x Display x+{k} Read x Yield x"),
                format!("{a}\n{b}x\n"),
                "R003",
                format!("{}\n", a + k),
            ),
        };
        let expected = format!("{tag}:{}", channel(out.as_bytes()));
        suite.check(
            &format!("ID-{:03}", i + 1),
            src.as_bytes(),
            input.as_bytes(),
            "evolution",
            [&expected; 2],
        );
    }
    if let Some(path) = env::var_os("SYLE_IO_RESULTS") {
        fs::write(path, suite.rows).unwrap();
    }
}

#[test]
fn equivalent_business_programs_include_the_same_literals_and_effects() {
    for profile in [Profile::P32, Profile::P64] {
        let compile = |s: &[u8]| {
            compile_edition(s, profile, Edition::Evolution, &mut Timings::default()).unwrap()
        };
        let a = compile(include_bytes!(
            "../../examples/evolution/business-english.syl"
        ));
        let b = compile(include_bytes!(
            "../../examples/evolution/business-concise.syl"
        ));
        assert_eq!(a.instructions(), b.instructions());
        assert_eq!(a.literals(), b.literals());
    }
}

#[test]
fn runtime_stream_boundaries_and_host_errors() {
    use std::io::Write;
    let dir = workspace("io handles");
    let exe = dir.0.join("program.exe");
    let data = dir.0.join("data");
    fs::write(&data, b"5\n").unwrap();
    let make = |src: &[u8], edition| {
        if exe.exists() {
            remove_finished_image(&exe).unwrap();
        }
        let built = build(&dir.0, src, edition);
        assert!(
            built.status.success(),
            "{}",
            String::from_utf8_lossy(&built.stderr)
        );
    };
    let execute = |mut c: Command| {
        let mut child = c.spawn().unwrap();
        assert!(wait_for_child(&mut child, Duration::from_secs(3)));
        child.wait_with_output().unwrap()
    };
    make(
        b"x=0 If false then Read x End if While false do Read x End while Yield x",
        "evolution",
    );
    let mut c = Command::new(&exe);
    c.stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let o = execute(c);
    assert_eq!(
        (o.status.code(), o.stdout.as_slice(), o.stderr.len()),
        (Some(0), &b"0\n"[..], 0)
    );

    make(b"x=0 Read x Display x Read x Yield x", "evolution");
    let mut child = Command::new(&exe)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(b"-7\r\n42").unwrap();
    assert!(wait_for_child(&mut child, Duration::from_secs(3)));
    let o = child.wait_with_output().unwrap();
    assert_eq!(
        (o.status.code(), o.stdout.as_slice(), o.stderr.len()),
        (Some(0), &b"-7\n42\n"[..], 0)
    );

    make(b"x=0 Display \"before\" Read x Yield x", "evolution");
    let mut c = Command::new(&exe);
    c.stdin(fs::File::create(&data).unwrap())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let o = execute(c);
    assert_eq!(
        (o.status.code(), o.stdout.as_slice(), o.stderr.as_slice()),
        (Some(1), &b"before\n"[..], &b"R004\n"[..])
    );
    for (src, edition, status, diagnostic) in [
        (
            &b"Function f() returns Int Display 1 Return 0 End function Yield f()"[..],
            "evolution",
            1,
            &b"R004\n"[..],
        ),
        (
            &b"x=\"held\" Display x Yield 0"[..],
            "evolution",
            1,
            &b"R004\n"[..],
        ),
        (
            &include_bytes!("../../examples/evolution/borrow-basic.syl")[..],
            "evolution",
            1,
            &b"R004\n"[..],
        ),
        (&b"Display 10 Yield 0"[..], "evolution", 1, &b"R004\n"[..]),
        (&b"Yield 0"[..], "evolution", 1, &b"R004\n"[..]),
        (&b"Yield 0"[..], "genesis", 2, &b""[..]),
    ] {
        make(src, edition);
        let mut c = Command::new(&exe);
        c.stdout(fs::File::open(&data).unwrap())
            .stderr(Stdio::piped());
        let o = execute(c);
        assert_eq!(
            (o.status.code(), o.stderr.as_slice()),
            (Some(status), diagnostic)
        );
    }
    make(b"Display \"start\" Yield 1/0", "evolution");
    let mut c = Command::new(&exe);
    c.stdout(Stdio::piped())
        .stderr(fs::File::open(&data).unwrap());
    let o = execute(c);
    assert_eq!(
        (o.status.code(), o.stdout.as_slice()),
        (Some(1), &b"start\n"[..])
    );
}

fn fixtures(suite: &mut Suite, data: &str) {
    for line in data.lines().skip(1) {
        let fields: Vec<_> = line.split('\t').collect();
        let [id, edition, src, input, p32, p64] = fields[..] else {
            panic!("bad fixture: {line}")
        };
        let bytes = if let Some(name) = src.strip_prefix('@') {
            fs::read(
                Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("examples/evolution")
                    .join(format!("{name}.syl")),
            )
            .unwrap()
        } else {
            src.as_bytes().to_vec()
        };
        // Keep historical fixtures intact. Only explicitly superseded literal
        // expectations change, and each transition pins the historical assertion.
        let mut wants = [p32, p64];
        for row in include_str!("../data/text-transitions.tsv").lines().skip(1) {
            let fields: Vec<_> = row.split('\t').collect();
            if fields[0] == id {
                assert_eq!(wants, [fields[1]; 2]);
                wants = [fields[2]; 2];
            }
        }
        let structured_return = match id {
            "FN-083" => Some((
                "Function f() returns Int If true then Return 1 End if Return 2 End function Yield 0",
                "G011@38..44",
            )),
            "FN-084" => Some((
                "Function f() returns Int While true do Return 1 End while Return 2 End function Yield 0",
                "G011@39..45",
            )),
            _ => None,
        };
        if let Some((source, old)) = structured_return {
            assert_eq!(
                (edition, src, input, wants),
                ("evolution", source, "-", [old; 2])
            );
            wants = ["ok:300a"; 2];
        }
        suite.check(id, &bytes, &unhex(input), edition, wants);
    }
}
#[path = "functions.rs"]
mod functions;

#[path = "ownership.rs"]
mod ownership;
