//! Link native code with the test adapter and compare its trace to the observer.
use super::*;
use crate::{Edition, backend, compile_edition, ir::Profile};
use std::{
    env,
    process::Stdio,
    time::{Duration, Instant},
};
enum Report {
    Ownership,
    Shared,
    Resources,
    Exclusive,
    Traversal,
}
#[path = "owned_cases.rs"]
mod cases;
use crate::test_observer as observer;

#[path = "algorithm_cases.rs"]
mod algorithms;
#[path = "array_cases.rs"]
mod arrays;
#[path = "borrowing_cases.rs"]
mod borrowing;
#[path = "exclusive_cases.rs"]
mod exclusive;
#[path = "structured_cases.rs"]
mod structured;
#[path = "text_cases.rs"]
mod text;
#[path = "traversal_cases.rs"]
mod traversal;
#[test]
fn native_resource_accounting() {
    check(cases::cases(), "SYLE_ACCOUNT_RESULTS", Report::Ownership)
}
#[test]
fn borrowing_accounting() {
    check(borrowing::cases(), "SYLE_LOANS_RESULTS", Report::Shared)
}
#[test]
fn text_accounting() {
    check(
        text::cases(),
        "SYLE_TEXT_ACCOUNT_RESULTS",
        Report::Resources,
    )
}
#[test]
fn array_accounting() {
    check(
        arrays::cases(),
        "SYLE_ARRAY_ACCOUNT_RESULTS",
        Report::Resources,
    )
}
#[test]
fn runtime_array_accounting() {
    check(
        cases::fixtures(include_str!("../data/runtime-arrays.tsv")),
        "SYLE_NEW_ARRAY_ACCOUNT_RESULTS",
        Report::Resources,
    )
}
#[test]
fn mutable_borrow_accounting() {
    check(
        exclusive::cases(),
        "SYLE_EXCLUSIVE_ACCOUNT_RESULTS",
        Report::Exclusive,
    )
}
#[test]
fn algorithm_accounting() {
    check(
        algorithms::cases(),
        "SYLE_ALGORITHM_ACCOUNT_RESULTS",
        Report::Exclusive,
    )
}
#[test]
fn for_each_accounting() {
    check(
        cases::fixtures(include_str!("../data/for-each.tsv")),
        "SYLE_EACH_ACCOUNT_RESULTS",
        Report::Traversal,
    )
}
#[test]
fn sum_accounting() {
    check(
        cases::fixtures(include_str!("../data/aggregation.tsv")),
        "SYLE_SUM_ACCOUNT_RESULTS",
        Report::Traversal,
    )
}
#[test]
fn computational_accounting() {
    check(
        traversal::cases(),
        "SYLE_TRAVERSAL_ACCOUNT_RESULTS",
        Report::Traversal,
    )
}
#[test]
fn indexed_accounting() {
    check(
        cases::fixtures(include_str!("../data/indexed-traversal.tsv")),
        "SYLE_INDEXED_ACCOUNT_RESULTS",
        Report::Traversal,
    )
}
#[test]
fn record_accounting() {
    check(
        cases::fixtures(include_str!("../data/records.tsv")),
        "SYLE_RECORD_ACCOUNT_RESULTS",
        Report::Traversal,
    )
}
#[test]
fn structured_accounting() {
    check(
        structured::cases(),
        "SYLE_STRUCTURED_ACCOUNT_RESULTS",
        Report::Traversal,
    )
}
#[path = "advanced_text_cases.rs"]
mod advanced_text;
#[path = "contextual_cases.rs"]
mod contextual;
#[path = "controlled_english_cases.rs"]
mod controlled_english;
#[path = "declarative_cases.rs"]
#[allow(dead_code)] // The project harness consumes the complete case matrix.
mod declarative;
#[path = "interactive_io_cases.rs"]
mod interactive_io;
#[path = "library_cases.rs"]
mod library;
#[path = "loop_control_cases.rs"]
#[allow(dead_code)] // The project harness consumes the remaining case families.
mod loop_control;
#[path = "mutable_traversal_cases.rs"]
#[allow(dead_code)] // The conformance harness consumes the full corpus.
mod mutable_traversal;
#[path = "owned_alternative_cases.rs"]
mod owned_alternatives;
#[path = "module_cases.rs"]
mod project_cases;
#[path = "structured_return_cases.rs"]
#[allow(dead_code)] // The project harness consumes the non-ownership cases.
mod structured_returns;
#[path = "tagged_cases.rs"]
mod tagged;

#[test]
fn module_accounting() {
    project_accounting(
        project_cases::cases()
            .into_iter()
            .map(|tree| (tree, Vec::new())),
        "SYLE_MODULE_ACCOUNT_RESULTS",
    );
}

#[test]
fn library_accounting() {
    project_accounting(library::cases().into_iter(), "SYLE_LIBRARY_ACCOUNT_RESULTS");
}

#[test]
fn tagged_accounting() {
    project_accounting(
        tagged::accounted().into_iter(),
        "SYLE_TAGGED_ACCOUNT_RESULTS",
    );
}

#[test]
fn owned_alternative_accounting() {
    project_accounting(
        owned_alternatives::accounted().into_iter(),
        "SYLE_OWNED_ALTERNATIVE_ACCOUNT_RESULTS",
    );
}

#[test]
fn advanced_text_accounting() {
    project_accounting(
        advanced_text::accounted().into_iter(),
        "SYLE_ADVANCED_TEXT_ACCOUNT_RESULTS",
    );
}

#[test]
fn declarative_accounting() {
    project_accounting(
        declarative::accounted().into_iter(),
        "SYLE_DECLARATIVE_ACCOUNT_RESULTS",
    );
}

#[test]
fn controlled_english_accounting() {
    project_accounting(
        controlled_english::accounted().into_iter(),
        "SYLE_CONTROLLED_ENGLISH_ACCOUNT_RESULTS",
    );
}

