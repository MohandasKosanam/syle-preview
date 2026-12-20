//! Stage B differential replay against the production compiler and fixed oracles.
use super::*;
use crate::bootstrap_scanner_wire::decode_tagged_for_observation;

#[test]
fn tagged_expanded_cases() {
    let Some(fixtures) = env::var_os("SYLE_TAGGED_CASES") else {
        return;
    };
    let fixtures = Path::new(&fixtures);
    let dir = reference_dir("SYLE_TYPES_RECEIPTS");
    let evidence = reference_dir("SYLE_TAGGED_CASE_EVIDENCE");
    let input = fs::read_to_string(fixtures.join("expectations.tsv")).unwrap();
    let mut ledger = String::from(
        "id\twidth\tresult\tdisplay_hex\timage_bytes\tresource_events\tallocation_failures\n",
    );
    let mut failures = Vec::new();
    let mut seen = BTreeSet::new();
    for (width, profile) in TARGETS {
        let [scan, parse, analyze, lower] =
            SELF_SOURCES.map(|role| load_compiler(&dir, role, width, profile));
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
        for line in input.lines() {
            let fields: Vec<_> = line.split('\t').collect();
            let [id, case_width, paths, result, display_hex] = fields.as_slice() else {
                panic!("unexpected test row: {line}");
            };
            if case_width.parse::<u8>().unwrap() != width {
                continue;
            }
            assert!(seen.insert((*id, width)));
            let check = || {
                let units: Vec<_> = paths
                    .split(',')
                    .map(|path| {
                        let name = Path::new(path).file_name().unwrap().to_str().unwrap();
                        (name, fs::read(fixtures.join(path)).unwrap())
                    })
                    .collect();
                let control = reference(&units, profile).unwrap_or_else(|e| panic!("{id}: {e}"));
                let image = frontend
                    .compile_with(id, &units, width, true, tagged_kind)
                    .unwrap_or_else(|e| panic!("{id}: {e:?}"));
                let candidate =
                    decode_tagged_for_observation(&image).unwrap_or_else(|e| panic!("{id}: {e}"));
                compare(id, &candidate, &control);
                let observed = inject(&candidate, 0);
                assert_eq!(observed, inject(&control, 0), "{id} execution");
                assert_eq!(&observed.0, result, "{id} result oracle");
                let mut hex = String::new();
                for byte in &observed.1 {
                    write!(hex, "{byte:02x}").unwrap();
                }
                assert_eq!(&hex, display_hex, "{id} Display oracle");
                let allocations = observed.2.iter().filter(|e| e.0 == 'A').count();
                for failure in 1..=allocations {
                    let trial = inject(&candidate, failure);
                    assert_eq!(
                        trial,
                        inject(&control, failure),
                        "{id} allocation {failure}"
                    );
                    assert_eq!(trial.0, "R006", "{id} allocation {failure}");
                }
                if matches!(
                    *id,
                    "student-data"
                        | "typed-failure-handler"
                        | "selected-p32-overflow"
                        | "signed-p64-minimum"
                ) {
                    assert!(candidate.file_capabilities().is_empty());
                    assert!(candidate.functions().iter().all(|f| f.external.is_none()));
                    store_evidence(&evidence, &format!("{id}-p{width}.sygi"), &image);
                    store_evidence(&evidence, &format!("{id}-p{width}.syms"), &pack(&units));
                }
                (image.len(), observed.2.len(), allocations)
            };
            match catch_unwind(AssertUnwindSafe(check)) {
                Ok((bytes, events, allocations)) => writeln!(
                    ledger,
                    "{id}\t{width}\t{result}\t{display_hex}\t{bytes}\t{events}\t{allocations}"
                )
                .unwrap(),
                Err(_) => failures.push(format!("{id}-p{width}")),
            }
        }
    }
    assert_eq!(seen.len(), 136);
    assert!(
        failures.is_empty(),
        "expanded cases with mismatches: {failures:?}"
    );
    store_evidence(&evidence, "applications.tsv", ledger.as_bytes());
}
