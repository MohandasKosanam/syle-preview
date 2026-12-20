//! Source-only Stage B replay of the exact captured compiler and capacity projects.
use super::*;
use crate::bootstrap_successor_reference::read16;
use crate::{
    bootstrap_scanner_wire::decode_tagged_for_observation,
    test_observer::{
        ByteFile, ByteFiles, observe_resources_with_files_bounded, resources::Resources,
    },
};

const REPLAY_FUEL: usize = 12_000_000_000;
const UNIT_LIMIT: usize = 2 * 1024 * 1024;
const ARTIFACT_LIMIT: usize = 16 * 1024 * 1024;

#[derive(Clone, Copy, PartialEq, Eq)]
enum ReplayProfile {
    Tagged,
    Generic,
    Text,
    TextOps,
}

impl ReplayProfile {
    fn resolved_version(self) -> u8 {
        match self {
            Self::Tagged => 5,
            Self::Generic => 6,
            Self::Text => 7,
            Self::TextOps => 8,
        }
    }

    fn ir_version(self) -> u8 {
        match self {
            Self::Tagged => 10,
            Self::Generic => 11,
            Self::Text => 12,
            Self::TextOps => 13,
        }
    }

    fn decode(self, bytes: &[u8]) -> Result<Program, String> {
        match self {
            Self::Tagged => decode_tagged_for_observation(bytes),
            Self::Generic => crate::bootstrap_scanner_wire::decode_generics_for_observation(bytes),
            Self::Text => crate::bootstrap_scanner_wire::decode_text_for_observation(bytes),
            Self::TextOps => crate::bootstrap_scanner_wire::decode_text_ops_for_observation(bytes),
        }
    }
}

fn normalize_text_syntax(mut ast: Vec<u8>) -> Vec<u8> {
    // Compare exact source frames and row payloads after verifying and projecting
    // the deliberate Stage D SYEP version change.
    let mut cursor = 0;
    while cursor < ast.len() {
        assert_eq!(&ast[cursor..cursor + 8], b"SYEP\x06\x02\x00\x01");
        ast[cursor + 4] = 5;
        cursor += 16 + 18 * read16(&ast, cursor + 10);
    }
    assert_eq!(cursor, ast.len());
    ast
}

// The parsed project must be framed in the receipt's original source order.
pub(super) fn ordered_units(mut snapshot: &[u8]) -> Vec<(&str, &[u8])> {
    assert_eq!(&snapshot[..5], b"SYMS\x05");
    let count = snapshot[5];
    snapshot = &snapshot[6..];
    let mut units = Vec::with_capacity(usize::from(count));
    for _ in 0..count {
        let (header, rest) = snapshot.split_at(6);
        let name_size = usize::from(u16::from_le_bytes(header[..2].try_into().unwrap()));
        let size = usize::try_from(u32::from_le_bytes(header[2..].try_into().unwrap())).unwrap();
        let (name, rest) = rest.split_at(name_size);
        let (source, rest) = rest.split_at(size);
        units.push((std::str::from_utf8(name).unwrap(), source));
        snapshot = rest;
    }
    assert!(snapshot.is_empty());
    units
}

fn exact(label: &str, actual: &[u8], predecessor: &[u8]) {
    assert_eq!(actual.len(), predecessor.len(), "{label} artifact size");
    assert!(
        actual == predecessor,
        "{label} differs from predecessor at byte {:?}",
        actual.iter().zip(predecessor).position(|(a, b)| a != b)
    );
}

fn compare_tokens(id: &str, source: &[u8], tape: &[u8], prior: &[u8]) -> usize {
    assert_eq!(tape.len(), prior.len(), "{id} token tape size");
    let old = frames(prior, b"SYET", 5, source.len());
    let new = frames(tape, b"SYET", 5, source.len());
    assert_eq!(old.len(), new.len(), "{id} token frame count");
    let mut changes = 0;
    for ((base, previous), (current_base, current)) in old.into_iter().zip(new) {
        assert_eq!(
            (base, previous.len()),
            (current_base, current.len()),
            "{id} token frame"
        );
        let rows = current.as_chunks::<5>().0;
        for (index, (before, after)) in previous.as_chunks::<5>().0.iter().zip(rows).enumerate() {
            if before == after {
                continue;
            }
            assert_eq!(before[1..], after[1..], "{id} token origin");
            let start = usize::from(u16::from_le_bytes(after[1..3].try_into().unwrap()));
            let end = usize::from(u16::from_le_bytes(after[3..5].try_into().unwrap()));
            // The v10 scanner treats lowercase result as an ordinary name before assignment.
            assert_eq!((before[0], after[0]), (106, 1), "{id} token kind");
            assert_eq!(
                &source[base + start..base + end],
                b"result",
                "{id} token spelling"
            );
            assert_eq!(
                rows.get(index + 1).map(|row| row[0]),
                Some(3),
                "{id} assignment"
            );
            changes += 1;
        }
    }
    changes
}