#[test]
fn contextual_accounting() {
    project_accounting(
        contextual::accounted().into_iter(),
        "SYLE_CONTEXTUAL_ACCOUNT_RESULTS",
    );
}

#[test]
fn structured_return_accounting() {
    project_accounting(
        structured_returns::ownership().into_iter(),
        "SYLE_STRUCTURED_RETURN_ACCOUNT_RESULTS",
    );
}

#[test]
fn loop_control_accounting() {
    project_accounting(
        loop_control::ownership().into_iter(),
        "SYLE_LOOP_CONTROL_ACCOUNT_RESULTS",
    );
}

#[test]
fn mutable_traversal_accounting() {
    project_accounting(
        mutable_traversal::accounted().into_iter(),
        "SYLE_MUTABLE_TRAVERSAL_ACCOUNT_RESULTS",
    );
}

#[test]
fn interactive_io_accounting() {
    project_accounting(
        interactive_io::accounted().into_iter(),
        "SYLE_INTERACTIVE_IO_ACCOUNT_RESULTS",
    );
}

fn project_accounting(input: impl Iterator<Item = (project_cases::Tree, Vec<u8>)>, key: &str) {
    let input = input.filter_map(|(tree, input)| {
        let (tag, out) = match &tree.want[1] {
            project_cases::Expected::Run(tag, out) => (tag, out),
            project_cases::Expected::Reject(file, code) => {
                assert!(tree.files.contains_key(*file) && !code.is_empty());
                return None;
            }
        };
        let program = crate::compile_project(
            Path::new("main.syl"),
            &tree.files["main.syl"],
            Profile::P64,
            Edition::Evolution,
            &mut Timings::default(),
            |name| tree.load(name),
        )
        .unwrap_or_else(|e| panic!("{}: {e}", tree.id));
        let expected = format!("{tag}:{}", cases::hex(out.as_bytes()));
        Some((
            cases::Case {
                id: tree.id,
                edition: "evolution".into(),
                src: String::new(),
                input,
                want: [String::new(), expected],
                drops: tree.drops,
                fail: tree.fail,
            },
            program,
        ))
    });
    check_programs(input, key, Report::Traversal)
}
fn check(input: Vec<cases::Case>, key: &str, report: Report) {
    let programs = input.into_iter().filter_map(|case| {
        if case.edition == "genesis" || case.want[1].contains('@') {
            return None;
        }
        assert_eq!(case.edition, "evolution");
        let program = compile_edition(
            case.src.as_bytes(),
            Profile::P64,
            Edition::Evolution,
            &mut Timings::default(),
        )
        .unwrap();
        Some((case, program))
    });
    check_programs(programs, key, report)
}
fn check_programs(
    input: impl Iterator<Item = (cases::Case, crate::ir::Program)>,
    key: &str,
    report: Report,
) {
    let loans = !matches!(report, Report::Ownership);
    let detailed = matches!(
        report,
        Report::Resources | Report::Exclusive | Report::Traversal
    );
    let exclusive = matches!(report, Report::Exclusive | Report::Traversal);
    let traversal = matches!(report, Report::Traversal);
    let search = key == "SYLE_ADVANCED_TEXT_ACCOUNT_RESULTS";
    let mutable_traversal = key == "SYLE_MUTABLE_TRAVERSAL_ACCOUNT_RESULTS";
    let full_trace = matches!(
        key,
        "SYLE_DECLARATIVE_ACCOUNT_RESULTS"
            | "SYLE_CONTROLLED_ENGLISH_ACCOUNT_RESULTS"
            | "SYLE_CONTEXTUAL_ACCOUNT_RESULTS"
            | "SYLE_STRUCTURED_RETURN_ACCOUNT_RESULTS"
            | "SYLE_LOOP_CONTROL_ACCOUNT_RESULTS"
            | "SYLE_MUTABLE_TRAVERSAL_ACCOUNT_RESULTS"
    );
    let dir = Stage::create(&env::temp_dir()).unwrap();
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let obj = dir.0.join("account.obj");
    let cl = crate::msvc::tool_dir("cl.exe").unwrap().join("cl.exe");
    let mut compiler = Command::new(cl);
    compiler.current_dir(root).args([
        "/nologo",
        "/c",
        "/O1",
        "/GS",
        "/Zl",
        "/W4",
        "/WX",
        "/DSYLE_ACCOUNT",
    ]);
    if detailed {
        compiler.arg("/DSYLE_DETAIL");
    }
    let build = compiler
        .arg(format!("/Fo{}", obj.display()))
        .arg("runtime/windows.c")
        .env_remove("CL")
        .env_remove("_CL_")
        .output()
        .unwrap();
    assert!(build.status.success(), "{build:?}");
    let adapter = fs::read(obj).unwrap();
    let mut rows = String::from("id\tallocations\ttransfers\tviews\t");
    if loans {
        rows.push_str("loan_starts\tloan_forwards\tloan_ends\t");
    }
    rows.push_str("attempts\tfrees\tlive\tfail_at\texit\tstdout_hex\tstderr_hex\texact_events");
    if detailed {
        rows.push_str("\ttext_accesses\tallocation_sizes\tindexed_reservations\tlength_queries\tarray_reads\tarray_writes\tinitializations");
    }
    if exclusive {
        rows.push_str(
            "\texclusive_starts\texclusive_forwards\tsuspensions\trestorations\tactive_accesses",
        );
    }
    if traversal {
        rows.push_str("\ttraversal_starts");
    }
    if search {
        rows.push_str("\tsearch_comparisons\tsearch_bounds");
    }
    if full_trace {
        rows.push_str("\tseals");
        if mutable_traversal {
            rows.push_str("\telement_starts\telement_indices");
        }
        rows.push_str("\tevents");
    }
    rows.push('\n');
    for (case, program) in input {
        let mut times = Timings::default();
        let object = backend::emit(&program, &mut times, loans).unwrap();
        let exe = dir.0.join("account.exe");
        link_with_runtime(&object, &exe, &mut times, Edition::Evolution, &adapter).unwrap();
        let mut heap = observer::resources::Resources::default();
        heap.fail = case.fail;
        heap.detailed = detailed;
        let mut out = Vec::new();
        let result =
            observer::observe_resources(&program, &mut &case.input[..], &mut out, &mut heap);
        let tag = if result.starts_with('R') {
            result
        } else {
            out.extend_from_slice(format!("{result}\n").as_bytes());
            "ok".into()
        };
        assert_eq!(
            format!("{tag}:{}", cases::hex(&out)),
            case.want[1],
            "{}",
            case.id
        );
        let (status, stdout, stderr) = run(&dir.0, case.fail, &case.input, false);
        assert_eq!(stdout, out, "{}", case.id);
        let mut events = vec![];
        let mut end = None;
        let mut diagnostic = String::new();
        for line in stderr.lines() {
            if let Some(event) = line.strip_prefix('@') {
                assert!(end.is_none());
                let kind = event.as_bytes()[0] as char;
                let id = event[1..].parse::<i128>().unwrap();
                if kind == 'Z' {
                    end = Some(id)
                } else {
                    events.push((kind, id))
                }
            } else {
                diagnostic.push_str(line);
                diagnostic.push('\n')
            }
        }
        assert!(!stderr.contains('\r') && stderr.ends_with('\n'));
        assert_eq!(end, Some(case.drops.len() as i128), "{}: {stderr}", case.id);
        let mut comparisons = Vec::new();
        let mut bounds = Vec::new();
        assert_eq!(events.len(), heap.events.len(), "{}", case.id);
        for (&actual, &expected) in events.iter().zip(&heap.events) {
            if search && actual.0 == 'q' && expected.0 == 'q' {
                assert!(
                    (0..=expected.1).contains(&actual.1),
                    "{}: {actual:?} exceeds {expected:?}",
                    case.id
                );
                comparisons.push(actual.1.to_string());
                bounds.push(expected.1.to_string());
            } else {
                assert_eq!(actual, expected, "{}", case.id);
            }
        }
        let freed: Vec<_> = events
            .iter()
            .filter_map(|&(k, id)| (k == 'F').then_some(id))
            .collect();
        assert_eq!(freed, case.drops, "{}", case.id);
        assert_eq!(status, i32::from(tag != "ok"));
        assert_eq!(
            diagnostic,
            if tag == "ok" {
                String::new()
            } else {
                format!("{tag}\n")
            }
        );
        let count = |k| events.iter().filter(|e| e.0 == k).count();
        rows.push_str(&format!(
            "{}\t{}\t{}\t{}\t",
            case.id,
            count('A'),
            count('M'),
            count('V')
        ));
        if loans {
            rows.push_str(&format!("{}\t{}\t{}\t", count('B'), count('L'), count('E')));
        }
        rows.push_str(&format!(
            "{}\t{}\t0\t{}\t{status}\t{}\t{}\tPASS",
            count('D'),
            count('F'),
            case.fail,
            cases::hex(&stdout),
            cases::hex(diagnostic.as_bytes())
        ));
        if detailed {
            let sizes = events
                .iter()
                .filter(|&(kind, _)| matches!(*kind, 't' | 'i' | 'b'))
                .map(|(kind, bytes)| format!("{kind}{bytes}"))
                .collect::<Vec<_>>();
            assert_eq!(sizes.len(), count('A'), "{}", case.id);
            if case.id == "DA-003" {
                assert_eq!(sizes, ["i32"]);
                assert_eq!((count('J'), count('I'), count('N')), (0, 0, 1));
            }
            rows.push_str(&format!(
                "\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                count('T'),
                sizes.join(","),
                count('P'),
                count('N'),
                count('I'),
                count('W'),
                count('J')
            ));
            if matches!(case.id.as_str(), "AR-001" | "AR-002") {
                let mutated = usize::from(case.id == "AR-002");
                assert_eq!(sizes, ["i56"]);
                assert_eq!(
                    (count('J'), count('I'), count('P'), count('W')),
                    (3, 1, mutated, mutated)
                );
            }
        }
        if exclusive {
            rows.push_str(&format!(
                "\t{}\t{}\t{}\t{}\t0",
                count('X'),
                count('Y'),
                count('S'),
                count('U')
            ));
            match case.id.as_str() {
                "MB-001" => assert_eq!(
                    (count('A'), count('X'), count('W'), count('F')),
                    (1, 1, 1, 1)
                ),
                "MB-029" => assert_eq!(
                    (count('X'), count('Y'), count('W'), count('S') - count('U')),
                    (1, 1, 0, 1)
                ),
                "MB-033" => assert_eq!(
                    (count('X'), count('Y'), count('W'), count('S') - count('U')),
                    (1, 128, 128, 128)
                ),
                "AA-011" => assert_eq!(
                    (count('A'), count('X'), count('W'), count('F')),
                    (1, 1, 8, 1)
                ),
                "FE-003" | "SM-004" => assert_eq!(
                    (count('A'), count('H'), count('N'), count('I'), count('F')),
                    (1, 1, 1, 0, 1)
                ),
                "FE-006" | "SM-032" => assert_eq!(
                    (count('A'), count('H'), count('S'), count('U'), count('W')),
                    (1, 1, 1, 1, 1)
                ),
                "SM-008" => assert_eq!(
                    (count('A'), count('H'), count('N'), count('I'), count('F')),
                    (1, 1, 1, 3, 1)
                ),
                "TS-wide" => assert_eq!(
                    (count('A'), count('H'), count('N'), count('I'), count('F')),
                    (2, 129, 129, 129, 2)
                ),
                "IT-003" => assert_eq!(
                    (count('A'), count('H'), count('I'), count('F')),
                    (1, 1, 0, 1)
                ),
                "IT-008" => assert_eq!(
                    (count('A'), count('H'), count('S'), count('U'), count('W')),
                    (1, 1, 1, 1, 1)
                ),
                "IT-016" => assert_eq!(
                    (count('A'), count('H'), count('N'), count('I'), count('F')),
                    (1, 1, 1, 4096, 1)
                ),
                "RC-008" => assert_eq!((count('A'), count('F'), count('M')), (0, 0, 0)),
                "RC-007" => assert_eq!(
                    (count('A'), count('H'), count('E'), count('F')),
                    (2, 1, 2, 2)
                ),
                _ => {}
            }
        }
        if traversal {
            rows.push_str(&format!("\t{}", count('H')));
        }
        if search {
            match case.id.as_str() {
                "text-account-read-only" => {
                    assert_eq!(
                        (count('A'), count('F'), count('B'), count('T')),
                        (2, 2, 8, 8)
                    );
                }
                "text-account-reverse-independent" => {
                    assert_eq!((count('A'), count('F')), (3, 3));
                }
                "text-account-max-repetitive-match" | "text-account-max-repetitive-miss" => {
                    assert_eq!(bounds, ["262144"]);
                    assert!(comparisons[0].parse::<u32>().unwrap() >= 65_536);
                }
                _ => {}
            }
            rows.push_str(&format!(
                "\t{}\t{}",
                comparisons.join(","),
                bounds.join(",")
            ));
        }
        if full_trace {
            use std::fmt::Write;
            write!(rows, "\t{}", count('K')).unwrap();
            if mutable_traversal {
                let indices = events
                    .iter()
                    .filter(|event| event.0 == 'j')
                    .map(|(_, index)| index.to_string())
                    .collect::<Vec<_>>();
                assert_eq!(count('Q'), indices.len(), "{}", case.id);
                write!(rows, "\t{}\t{}", count('Q'), indices.join(",")).unwrap();
            }
            rows.push('\t');
            for (index, (kind, value)) in events.iter().enumerate() {
                if index != 0 {
                    rows.push(',');
                }
                write!(rows, "{kind}{value}").unwrap();
            }
        }
        rows.push('\n');
        assert_eq!(
            count('B') + count('L') + count('P') + count('X') + count('Y') + count('Q'),
            count('E')
        );
        if tag == "ok" {
            assert_eq!(count('S'), count('U'));
        } else {
            assert!(count('U') <= count('S'));
        }
        if case.id == "BR-F-001" {
            assert_eq!(
                (count('A'), count('M'), count('B'), count('V')),
                (1, 1, 1, 2)
            );
            let (status, stdout, trace) = run(&dir.0, 0, &[], true);
            assert_eq!(status, 1);
            assert!(stdout.is_empty());
            assert_eq!(
                trace,
                "@A00000001\n@M00000001\n@B00000001\n@V00000001\n@E00000001\n@D00000001\n@F00000001\n@Z00000001\nR004\n"
            );
            let errors = trace.lines().last().unwrap();
            rows.push_str(&format!(
                "BR-IO\t1\t1\t1\t1\t0\t1\t1\t1\t0\t0\t{status}\t{}\t{}\tPASS\n",
                cases::hex(&stdout),
                cases::hex(format!("{errors}\n").as_bytes())
            ));
        }
        if case.id == "OW-003" {
            let (status, _, trace) = run(&dir.0, 0, &[], true);
            assert_eq!(status, 1);
            assert_eq!(
                trace,
                "@A00000001\n@M00000001\n@V00000001\n@D00000001\n@F00000001\n@Z00000001\nR004\n"
            );
        }
        if matches!(case.id.as_str(), "FE-008" | "SM-007") {
            let (status, stdout, trace) = run(&dir.0, 0, &[], true);
            assert_eq!(status, 1);
            assert!(stdout.is_empty());
            assert_eq!(
                trace,
                concat!(
                    "@A00000001\n@i00000056\n@J00000001\n@J00000001\n@J00000001\n@M00000001\n",
                    "@B00000001\n@H00000001\n@N00000001\n@I00000001\n",
                    "@A00000002\n@t00000037\n@M00000002\n@E00000001\n",
                    "@D00000002\n@F00000002\n@D00000001\n@F00000001\n@Z00000002\nR004\n"
                ),
                "{}",
                case.id
            );
        }
        remove_finished_image(&exe).unwrap();
    }
    if let Some(path) = env::var_os(key) {
        fs::write(path, rows).unwrap()
    }
}

