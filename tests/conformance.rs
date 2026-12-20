use std::{
    collections::{BTreeSet, HashMap},
    env, fs,
    path::PathBuf,
    process::Command,
};
use syle::{
    Timings, compile,
    ir::{Instruction, Op, Profile, Program, Ty},
    source::Span,
};

/// Test-only semantic observer. The production type checker and IR builder run on actual source.
/// Arithmetic here is mathematical i128 checked against the selected profile after each operation.
fn observe_ir(program: &Program) -> String {
    observe_execution(program, &mut &[][..], &mut Vec::new())
}

use syle::ir;
#[path = "support/finished_image.rs"]
mod finished_image;
use finished_image::remove_finished_image;
#[path = "support/observer.rs"]
mod observer;
use observer::{observe_resources, resources};
fn observe_execution(program: &Program, input: &mut &[u8], output: &mut Vec<u8>) -> String {
    observe_resources(program, input, output, &mut resources::Resources::default())
}
fn source(text: &str) -> Vec<u8> {
    if text == "<empty>" {
        return Vec::new();
    }
    if let Some(hex) = text.strip_prefix("raw hex ") {
        return hex
            .split_whitespace()
            .map(|s| u8::from_str_radix(s, 16).unwrap())
            .collect();
    }
    text.replace("\\r", "\r")
        .replace("\\n", "\n")
        .replace("\\t", "\t")
        .into_bytes()
}
fn range(s: Span) -> String {
    format!("{}..{}", s.start, s.end)
}
fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
fn expected_process(value: &str) -> String {
    if value.starts_with('R') {
        format!(
            "exit=1 stdout=- stderr={}",
            hex(format!("{value}\n").as_bytes())
        )
    } else {
        format!(
            "exit=0 stdout={} stderr=-",
            hex(format!("{value}\n").as_bytes())
        )
    }
}