fn version_fields_only(
    id: &str,
    actual: &[u8],
    predecessor: &[u8],
    markers: (&[u8; 4], &[u8; 4]),
    versions: (u8, u8),
    frames: usize,
) {
    // Both images have already independently passed their respective decoders.
    // Check every differing byte and count one version change per decoded frame.
    assert_eq!(actual.len(), predecessor.len(), "{id} IR size");
    assert_eq!(
        (&actual[..4], &predecessor[..4]),
        (&markers.0[..], &markers.0[..])
    );
    assert_eq!((predecessor[4], actual[4]), versions);
    let mut changes = 0;
    for (offset, (&after, &before)) in actual.iter().zip(predecessor).enumerate() {
        if before != after {
            assert_eq!((before, after), versions, "{id} artifact offset {offset}");
            if offset != 4 {
                assert!(
                    offset >= 4 && &actual[offset - 4..offset] == markers.1,
                    "{id} IR offset {offset} outside a version field"
                );
            }
            changes += 1;
        }
    }
    assert_eq!(changes, frames + 1, "{id} IR version fields");
}

fn stage_output(stage: &Stage<'_>, id: &str, inputs: &[(&str, &[u8])]) -> Vec<u8> {
    let bytes = stage
        .run_bounded(inputs, REPLAY_FUEL)
        .unwrap_or_else(|report| panic!("{id} {}: {report}", stage.output));
    assert!(bytes.len() <= ARTIFACT_LIMIT, "{id} {} size", stage.output);
    bytes
}

fn scan_excesses(frontend: &Frontend<'_>, root: &Path, width: u8, ledger: &mut String) {
    for (name, size, offset) in [
        ("over-byte", UNIT_LIMIT + 1, UNIT_LIMIT),
        ("over-token", UNIT_LIMIT, 2_097_103),
    ] {
        let started = Instant::now();
        let source = receipt_file(root, name, "syl");
        assert_eq!(source.len(), size);
        let mut files = ByteFiles::from([
            ("entry::source".into(), ByteFile::Input(source)),
            (frontend.scan.output.into(), ByteFile::Output(Vec::new())),
        ]);
        let mut stdout = Vec::new();
        let mut resources = Resources::default();
        resources.discard_trace = true;
        let status = observe_resources_with_files_bounded(
            frontend.scan.program,
            &mut &[][..],
            &mut stdout,
            &mut resources,
            &mut files,
            REPLAY_FUEL,
        );
        assert_eq!(status, "1", "{name} P{width}");
        assert_eq!(
            stdout,
            format!("ERROR B108 {offset} {} 65535 65535\n", offset + 1).as_bytes(),
            "{name} P{width}"
        );
        assert!(
            matches!(files.get(frontend.scan.output), Some(ByteFile::Output(bytes)) if bytes.is_empty()),
            "{name} P{width} output"
        );
        writeln!(
            ledger,
            "{name}\t{width}\tB108\t{size}\t0\t0\t0\t0\t0\t0\t0\t0\t0\t{}",
            started.elapsed().as_micros()
        )
        .unwrap();
    }
}