#[path = "finished_image.rs"]
mod finished_image;
use finished_image::remove_finished_image;

fn run(dir: &Path, fail: usize, input: &[u8], bad_output: bool) -> (i32, Vec<u8>, String) {
    let file = |name: &str| dir.join(name);
    fs::write(file("in"), input).unwrap();
    let stdout = if bad_output {
        fs::File::open(file("in")).unwrap()
    } else {
        fs::File::create(file("out")).unwrap()
    };
    let mut child = Command::new(file("account.exe"))
        .env("SYLE_TEST_FAIL", fail.to_string())
        .stdin(Stdio::from(fs::File::open(file("in")).unwrap()))
        .stdout(stdout)
        .stderr(fs::File::create(file("err")).unwrap())
        .spawn()
        .unwrap();
    let start = Instant::now();
    let status = loop {
        if let Some(s) = child.try_wait().unwrap() {
            break s;
        }
        if start.elapsed() > Duration::from_secs(10) {
            let _ = child.kill();
            child.wait().unwrap();
            panic!("accounting timeout")
        }
        std::thread::sleep(Duration::from_millis(5));
    };
    (
        status.code().unwrap(),
        fs::read(file(if bad_output { "in" } else { "out" })).unwrap(),
        fs::read_to_string(file("err")).unwrap(),
    )
}