// Frozen Genesis projection, written directly from the acceptance specification.
fn assert_genesis_projection(program: &Program, profile: Profile) {
    let int = Some(Ty::Int);
    let expected = [
        (Op::Int(7), int),
        (Op::Bind(0), None),
        (Op::Int(5), int),
        (Op::Bind(1), None),
        (Op::Read(0), int),
        (Op::Read(1), int),
        (Op::Add, int),
        (Op::Bind(2), None),
        (Op::Read(2), int),
        (Op::Int(10), int),
        (Op::Gt, Some(Ty::Bool)),
        (Op::Branch, None),
        (Op::Read(2), int),
        (Op::Else, None),
        (Op::Int(0), int),
        (Op::Join, int),
        (Op::Yield, None),
    ];
    assert_eq!(program.profile(), profile);
    assert_eq!(
        program.instructions(),
        expected.map(|(op, ty)| Instruction { op, ty })
    );
}
fn channel(bytes: &[u8]) -> String {
    if bytes.is_empty() {
        "-".into()
    } else {
        hex(bytes)
    }
}
struct Directory(PathBuf);
impl Drop for Directory {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
#[test]
fn frozen_genesis_cases() {
    let dir = Directory(env::temp_dir().join(format!(
            "syle conformance {} {}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        )));
    fs::create_dir(&dir.0).unwrap();
    let cli = env!("CARGO_BIN_EXE_syle");
    let mut groups: HashMap<(String, u8), Vec<Instruction>> = HashMap::new();
    let mut repeated_origins = HashMap::new();
    let mut ids = BTreeSet::new();
    let mut variants = BTreeSet::new();
    let mut report = String::from(
        "id\tvariant\tprofile\tstage\texpected_compile\tactual_compile\texpected_observation\tactual_observation\tactual_primary\tactual_related\tdisposition\n",
    );
    for row in include_str!("data/genesis.tsv").lines().skip(1) {
        let cols: Vec<_> = row.split('\t').collect();
        let [id, variant, p32, p64, span, related, group, input] = cols.as_slice() else {
            panic!("broken fixture {row}")
        };
        ids.insert(*id);
        assert!(variants.insert((*id, *variant)), "repeated {id}/{variant}");
        let bytes = source(input);
        let src = dir.0.join(format!("{id}-{variant}.syl"));
        fs::write(&src, &bytes).unwrap();
        for (width, profile, expected) in [(32, Profile::P32, *p32), (64, Profile::P64, *p64)] {
            let label = format!("{id}/{variant}/P{width}");
            let ir = compile(&bytes, profile, &mut Timings::default());
            let mut primary = String::from("-");
            let mut secondary = String::from("-");
            let semantic = match ir {
                Ok(program) => {
                    if *id == "T-001" {
                        assert_genesis_projection(&program, profile);
                    }
                    if *id == "T-019" {
                        let first = repeated_origins
                            .entry(width)
                            .or_insert_with(|| program.origins().to_vec());
                        assert_eq!(program.origins(), first, "source origins {label}");
                    }
                    if *group != "-" {
                        let key = (group.to_string(), width);
                        if let Some(first) = groups.get(&key) {
                            assert_eq!(
                                program.instructions() == first,
                                !group.starts_with('!'),
                                "projection {label}"
                            );
                        } else {
                            groups.insert(key, program.instructions().to_vec());
                        }
                    }
                    observe_ir(&program)
                }
                Err(e) => {
                    primary = range(e.span);
                    secondary = e.related.map_or("-".into(), |(s, _)| range(s));
                    if *span != "-" {
                        assert_eq!(&primary, span, "{label}");
                    }
                    if *related != "-" {
                        assert_eq!(&secondary, related, "{label}");
                    }
                    e.code.into()
                }
            };
            assert_eq!(semantic, expected, "{label}");
            let rejects = expected.starts_with('G');
            let expected_compile = if rejects { "reject" } else { "accept" };
            let (actual_compile, expected_obs, actual_obs, stage) = if width == 64 {
                let exe = dir.0.join(format!("{id}-{variant}.exe"));
                let built = Command::new(cli)
                    .arg("build")
                    .arg(&src)
                    .arg("-o")
                    .arg(&exe)
                    .env_remove("SYLE_TIMINGS")
                    .output()
                    .unwrap();
                assert!(built.stdout.is_empty(), "{label}");
                if rejects {
                    assert_eq!(built.status.code(), Some(1), "{label}");
                    let err = String::from_utf8(built.stderr).unwrap();
                    let (code, observed_primary, observed_related) = cli_diagnostic(&err, &src);
                    assert_eq!(code, expected, "{label}: {err}");
                    assert_eq!(
                        (observed_primary, observed_related),
                        (primary.clone(), secondary.clone()),
                        "{label}"
                    );
                    assert!(!exe.exists(), "{label}");
                    (
                        "reject",
                        expected.to_owned(),
                        code.to_owned(),
                        "CLI rejection",
                    )
                } else {
                    assert!(
                        built.status.success(),
                        "{label}: {}",
                        String::from_utf8_lossy(&built.stderr)
                    );
                    assert!(built.stderr.is_empty());
                    let run = Command::new(exe).output().unwrap();
                    let observation = format!(
                        "exit={} stdout={} stderr={}",
                        run.status.code().unwrap(),
                        channel(&run.stdout),
                        channel(&run.stderr)
                    );
                    (
                        "accept",
                        expected_process(expected),
                        observation,
                        "CLI and native PE",
                    )
                }
            } else {
                (
                    if semantic.starts_with('G') {
                        "reject"
                    } else {
                        "accept"
                    },
                    expected.to_owned(),
                    semantic,
                    if rejects {
                        "frontend rejection"
                    } else {
                        "typed IR test observer"
                    },
                )
            };
            assert_eq!(actual_obs, expected_obs, "{label}");
            report += &format!(
                "{id}\t{variant}\tP{width}\t{stage}\t{expected_compile}\t{actual_compile}\t{expected_obs}\t{actual_obs}\t{primary}\t{secondary}\tPASS\n"
            );
        }
    }
    let mut active = BTreeSet::new();
    for line in include_str!("specification/GENESIS-CONFORMANCE-BASELINE.md").lines() {
        let cells: Vec<_> = line.split('|').map(str::trim).collect();
        if cells.len() < 7 {
            continue;
        }
        let (id, status) = (cells[1], cells[5]);
        match status {
            "ACTIVE" => assert!(active.insert(id)),
            "DEFERRED" | "BLOCKED_PENDING_DECISION" => {
                report += &format!(
                    "{id}\t-\t-\tfuture language case\t-\tNOT_EXECUTED\t-\t-\t-\t-\t{status}\n"
                );
            }
            _ => continue,
        }
    }
    assert_eq!(ids, active, "fixture IDs differ from the frozen ledger");
    if let Some(path) = env::var_os("SYLE_RESULTS") {
        fs::write(path, report).unwrap();
    }
}

fn header_range(text: &str) -> String {
    let (_, interval) = text.rsplit_once(" bytes [").unwrap();
    let (a, b) = interval.split_once(')').unwrap().0.split_once(',').unwrap();
    format!(
        "{}..{}",
        a.parse::<usize>().unwrap(),
        b.parse::<usize>().unwrap()
    )
}

fn cli_diagnostic<'a>(stderr: &'a str, path: &std::path::Path) -> (&'a str, String, String) {
    let mut lines = stderr.lines();
    let header = lines
        .next()
        .unwrap()
        .strip_prefix(&format!("{}:", path.display()))
        .unwrap();
    let (coordinates, message) = header.split_once(": error ").unwrap();
    let (code, _) = message.split_once(" (").unwrap();
    lines.next().expect("source excerpt");
    let related = lines.next().map_or_else(
        || "-".to_owned(),
        |line| header_range(line.strip_prefix("related ").expect("related location")),
    );
    (code, header_range(coordinates), related)
}

#[test]
fn diagnostic_code_is_read_only_from_header() {
    let text = "a.syl:1:1-1:2 bytes [0,1): error G006 (parser) unexpected\nerror G001 (decoy)\nrelated 1:2-1:3 bytes [1,2) context\n";
    assert_eq!(
        cli_diagnostic(text, std::path::Path::new("a.syl")),
        ("G006", "0..1".into(), "1..2".into())
    );
}

#[test]
fn independent_projection_pairs() {
    let check = |id: &str, a: &[u8], b: &[u8], p32: &str, p64: &str| {
        for (profile, expected) in [(Profile::P32, p32), (Profile::P64, p64)] {
            let left = compile(a, profile, &mut Timings::default());
            let right = compile(b, profile, &mut Timings::default());
            match (left, right) {
                (Ok(l), Ok(r)) => {
                    assert_eq!(l.instructions(), r.instructions(), "{id}/{profile:?}");
                    assert_eq!(observe_ir(&l), expected, "{id}/{profile:?}");
                    assert_eq!(observe_ir(&r), expected, "{id}/{profile:?}");
                }
                (Err(l), Err(r)) => {
                    assert_eq!(l.code, expected, "{id}/{profile:?}");
                    assert_eq!(r.code, expected, "{id}/{profile:?}");
                }
                _ => panic!("unmatched compilation {id}/{profile:?}"),
            }
        }
    };
    check(
        "minimum",
        b"Let x be -2147483648 Yield x / -1",
        b"v=-2147483648.\r\nYield (v / -1).",
        "R001",
        "2147483648",
    );
    if let Some(path) = env::var_os("SYLE_AUDIT_PAIRS") {
        let text = fs::read_to_string(path).unwrap();
        let mut count = 0;
        for row in text.lines() {
            let cols: Vec<_> = row.split('\t').collect();
            let [id, left, right, p32, p64] = cols.as_slice() else {
                panic!("invalid pair fixture")
            };
            let decode = |s: &str| -> Vec<u8> {
                assert!(s.len().is_multiple_of(2));
                (0..s.len())
                    .step_by(2)
                    .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
                    .collect()
            };
            check(id, &decode(left), &decode(right), p32, p64);
            count += 1;
        }
        assert_eq!(count, 256);
    }
}

#[path = "support/evolution.rs"]
mod evolution;