fn replay_project(
    frontend: &Frontend<'_>,
    captured: &BTreeMap<Vec<u8>, PathBuf>,
    root: &Path,
    evidence: &Path,
    role: &str,
    (width, profile, replay): (u8, Profile, ReplayProfile),
    ledger: &mut String,
) {
    let id = format!("{role}-p{width}");
    let started = Instant::now();
    eprintln!("Replaying {id}");
    let snapshot = receipt_file(root, &id, "syms");
    let units = ordered_units(&snapshot);
    let capacity = CAPACITY_PROJECTS.contains(&role);
    let source_bytes = units.iter().map(|(_, source)| source.len()).sum::<usize>();
    assert!((1..=33).contains(&units.len()), "{id} unit count");
    assert!(source_bytes <= 4 * UNIT_LIMIT, "{id} project source size");
    if capacity {
        let count = if role == "single" { 1 } else { 4 };
        assert_eq!(units.len(), count, "{id} unit count");
        assert_eq!(source_bytes, count * UNIT_LIMIT, "{id} exact capacity");
    }

    let mut parsed = b"SYMP\x05".to_vec();
    parsed.push(u8::try_from(units.len()).unwrap());
    let mut cache = BTreeMap::new();
    let (mut tape_bytes, mut token_changes, mut frame_count, mut max_tokens, mut max_rows) =
        (0, 0, 0, 0, 0);
    for (index, (name, bytes)) in units.iter().copied().enumerate() {
        let label = format!("{id}/{name}");
        assert!(bytes.len() <= UNIT_LIMIT, "{label} source size");
        let (tape, ast, changes) = cache.entry(bytes).or_insert_with(|| {
            let tape = stage_output(&frontend.scan, &label, &[("entry::source", bytes)]);
            let ast = stage_output(&frontend.parse, &label, &[("entry::tokens", &tape)]);
            let prior = &captured[bytes];
            let changes = compare_tokens(
                &label,
                bytes,
                &tape,
                &fs::read(prior.with_extension("syet")).unwrap(),
            );
            let projected = if matches!(replay, ReplayProfile::Text | ReplayProfile::TextOps) {
                normalize_text_syntax(ast.clone())
            } else {
                ast.clone()
            };
            exact(
                &format!("{label} parse"),
                &projected,
                &fs::read(prior.with_extension("syep")).unwrap(),
            );
            assert!(!capacity || changes == 0, "{label} exact capacity tokens");
            (tape, ast, changes)
        });
        let projected = if matches!(replay, ReplayProfile::Text | ReplayProfile::TextOps) {
            normalize_text_syntax(ast.clone())
        } else {
            ast.clone()
        };
        let count = compare_unit_bounds(&label, bytes, tape, &projected);
        if role == "single" {
            assert_eq!(count, 65_536, "{label} total tokens");
        }
        compare_artifacts(
            &label,
            bytes,
            index == 0,
            tape,
            &projected,
            true,
            tagged_kind,
        );
        let token_frames = frames(tape, b"SYET", 5, bytes.len());
        let syntax_frames = frames(&projected, b"SYEP", 18, bytes.len());
        tape_bytes += tape.len();
        token_changes += *changes;
        frame_count += token_frames.len();
        max_tokens = max_tokens.max(
            token_frames
                .iter()
                .map(|(_, rows)| rows.len() / 5)
                .max()
                .unwrap(),
        );
        max_rows = max_rows.max(
            syntax_frames
                .iter()
                .map(|(_, rows)| rows.len() / 18)
                .max()
                .unwrap(),
        );
        parsed.extend(u32::try_from(ast.len()).unwrap().to_le_bytes());
        parsed.extend(ast.iter().copied());
    }
    if capacity {
        let expected_frames = if role == "single" { 65 } else { 261 };
        assert_eq!(frame_count, expected_frames, "{id} frames");
    }
    assert!(parsed.len() <= ARTIFACT_LIMIT, "{id} parsed project size");
    let prior_parsed = receipt_file(root, &id, "symp");
    if matches!(replay, ReplayProfile::Text | ReplayProfile::TextOps) {
        let mut projected = parsed.clone();
        let mut cursor = 6;
        for _ in &units {
            let len = read16(&projected, cursor) + 65_536 * read16(&projected, cursor + 2);
            cursor += 4;
            let end = cursor + len;
            let original = normalize_text_syntax(projected[cursor..end].to_vec());
            projected[cursor..end].copy_from_slice(&original);
            cursor = end;
        }
        assert_eq!(cursor, projected.len());
        exact(&format!("{id} parsed project"), &projected, &prior_parsed);
    } else {
        exact(&format!("{id} parsed project"), &parsed, &prior_parsed);
    }
    let resolved = stage_output(
        &frontend.analyze,
        &id,
        &[
            ("graph.syl::source", &snapshot),
            ("graph.syl::parsed", &parsed),
            ("entry::target", &[width]),
        ],
    );
    let prior_resolved = receipt_file(root, &id, "sygr");
    if replay != ReplayProfile::Tagged {
        version_fields_only(
            &format!("{id} resolution"),
            &resolved,
            &prior_resolved,
            (b"SYGR", b"SYER"),
            (5, replay.resolved_version()),
            frame_count,
        );
    } else {
        exact(&format!("{id} resolution"), &resolved, &prior_resolved);
    }
    let image = stage_output(
        &frontend.lower,
        &id,
        &[("entry::source", &snapshot), ("entry::resolved", &resolved)],
    );
    let predecessor = receipt_file(root, &id, "sygi");
    let actual = replay
        .decode(&image)
        .unwrap_or_else(|error| panic!("{id}: {error}"));
    let prior = decode(&predecessor).unwrap_or_else(|error| panic!("{id} v8: {error}"));
    let expected =
        reference(&unpack(&snapshot), profile).unwrap_or_else(|error| panic!("{id}: {error}"));
    compare(&id, &actual, &prior);
    compare(&id, &actual, &expected);
    version_fields_only(
        &id,
        &image,
        &predecessor,
        (b"SYGI", b"SYEI"),
        (8, replay.ir_version()),
        frame_count,
    );
    if capacity {
        let expected_result = if role == "single" { "251" } else { "714" };
        let observed = observe(&actual);
        assert_eq!(observed, observe(&expected), "{id} behavior");
        assert_eq!(
            observed,
            (expected_result.into(), vec![], vec![]),
            "{id} result"
        );
    }

    for (extension, bytes) in [
        ("syms", &snapshot),
        ("symp", &parsed),
        ("sygr", &resolved),
        ("sygi", &image),
    ] {
        store_evidence(evidence, &format!("{id}.{extension}"), bytes);
    }
    writeln!(
        ledger,
        "{role}\t{width}\tmatched\t{source_bytes}\t{}\t{tape_bytes}\t{token_changes}\t{}\t{}\t{}\t{frame_count}\t{max_tokens}\t{max_rows}\t{}",
        units.len(), parsed.len(), resolved.len(), image.len(), started.elapsed().as_micros()
    )
    .unwrap();
    eprintln!("{id}: {}", ledger.lines().last().unwrap());
}