fn byte_accounting_runtime(directory: &Path) -> Vec<u8> {
    let adapter = directory.join("account.obj");
    let cl = crate::msvc::tool_dir("cl.exe").unwrap().join("cl.exe");
    let compiled = Command::new(cl)
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .args([
            "/nologo",
            "/c",
            "/O1",
            "/GS",
            "/Zl",
            "/W4",
            "/WX",
            "/DSYLE_ACCOUNT",
            "/DSYLE_DETAIL",
        ])
        .arg(format!("/Fo{}", adapter.display()))
        .arg("runtime/windows.c")
        .env_remove("CL")
        .env_remove("_CL_")
        .output()
        .unwrap();
    assert!(compiled.status.success(), "{compiled:?}");
    fs::read(adapter).unwrap()
}

#[test]
fn byte_file_native_progress_and_cleanup() {
    const SOURCE: &[u8] = b"Require input file source Require output file destination \
        Display \"before\" keep=[7] data=Read bytes from source at offset 0 up to 4 End read \
        Display length(data) Write bytes from data to destination End write Yield keep[0]";
    let mut times = Timings::default();
    let program = compile_edition(SOURCE, Profile::P64, Edition::Evolution, &mut times).unwrap();
    let object = backend::emit(&program, &mut times, true).unwrap();

    // A full audit supplies the staged CLI, keeping the exact inherited
    // handle transport in the production launcher. Cargo's lib-only test
    // target also validates native object generation without a CLI binary.
    let Some(host) = env::var_os("SYLE_RAW_BYTE_TEST_HOST") else {
        return;
    };
    let directory = Stage::create(&env::temp_dir()).unwrap();
    let runtime = byte_accounting_runtime(&directory.0);
    let exe = directory.0.join("byte-test.exe");
    link_with_runtime(&object, &exe, &mut times, Edition::Evolution, &runtime).unwrap();
    let input = [0, 255, 4, 128];
    let input_path = directory.0.join("source.bin");
    fs::write(&input_path, input).unwrap();
    let mut rows = String::from(
        "id\tstdin_hex\tstdout_hex\tstderr_hex\texit\tinput_file_hex\toutput_file_hex\tallocations\tinitialized\tfrees\tloan_starts\tloan_ends\tresult\n",
    );
    for (label, read_mode, write_mode, alloc, code, stdout, output, counts) in [
        (
            "file-account-short",
            "short",
            "short",
            "0",
            "",
            "before\n4\n7\n",
            &input[..],
            [2, 5, 2, 3],
        ),
        (
            "file-account-write-fail",
            "",
            "fail",
            "0",
            "R011\n",
            "before\n4\n",
            &input[..1],
            [2, 5, 2, 2],
        ),
        (
            "file-account-write-zero",
            "",
            "zero",
            "0",
            "R011\n",
            "before\n4\n",
            &input[..1],
            [2, 5, 2, 2],
        ),
        (
            "file-account-write-count",
            "",
            "impossible",
            "0",
            "R011\n",
            "before\n4\n",
            &input[..1],
            [2, 5, 2, 2],
        ),
        (
            "file-account-read-fail",
            "fail",
            "",
            "0",
            "R011\n",
            "before\n",
            &[][..],
            [1, 1, 1, 0],
        ),
        (
            "file-account-read-count",
            "impossible",
            "",
            "0",
            "R011\n",
            "before\n",
            &[][..],
            [1, 1, 1, 0],
        ),
        (
            "file-account-allocation",
            "",
            "",
            "2",
            "R006\n",
            "before\n",
            &[][..],
            [1, 1, 1, 0],
        ),
    ] {
        let name = format!("{label}.bin");
        let result = Command::new(&host)
            .arg("run")
            .arg(&exe)
            .args(["--input", "entry::source=source.bin", "--output"])
            .arg(format!("entry::destination={name}"))
            .env("SYLE_TEST_FILE_READ", read_mode)
            .env("SYLE_TEST_FILE_WRITE", write_mode)
            .env("SYLE_TEST_FAIL", alloc)
            .output()
            .unwrap();
        let exit = i32::from(!code.is_empty());
        assert_eq!(result.status.code(), Some(exit), "{label}: {result:?}");
        assert_eq!(result.stdout, stdout.as_bytes(), "{label}");
        let stderr = String::from_utf8(result.stderr).unwrap();
        let diagnostic: String = stderr
            .lines()
            .filter(|line| !line.starts_with('@'))
            .flat_map(|line| [line, "\n"])
            .collect();
        assert_eq!(diagnostic, code, "{label}");
        let count = |kind| {
            stderr
                .lines()
                .filter(|line| line.as_bytes().get(1) == Some(&kind) && line.starts_with('@'))
                .count()
        };
        let [allocations, initialized, frees, starts] = counts;
        assert_eq!(
            [
                count(b'A'),
                count(b'J'),
                count(b'F'),
                count(b'B'),
                count(b'E')
            ],
            [allocations, initialized, frees, starts, starts],
            "{label}: {stderr}"
        );
        assert_eq!(count(b'Z'), 1, "{label}");
        let output_path = directory.0.join(name);
        assert_eq!(fs::read(&output_path).unwrap(), output, "{label}");
        fs::remove_file(output_path).unwrap();
        assert_eq!(fs::read(&input_path).unwrap(), input);
        use std::fmt::Write as _;
        writeln!(
            rows, "{label}\t-\t{}\t{}\t{exit}\t{}\t{}\t{allocations}\t{initialized}\t{frees}\t{starts}\t{starts}\tPASS",
            cases::hex(stdout.as_bytes()), cases::hex(diagnostic.as_bytes()), cases::hex(&input), cases::hex(output),
        ).unwrap();
    }
    fs::remove_file(input_path).unwrap();
    if let Some(output) = env::var_os("SYLE_RAW_BYTE_ACCOUNT_RESULTS") {
        fs::write(output, rows).unwrap();
    }
}

