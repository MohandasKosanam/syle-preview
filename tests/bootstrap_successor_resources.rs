//! SYL-039 / ADR-0038: semantic cleanup for SYL-MEM-002, SYL-SEC-001 and SYL-STD-005.
//! Supply SYLE_SUCCESSOR_RESOURCES for G0 images and optionally SYLE_SUCCESSOR_PROBE
//! for byte comparisons with the accepted seed-00 run. No native images are emitted.
use std::{env, fs, path::PathBuf};

use syle::{
    bootstrap_scanner_wire::decode_successor_for_observation,
    ir::{self, Profile},
};

#[path = "support/observer.rs"]
mod observer;
use observer::{ByteFile, ByteFiles, observe_resources_with_files_bounded, resources::Resources};

const UNIT: &str = "unit-71bf074e9a5d1930441b66153060741e37a77995c1116a16ead7bf3dffb0da4c";
const SOURCE: &[u8] = b"Function compute(x: Int) returns Int\n    Return if x > 34 then x * 45 else x + 33\nEnd function\nAssert 34 > 0 and 45 > 0\nYield compute(33)\n";

fn directory(key: &str) -> Option<PathBuf> {
    env::var_os(key).map(|value| {
        let path = PathBuf::from(value);
        assert!(path.is_absolute() && path.is_dir(), "{key}: {path:?}");
        path
    })
}

fn check_balance(label: &str, events: &[(char, i128)], fault: &str) {
    // Resources::finish checks the live owner set and loan stack. Also require
    // matching identities in the trace, including the loan at a denied write.
    let mut owners = std::collections::BTreeSet::new();
    let mut loans = Vec::new();
    let (mut allocations, mut accesses) = (0, 0);
    for &(kind, id) in events {
        match kind {
            'A' => {
                allocations += 1;
                assert!(owners.insert(id), "{label}");
            }
            'F' => assert!(owners.remove(&id), "{label}"),
            'B' | 'X' | 'L' | 'Y' | 'P' | 'Q' => {
                accesses += 1;
                assert!(owners.contains(&id), "{label}");
                loans.push(id);
            }
            'E' => assert_eq!(loans.pop(), Some(id), "{label}"),
            _ => {}
        }
    }
    assert!(owners.is_empty() && loans.is_empty(), "{label}");
    if fault == "R006" {
        assert_eq!(allocations, 1, "{label}");
    } else {
        assert!(allocations > 1 && accesses > 0, "{label}");
    }
    println!("{label} {fault}: {allocations} allocations, {accesses} accesses balanced");
}

#[test]
fn successor_images_release_owners_and_loans_on_success_denial_and_allocation_failure() {
    let Some(images) = directory("SYLE_SUCCESSOR_RESOURCES") else {
        eprintln!("Skipping external successor observations without SYLE_SUCCESSOR_RESOURCES");
        return;
    };
    let probe = directory("SYLE_SUCCESSOR_PROBE");
    for (width, profile) in [(32, Profile::P32), (64, Profile::P64)] {
        let case = format!("seed-00-p{width}");
        let compare = |name: &str, bytes: &[u8]| {
            if let Some(root) = &probe {
                assert_eq!(bytes, fs::read(root.join(name)).unwrap(), "{name}");
            }
        };
        let run = |role: &str, inputs: &[(&str, &[u8])], output: &str| {
            let label = format!("{role}-p{width}");
            let image = fs::read(images.join(format!("{label}.sygi"))).unwrap();
            let program = decode_successor_for_observation(&image).unwrap();
            assert_eq!(program.profile(), profile, "{label}");
            let observe = |expected: &str| {
                let mut files = ByteFiles::new();
                for &(key, bytes) in inputs {
                    files.insert(key.into(), ByteFile::Input(bytes.to_vec()));
                }
                if expected != "R009" {
                    files.insert(output.into(), ByteFile::Output(Vec::new()));
                }
                let mut resources = Resources::default();
                if expected == "R006" {
                    resources.fail = 2;
                }
                let mut stdout = Vec::new();
                let result = observe_resources_with_files_bounded(
                    &program,
                    &mut &[][..],
                    &mut stdout,
                    &mut resources,
                    &mut files,
                    10_000_000,
                );
                assert_eq!(result, expected, "{label}: {stdout:?}");
                assert!(stdout.is_empty(), "{label}");
                check_balance(&label, &resources.events, expected);
                match files.remove(output) {
                    Some(ByteFile::Output(bytes)) => bytes,
                    None if expected == "R009" => Vec::new(),
                    _ => panic!("{label}: wrong output grant"),
                }
            };
            let bytes = observe("0");
            assert!(!bytes.is_empty(), "{label}");
            assert!(observe("R009").is_empty(), "{label}");
            assert!(observe("R006").is_empty(), "{label}");
            bytes
        };

        compare(&format!("{UNIT}.syl"), SOURCE);
        let tokens = run("scan", &[("entry::source", SOURCE)], "entry::tokens");
        compare(&format!("{UNIT}.syet"), &tokens);
        let parsed = run("parse", &[("entry::tokens", &tokens)], "entry::parsed");
        compare(&format!("{UNIT}.syep"), &parsed);

        // Frame the observed unit exactly as the single-module grant host does.
        let mut sources = b"SYMS\x05\x01\x08\x00".to_vec();
        sources.extend((SOURCE.len() as u32).to_le_bytes());
        sources.extend(b"main.syl");
        sources.extend(SOURCE);
        let mut trees = b"SYMP\x05\x01".to_vec();
        trees.extend((parsed.len() as u32).to_le_bytes());
        trees.extend(parsed);
        compare(&format!("{case}.syms"), &sources);
        compare(&format!("{case}.symp"), &trees);
        let resolved = run(
            "analyze",
            &[
                ("graph.syl::source", &sources),
                ("graph.syl::parsed", &trees),
                ("entry::target", &[width]),
            ],
            "entry::resolved",
        );
        compare(&format!("{case}.sygr"), &resolved);
        let ir = run(
            "lower",
            &[("entry::source", &sources), ("entry::resolved", &resolved)],
            "entry::ir",
        );
        compare(&format!("{case}.sygi"), &ir);
        let program = decode_successor_for_observation(&ir).unwrap();
        assert_eq!(program.profile(), profile);
        let mut stdout = Vec::new();
        let result = observer::observe_resources(
            &program,
            &mut &[][..],
            &mut stdout,
            &mut Resources::default(),
        );
        assert_eq!(result, "66", "{case}");
        assert!(stdout.is_empty(), "{case}");
    }
}