#[test]
fn tagged_self_and_capacity_replay() {
    let Ok(mode) = env::var("SYLE_TAGGED_REPLAY_MODE") else {
        return;
    };
    let replay = if env::var_os("SYLE_TEXT_OPS_REPLAY").is_some() {
        ReplayProfile::TextOps
    } else if env::var_os("SYLE_TEXT_REPLAY").is_some() {
        ReplayProfile::Text
    } else if env::var_os("SYLE_GENERIC_REPLAY").is_some() {
        ReplayProfile::Generic
    } else {
        ReplayProfile::Tagged
    };
    let tools = if replay == ReplayProfile::TextOps {
        [
            "SYLE_TEXT_SYNTAX_RECEIPTS",
            "SYLE_TEXT_SYNTAX_RECEIPTS",
            "SYLE_TEXT_OPS_ANALYZER_RECEIPTS",
            "SYLE_TEXT_OPS_LOWER_RECEIPTS",
        ]
        .map(reference_dir)
    } else if replay == ReplayProfile::Text {
        [
            "SYLE_TEXT_SYNTAX_RECEIPTS",
            "SYLE_TEXT_SYNTAX_RECEIPTS",
            "SYLE_TEXT_ANALYZER_RECEIPTS",
            "SYLE_TEXT_LOWER_RECEIPTS",
        ]
        .map(reference_dir)
    } else if replay == ReplayProfile::Generic {
        [
            "SYLE_GENERIC_PARSER_TAGGED_TOOLS",
            "SYLE_GENERIC_PARSER_PREDECESSOR",
            "SYLE_GENERIC_ANALYZER_RECEIPTS",
            "SYLE_GENERIC_LOWER_RECEIPTS",
        ]
        .map(reference_dir)
    } else {
        std::array::from_fn(|_| reference_dir("SYLE_TYPES_RECEIPTS"))
    };
    let evidence = reference_dir("SYLE_TAGGED_REPLAY_EVIDENCE");
    assert!(fs::read_dir(&evidence).unwrap().next().is_none());
    let names: &[_] = match mode.as_str() {
        "self" => &SELF_SOURCES,
        "capacity" => &CAPACITY_PROJECTS,
        _ => panic!("unexpected SYLE_TAGGED_REPLAY_MODE {mode}"),
    };
    let capacity = (mode == "capacity").then(|| reference_dir("SYLE_TAGGED_REPLAY_CAPACITY"));
    let selector = env::var("SYLE_TAGGED_REPLAY_WIDTH").ok();
    assert!(
        selector
            .as_deref()
            .is_none_or(|width| matches!(width, "32" | "64"))
    );
    let mut ledger = String::from(
        "id\twidth\tdisposition\tsource_bytes\tunits\ttoken_bytes\ttoken_kind_changes\tparsed_bytes\tresolved_bytes\tir_bytes\tframes\tmax_token_rows\tmax_parsed_rows\tmicros\n",
    );
    for (width, profile) in TARGETS {
        if selector
            .as_ref()
            .is_some_and(|selected| *selected != width.to_string())
        {
            continue;
        }
        let [scan, parse, analyze, lower] = std::array::from_fn(|index| {
            load_compiler(&tools[index], SELF_SOURCES[index], width, profile)
        });
        let frontend = Frontend {
            scan: Stage {
                program: &scan,
                output: "entry::tokens",
            },
            parse: Stage {
                program: &parse,
                output: "entry::parsed",
            },
            analyze: Stage {
                program: &analyze,
                output: "entry::resolved",
            },
            lower: Stage {
                program: &lower,
                output: "entry::ir",
            },
        };
        if let Some(root) = &capacity {
            scan_excesses(&frontend, root, width, &mut ledger);
        }
        for (index, &role) in names.iter().enumerate() {
            let root = capacity.as_ref().unwrap_or(&tools[index]);
            replay_project(
                &frontend,
                &captured_units(root),
                root,
                &evidence,
                role,
                (width, profile, replay),
                &mut ledger,
            );
        }
    }
    store_evidence(&evidence, "replay.tsv", ledger.as_bytes());
}