#[test]
fn scanner_bootstrap_native_accounting() {
    let Some(ir) = env::var_os("SYLE_SCANNER_ACCOUNT_IR") else {
        return;
    };
    let host = env::var_os("SYLE_RAW_BYTE_TEST_HOST").expect("staged production grant launcher");
    let source = include_bytes!("../../examples/evolution/bootstrap/scan-tape.syl");
    let bootstrap = crate::bootstrap_scanner_wire::decode(&fs::read(ir).unwrap()).unwrap();
    assert_eq!(bootstrap.profile(), Profile::P64);
    assert_eq!(bootstrap.modules()[0].source_len, source.len());
    let mut times = Timings::default();
    let production = compile_edition(source, Profile::P64, Edition::Evolution, &mut times).unwrap();
    let directory = Stage::create(&env::temp_dir()).unwrap();
    let runtime = byte_accounting_runtime(&directory.0);
    let images = [
        directory.0.join("bootstrap.exe"),
        directory.0.join("production.exe"),
    ];
    for (program, image) in [bootstrap, production].iter().zip(&images) {
        let object = backend::emit(program, &mut times, true).unwrap();
        link_with_runtime(&object, image, &mut times, Edition::Evolution, &runtime).unwrap();
    }

    let small = b"Yield 7\n";
    let large = [b' '; 2049];
    let tape = b"SYLT\x01\x00\x08\x00\x06\x00\x00\x05\x00\x02\x06\x00\x07\x00\x00\x08\x00\x08\x00";
    let mut rows = String::from(
        "case\texit\tstdout_hex\tdiagnostic_hex\ttape_hex\tallocations\tfrees\tloan_starts\tloan_ends\tresult\n",
    );
    for (label, input, output_grant, exit, stdout, diagnostic, expected_tape) in [
        (
            "success",
            small.as_slice(),
            true,
            0,
            "0\n",
            "",
            tape.as_slice(),
        ),
        (
            "source-cap",
            large.as_slice(),
            true,
            0,
            "ERROR B101 0 0\n1\n",
            "",
            &[],
        ),
        (
            "missing-output",
            small.as_slice(),
            false,
            1,
            "",
            "R009\n",
            &[],
        ),
    ] {
        let input_path = directory.0.join("source.bin");
        fs::write(&input_path, input).unwrap();
        let mut runs = Vec::new();
        for (role, image) in ["bootstrap", "production"].into_iter().zip(&images) {
            let output = format!("{label}-{role}.bin");
            let mut command = Command::new(&host);
            command
                .arg("run")
                .arg(image)
                .args(["--input", "entry::source=source.bin"])
                .env_remove("SYLE_TEST_FILE_READ")
                .env_remove("SYLE_TEST_FILE_WRITE")
                .env_remove("SYLE_TEST_FAIL");
            if output_grant {
                command.args(["--output", &format!("entry::tape={output}")]);
            }
            let result = command.output().unwrap();
            assert_eq!(
                result.status.code(),
                Some(exit),
                "{label}/{role}: {result:?}"
            );
            assert_eq!(result.stdout, stdout.as_bytes(), "{label}/{role}");
            let output_path = directory.0.join(output);
            if output_grant {
                assert_eq!(
                    fs::read(output_path).unwrap(),
                    expected_tape,
                    "{label}/{role}"
                );
            } else {
                assert!(!output_path.exists(), "{label}/{role}: ungranted output");
            }
            assert_eq!(
                fs::read(&input_path).unwrap(),
                input,
                "{label}/{role}: source"
            );
            runs.push(String::from_utf8(result.stderr).unwrap());
        }
        assert!(
            runs[0] == runs[1],
            "{label}: native diagnostic or trace differs"
        );
        let trace = &runs[0];
        let [allocations, frees, starts, ends] = bootstrap_account_trace(label, trace, diagnostic);
        assert!(
            allocations > 0 && starts > 0,
            "{label}: expected resource activity"
        );
        use std::fmt::Write as _;
        writeln!(
            rows,
            "{label}\t{exit}\t{}\t{}\t{}\t{allocations}\t{frees}\t{starts}\t{ends}\tPASS",
            cases::hex(stdout.as_bytes()),
            cases::hex(diagnostic.as_bytes()),
            cases::hex(expected_tape),
        )
        .unwrap();
    }
    if let Some(output) = env::var_os("SYLE_SCANNER_ACCOUNT_RESULTS") {
        fs::write(output, rows).unwrap();
    }
}

