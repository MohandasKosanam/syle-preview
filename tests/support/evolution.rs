use super::{
    Directory, channel, cli_diagnostic, expected_process, observe_ir, range, remove_finished_image,
    source,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    env, fs,
    path::Path,
    process::{Child, Command, Output, Stdio},
    time::{Duration, Instant},
};
use syle::{
    Edition, Timings, compile_edition,
    ir::{Instruction, Profile},
};

// Generated executables write at most a scalar or a fault line. Always reap timed-out children.
fn bounded(command: &mut Command, timeout: Duration) -> Option<Output> {
    let mut child = command
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    if wait_for_child(&mut child, timeout) {
        Some(child.wait_with_output().unwrap())
    } else {
        None
    }
}

fn wait_for_child(child: &mut Child, timeout: Duration) -> bool {
    let start = Instant::now();
    loop {
        if child.try_wait().unwrap().is_some() {
            return true;
        }
        if start.elapsed() >= timeout {
            child.kill().unwrap();
            child.wait().unwrap();
            return false;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

struct Case<'a> {
    id: &'a str,
    edition: &'a str,
    input: &'a [u8],
    p32: &'a str,
    p64: &'a str,
    primary: &'a str,
    group: &'a str,
}

#[derive(Default)]
struct Results {
    rows: String,
    groups: BTreeMap<(String, u8), Vec<Instruction>>,
}

impl Results {
    fn check(&mut self, dir: &Path, case: Case<'_>) {
        let Case {
            id,
            edition,
            input,
            p32,
            p64,
            primary,
            group,
        } = case;
        let src = dir.join(format!("{id}.syl"));
        fs::write(&src, input).unwrap();
        let selected = match edition {
            "genesis" => Edition::Genesis,
            "evolution" => Edition::Evolution,
            _ => panic!("bad fixture edition"),
        };
        for (width, profile, want) in [(32, Profile::P32, p32), (64, Profile::P64, p64)] {
            let label = format!("{id}/{edition}/P{width}");
            let result = compile_edition(input, profile, selected, &mut Timings::default());
            let (semantic, span) = match result {
                Ok(program) => {
                    if group != "-" {
                        let previous = self
                            .groups
                            .entry((group.into(), width))
                            .or_insert_with(|| program.instructions().to_vec());
                        assert_eq!(previous, program.instructions(), "{label} typed IR");
                    }
                    (observe_ir(&program), "-".to_string())
                }
                Err(e) => (e.code.to_string(), range(e.span)),
            };
            assert_eq!(semantic, want, "{label}");
            if primary != "-" {
                assert_eq!(span, primary, "{label}");
            }
            let rejected = want.starts_with(['G', 'C']);
            let (stage, expected, observed) = if width == 32 {
                (
                    if rejected {
                        "frontend rejection"
                    } else {
                        "typed IR test observer"
                    },
                    want.to_string(),
                    semantic,
                )
            } else {
                let exe = dir.join(format!("{id}.exe"));
                let out = bounded(
                    Command::new(env!("CARGO_BIN_EXE_syle"))
                        .args(["build", "--edition", edition])
                        .arg(&src)
                        .arg("-o")
                        .arg(&exe)
                        .env_remove("SYLE_TIMINGS"),
                    Duration::from_secs(30),
                )
                .expect("compiler timeout");
                assert!(out.stdout.is_empty(), "{label}");
                if rejected {
                    assert_eq!(out.status.code(), Some(1), "{label}");
                    assert!(!exe.exists(), "{label}");
                    let stderr = String::from_utf8(out.stderr).unwrap();
                    let (code, actual_span, _) = cli_diagnostic(&stderr, &src);
                    assert_eq!(actual_span, span, "{label}");
                    ("CLI rejection", want.to_string(), code.to_string())
                } else {
                    assert!(
                        out.status.success() && out.stderr.is_empty(),
                        "{label}: {}",
                        String::from_utf8_lossy(&out.stderr)
                    );
                    let run = bounded(&mut Command::new(&exe), Duration::from_secs(5))
                        .expect("native program timeout");
                    remove_finished_image(&exe).unwrap();
                    (
                        "CLI and native PE",
                        expected_process(want),
                        format!(
                            "exit={} stdout={} stderr={}",
                            run.status.code().unwrap(),
                            channel(&run.stdout),
                            channel(&run.stderr)
                        ),
                    )
                }
            };
            assert_eq!(observed, expected, "{label}");
            self.rows.push_str(&format!(
                "{id}\t{edition}\tP{width}\t{stage}\t{expected}\t{observed}\t{span}\tPASS\n"
            ));
        }
    }
}

fn workspace(label: &str) -> Directory {
    let dir = Directory(env::temp_dir().join(format!(
            "syle {label} {} {}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        )));
    fs::create_dir(&dir.0).unwrap();
    dir
}

fn focused_cases(dir: &Path, fixtures: &str) -> Results {
    let mut results = Results {
        rows: "id\tedition\tprofile\tstage\texpected\tobserved\tprimary\tdisposition\n".into(),
        ..Default::default()
    };
    let mut ids = BTreeSet::new();
    for row in fixtures.lines().skip(1) {
        let cols: Vec<_> = row.split('\t').collect();
        let [id, edition, p32, p64, primary, group, input] = cols.as_slice() else {
            panic!("invalid fixture {row}")
        };
        assert!(ids.insert(*id));
        results.check(
            dir,
            Case {
                id,
                edition,
                p32,
                p64,
                primary,
                group,
                input: &source(input),
            },
        );
    }
    results
}

#[test]
fn edition_cases_and_seeded_native_differential() {
    let dir = workspace("evolution");
    let mut results = focused_cases(&dir.0, include_str!("../data/evolution.tsv"));
    // A bounded source generator and a separate value oracle. No compiler IR enters this calculation.
    let mut seed = 0x5a1e_0009u32;
    let mut sample = || {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        i64::from((seed >> 16) % 101) - 50
    };
    for index in 0..64 {
        let a = sample();
        let b = if index % 7 == 0 { 0 } else { sample() };
        let (expression, expected) = match index % 4 {
            0 => (
                "Set x to -(x*y) + x-y Yield x",
                (-a * b + a - b).to_string(),
            ),
            1 => (
                "Yield if y==0 or x divided by y >= 0 then 1 else 0",
                i32::from(b == 0 || a / b >= 0).to_string(),
            ),
            2 => (
                "Yield if not x<y && x!=y then x modulo y else x",
                if a > b && b == 0 {
                    "R002".into()
                } else if a > b {
                    (a % b).to_string()
                } else {
                    a.to_string()
                },
            ),
            _ => (
                "Yield if x<=y && y!=0 then x/y else x%y",
                if b == 0 {
                    "R002".into()
                } else if a <= b {
                    (a / b).to_string()
                } else {
                    (a % b).to_string()
                },
            ),
        };
        let input = format!("x={a} y={b} {expression}");
        results.check(
            &dir.0,
            Case {
                id: &format!("D-{:03}", index + 1),
                edition: "evolution",
                p32: &expected,
                p64: &expected,
                primary: "-",
                group: "-",
                input: input.as_bytes(),
            },
        );
    }
    if let Some(path) = env::var_os("SYLE_EVOLUTION_RESULTS") {
        fs::write(path, results.rows).unwrap();
    }
}

#[test]
fn accepted_genesis_fixtures_preserve_typed_meaning_when_opting_in() {
    let mut accepted = [0; 2];
    for row in include_str!("../data/genesis.tsv").lines().skip(1) {
        let columns: Vec<_> = row.split('\t').collect();
        let input = source(columns[7]);
        for (index, profile) in [Profile::P32, Profile::P64].into_iter().enumerate() {
            if columns[index + 2].starts_with('G') {
                continue;
            }
            let compile = |edition| {
                compile_edition(&input, profile, edition, &mut Timings::default()).unwrap()
            };
            let baseline = compile(Edition::Genesis);
            let evolved = compile(Edition::Evolution);
            assert_eq!(
                baseline.instructions(),
                evolved.instructions(),
                "{}/{}/{profile:?}",
                columns[0],
                columns[1]
            );
            accepted[index] += 1;
        }
    }
    assert_eq!(accepted, [114, 128]);
}

#[path = "control_flow.rs"]
mod control_flow;

#[path = "io.rs"]
mod io;