fn bootstrap_account_trace(label: &str, trace: &str, diagnostic: &str) -> [usize; 4] {
    let mut observed_diagnostic = String::new();
    let mut owners = std::collections::BTreeSet::new();
    let mut loans = Vec::new();
    let (mut allocations, mut frees, mut starts, mut ends) = (0, 0, 0, 0);
    let mut completion = None;
    for line in trace.split_inclusive('\n') {
        if !line.starts_with('@') {
            observed_diagnostic.push_str(line);
            continue;
        }
        assert!(completion.is_none(), "{label}: event after completion");
        assert_eq!(line.len(), 11, "{label}: bad accounting event {line:?}");
        let id: usize = line[2..10].parse().unwrap();
        match line.as_bytes()[1] {
            b'A' => {
                assert!(owners.insert(id), "{label}: duplicate allocation {id}");
                allocations += 1;
            }
            b'F' => {
                assert!(
                    !loans.contains(&id) && owners.remove(&id),
                    "{label}: invalid free {id}"
                );
                frees += 1;
            }
            b'B' | b'L' | b'P' | b'Q' | b'X' | b'Y' => {
                assert!(owners.contains(&id), "{label}: loan from dead owner {id}");
                loans.push(id);
                starts += 1;
            }
            b'E' => {
                assert_eq!(loans.pop(), Some(id), "{label}: mismatched loan end");
                ends += 1;
            }
            b'Z' => completion = Some(id),
            _ => {}
        }
    }
    assert_eq!(observed_diagnostic, diagnostic, "{label}");
    assert_eq!(completion, Some(allocations), "{label}: runtime completion");
    assert!(
        owners.is_empty() && loans.is_empty(),
        "{label}: live resources or loans"
    );
    assert_eq!((allocations, starts), (frees, ends), "{label}");
    [allocations, frees, starts, ends]
}

#[cfg(windows)]
fn bootstrap_account_digest(path: &Path) -> String {
    let system = crate::msvc::setting_path("SystemRoot")
        .unwrap()
        .unwrap()
        .join("System32");
    let result = Command::new(system.join("certutil.exe"))
        .current_dir(path.parent().unwrap())
        .arg("-hashfile")
        .arg(path.file_name().unwrap())
        .arg("SHA256")
        .output()
        .unwrap();
    assert!(result.status.success(), "{}: {result:?}", path.display());
    String::from_utf8_lossy(&result.stdout)
        .lines()
        .map(str::trim)
        .find(|line| line.len() == 64 && line.bytes().all(|byte| byte.is_ascii_hexdigit()))
        .unwrap()
        .to_ascii_lowercase()
}

#[cfg(windows)]
fn bootstrap_account_bundle(source: &[u8], tree: &[u8]) -> Vec<u8> {
    let mut bundle = b"SYLS\x01\x00\x40\x00".to_vec();
    bundle.extend(u16::try_from(source.len()).unwrap().to_le_bytes());
    bundle.extend(u16::try_from(tree.len()).unwrap().to_le_bytes());
    let (low, high) = bundle
        .iter()
        .chain(source)
        .chain(tree)
        .fold((0u32, 0u32), |(a, b), byte| {
            let a = (a + u32::from(*byte)) % 65_521;
            (a, (b + a) % 65_521)
        });
    bundle.extend((low as u16).to_le_bytes());
    bundle.extend((high as u16).to_le_bytes());
    bundle.extend_from_slice(source);
    bundle.extend_from_slice(tree);
    bundle
}

#[cfg(windows)]
#[test]
fn nominal_bootstrap_native_accounting() {
    use crate::ir::FileMode;
    use std::{
        fmt::Write as _,
        io::Read,
        os::windows::fs::MetadataExt,
        path::{Component, Prefix},
    };

    let Some(artifact_root) =
        crate::msvc::setting_path("SYLE_BOOTSTRAP_V4_ACCOUNT_IR_DIR").unwrap()
    else {
        return;
    };
    let host = crate::msvc::setting_path("SYLE_RAW_BYTE_TEST_HOST")
        .unwrap()
        .expect("staged production grant launcher");
    let scratch = crate::msvc::setting_path("SYLE_BOOTSTRAP_V4_ACCOUNT_SCRATCH")
        .unwrap()
        .expect("protected local scratch for test-only images");
    assert!(
        matches!(scratch.components().next(), Some(Component::Prefix(p)) if
            matches!(p.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_)))
            && scratch.parent().is_some()
    );
    for path in scratch.ancestors() {
        let metadata = fs::symlink_metadata(path).unwrap();
        assert!(
            metadata.is_dir() && metadata.file_attributes() & 0x400 == 0,
            "accounting scratch must be physical: {}",
            path.display()
        );
    }
    let directory = Stage::create(&scratch).unwrap();
    let components = [
        (
            "parser",
            29_006u64,
            "5d23ff0e748fa0428396f8059a1c252baede2e0866d5df8987ea98a760e2826e",
            include_bytes!("../../examples/evolution/bootstrap/parse-tape.syl").as_slice(),
            "87dbc26a22bebb9241a05d17740a20f08e6283774199742ce64a5787c305b93d",
            "tape",
            "tree",
            3,
        ),
        (
            "analyzer",
            48_652,
            "05fd9c588c9cf03c0401620fca9392e51eff73bc6912501e4a2eec3fa9481968",
            include_bytes!("../../examples/evolution/bootstrap/analyze-tree.syl").as_slice(),
            "833041eec15198e50fb90f46c6bf8165ce9eb771efdf9c8553215436b02d93b5",
            "bundle",
            "resolved",
            2,
        ),
        (
            "lowerer",
            41_696,
            "9c24f055cdfc4fdc5e165981c25867a70f68d26e91507429a56435dbedda254b",
            include_bytes!("../../examples/evolution/bootstrap/lower-ir.syl").as_slice(),
            "0a8712401c13983cb00e3a0e0c999ad122326f198fecdd900b88191c4f56523e",
            "resolved",
            "ir",
            2,
        ),
    ];
    let programs = components.map(
        |(role, size, digest, source, source_digest, input, output, _)| {
            let filename = format!("{role}.syei");
            let mut artifact = Vec::new();
            fs::File::open(artifact_root.join(&filename))
                .unwrap()
                .take(size + 1)
                .read_to_end(&mut artifact)
                .unwrap();
            assert_eq!(artifact.len() as u64, size, "{role}: v4 artifact length");
            let captured = directory.0.join(filename);
            fs::File::create_new(&captured)
                .unwrap()
                .write_all(&artifact)
                .unwrap();
            assert_eq!(bootstrap_account_digest(&captured), digest, "{role}: v4 IR");
            let captured = directory.0.join(format!("{role}.syl"));
            fs::File::create_new(&captured)
                .unwrap()
                .write_all(source)
                .unwrap();
            assert_eq!(
                bootstrap_account_digest(&captured),
                source_digest,
                "{role}: source"
            );

            let rebuilt = crate::bootstrap_scanner_wire::decode_nominal_for_observation(&artifact)
                .unwrap_or_else(|error| panic!("{role}: {error}"));
            let reference = compile_edition(
                source,
                Profile::P64,
                Edition::Evolution,
                &mut Timings::default(),
            )
            .unwrap_or_else(|error| panic!("{role}: {error:?}"));
            for program in [&rebuilt, &reference] {
                assert_eq!(program.profile(), Profile::P64, "{role}");
                assert_eq!(program.modules().len(), 1, "{role}");
                assert_eq!(program.modules()[0].source_len, source.len(), "{role}");
                let ports: Vec<_> = program
                    .file_capabilities()
                    .iter()
                    .map(|port| (port.module, port.mode, port.name.as_str()))
                    .collect();
                assert_eq!(
                    ports,
                    [(0, FileMode::Input, input), (0, FileMode::Output, output)],
                    "{role}"
                );
            }
            [rebuilt, reference]
        },
    );
    let runtime = byte_accounting_runtime(&directory.0);
    let mut rows = String::from(
        "component\tcase\tir_sha256\tsource_sha256\trebuilt_image_sha256\treference_image_sha256\tfail_at\tinput_hex\texit\tstdout_hex\tdiagnostic_hex\toutput_hex\ttrace_sha256\tallocations\tfrees\tloan_starts\tloan_ends\tresult\n",
    );
    // Frozen SYL-032 integer fixture and historical scanner token tape.
    let source = b"Yield -0.";
    let mut input = b"SYLT\x01\x00\x09\x00\x06\x00\x00\x05\x00\x02\x06\x00\x08\x00\x07\x08\x00\x09\x00\x00\x09\x00\x09\x00".to_vec();
    for ((role, _, digest, _, source_digest, port_in, port_out, fail_at), programs) in
        components.into_iter().zip(programs)
    {
        let stage = Stage::create(&directory.0).unwrap();
        fs::write(stage.0.join("input.bin"), &input).unwrap();
        let images = ["rebuilt.exe", "reference.exe"].map(|name| stage.0.join(name));
        for (program, image) in programs.iter().zip(&images) {
            let mut times = Timings::default();
            let object = backend::emit(program, &mut times, true).unwrap();
            link_with_runtime(&object, image, &mut times, Edition::Evolution, &runtime).unwrap();
        }
        let [rebuilt_digest, reference_digest] = images
            .each_ref()
            .map(|image| bootstrap_account_digest(image));
        let mut accepted = None;
        for (label, grant_output, fail, stdout, diagnostic) in [
            ("success", true, 0, "0\n", ""),
            ("missing-output", false, 0, "", "R009\n"),
            ("allocation-fault", true, fail_at, "", "R006\n"),
        ] {
            let id = format!("{role}/{label}");
            let exit = i32::from(!diagnostic.is_empty());
            let mut runs = Vec::new();
            for (name, image) in ["rebuilt", "reference"].into_iter().zip(&images) {
                let output = format!("{label}-{name}.bin");
                let mut command = Command::new(&host);
                command
                    .arg("run")
                    .arg(image)
                    .args(["--input", &format!("entry::{port_in}=input.bin")])
                    .env_remove("SYLE_TEST_FILE_READ")
                    .env_remove("SYLE_TEST_FILE_WRITE")
                    .env("SYLE_TEST_FAIL", fail.to_string());
                if grant_output {
                    command.args(["--output", &format!("entry::{port_out}={output}")]);
                }
                let result = command.output().unwrap();
                assert_eq!(result.status.code(), Some(exit), "{id}/{name}: {result:?}");
                assert_eq!(result.stdout, stdout.as_bytes(), "{id}/{name}");
                assert_eq!(
                    fs::read(stage.0.join("input.bin")).unwrap(),
                    input,
                    "{id}/{name}"
                );
                let output_path = stage.0.join(output);
                let bytes = if grant_output {
                    Some(fs::read(output_path).unwrap())
                } else {
                    assert!(
                        !output_path.try_exists().unwrap(),
                        "{id}/{name}: ungranted file"
                    );
                    None
                };
                runs.push((String::from_utf8(result.stderr).unwrap(), bytes));
            }
            assert!(runs[0] == runs[1], "{id}: native trace or output differs");
            let (trace, output) = runs.pop().unwrap();
            let [allocations, frees, starts, ends] =
                bootstrap_account_trace(&id, &trace, diagnostic);
            assert!(
                allocations > 0 && starts > 0,
                "{id}: expected resource activity"
            );
            if fail > 0 {
                assert_eq!(allocations, fail - 1, "{id}: injected allocation attempt");
                assert_eq!(
                    output.as_deref(),
                    Some(b"".as_slice()),
                    "{id}: fault output"
                );
            }
            let trace_path = stage.0.join(format!("{label}.stderr"));
            fs::write(&trace_path, trace).unwrap();
            let trace_digest = bootstrap_account_digest(&trace_path);
            let output_hex = output
                .as_ref()
                .map_or_else(|| "-".to_owned(), |bytes| cases::hex(bytes));
            writeln!(
                rows,
                "{role}\t{label}\t{digest}\t{source_digest}\t{rebuilt_digest}\t{reference_digest}\t{fail}\t{}\t{exit}\t{}\t{}\t{output_hex}\t{trace_digest}\t{allocations}\t{frees}\t{starts}\t{ends}\tPASS",
                cases::hex(&input), cases::hex(stdout.as_bytes()), cases::hex(diagnostic.as_bytes()),
            ).unwrap();
            if exit == 0 {
                accepted = output;
            }
        }
        let accepted = accepted.unwrap();
        input = if role == "parser" {
            assert_eq!(accepted, b"SYLA\x01\x00\x09\x00\x02\x00\x01\x06\x00\x08\x00\x00\x00\x00\x00\x06\x06\x00\x08\x00\x01\x00\x00\x00");
            bootstrap_account_bundle(source, &accepted)
        } else {
            accepted
        };
    }
    assert_eq!(
        crate::bootstrap_ir_wire::decode(&input).unwrap().profile(),
        Profile::P64
    );
    if let Some(output) = crate::msvc::setting_path("SYLE_BOOTSTRAP_V4_ACCOUNT_RESULTS").unwrap() {
        fs::File::create_new(output)
            .unwrap()
            .write_all(rows.as_bytes())
            .unwrap();
    }
}
