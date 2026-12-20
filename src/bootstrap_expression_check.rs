//! Source-backed semantic verification for the SYL-046 expression profile.
use super::*;

const ROLES: [&str; 4] = ["scan", "parse", "analyze", "lower"];
const PROFILE_ROOT: &str = "examples/evolution/bootstrap/expressions";
const SELF_FUEL: usize = 24_000_000_000;

fn sources_for(role: &str) -> Vec<(&'static str, Vec<u8>)> {
    let mut units = component_sources(role);
    for (name, bytes) in &mut units {
        if matches!(
            *name,
            "parse.syl" | "analyze.syl" | "catalog.syl" | "graph.syl" | "lower.syl"
        ) {
            *bytes = fs::read(Path::new(PROFILE_ROOT).join(name)).unwrap();
        }
    }
    if matches!(role, "analyze" | "lower") {
        units.push((
            "text-phrases.syl",
            fs::read(Path::new(PROFILE_ROOT).join("text-phrases.syl")).unwrap(),
        ));
    }
    units
}

fn directory(parent: &Path, name: &str) -> PathBuf {
    let dir = parent.join(name);
    fs::create_dir(&dir).unwrap();
    dir
}

fn test_target() -> Option<(u8, Profile, PathBuf)> {
    let evidence = PathBuf::from(env::var_os("SYLE_EXPRESSION_EVIDENCE")?);
    assert!(evidence.is_absolute() && evidence.is_dir());
    let width = env::var("SYLE_EXPRESSION_WIDTH").expect("specify the semantic width");
    let (width, profile) = TARGETS
        .into_iter()
        .find(|(width_value, _)| width_value.to_string() == width)
        .expect("semantic width must be 32 or 64");
    Some((width, profile, evidence))
}

fn decode(image: &[u8], name: &str) -> Program {
    decode_integrated_for_observation(image).unwrap_or_else(|error| panic!("{name}: {error}"))
}

fn compile_image(
    frontend: &Frontend<'_>,
    name: &str,
    units: &[(&str, Vec<u8>)],
    width: u8,
    evidence: &Path,
    fuel: usize,
) -> Vec<u8> {
    let image = vocabulary_compile(frontend, name, units, width, evidence, fuel)
        .unwrap_or_else(|(stage, message)| panic!("{name} P{width} {stage}: {message}"));
    store_evidence(evidence, &format!("{name}-p{width}.sygi"), &image);
    image
}

fn match_source(name: &str, units: &[(&str, Vec<u8>)], actual: &Program, profile: Profile) {
    let production = reference(units, profile).unwrap_or_else(|error| panic!("{name}: {error}"));
    compare(name, actual, &production);
}

#[test]
fn expressions_compiler_self_replay() {
    let Some((width, profile, evidence)) = test_target() else {
        return;
    };
    let frozen = reference_dir("SYLE_EXPRESSION_G3_REPLAY");
    let projects = ROLES.map(sources_for);
    let g3 = ROLES.map(|role| {
        let id = format!("{role}-p{width}");
        let image = receipt_file(&frozen, &id, "sygi");
        let original = component_sources(role);
        assert_eq!(pack(&original), receipt_file(&frozen, &id, "syms"));
        let actual = decode(&image, &id);
        match_source(&id, &original, &actual, profile);
        actual
    });
    let predecessor = stages(&g3);
    let seed_dir = directory(&evidence, "g3-semantic-seed");
    let seed_images: [Vec<u8>; 4] = std::array::from_fn(|index| {
        let role = ROLES[index];
        compile_image(
            &predecessor,
            role,
            &projects[index],
            width,
            &seed_dir,
            SELF_FUEL,
        )
    });
    let seeds: [Program; 4] = std::array::from_fn(|index| {
        let role = ROLES[index];
        let actual = decode(&seed_images[index], role);
        match_source(role, &projects[index], &actual, profile);
        actual
    });
    let frontend = stages(&seeds);
    let replay_dir = directory(&evidence, "expression-self-replay");
    let mut ledger = String::from("role\twidth\tunits\tbytes\tcanonical_bytes\tobservation\n");
    for (index, role) in ROLES.into_iter().enumerate() {
        let units = &projects[index];
        let image = compile_image(&frontend, role, units, width, &replay_dir, SELF_FUEL);
        assert_eq!(image, seed_images[index], "{role} self replay P{width}");
        let source_bytes: usize = units.iter().map(|(_, source)| source.len()).sum();
        writeln!(
            ledger,
            "{role}\t{width}\t{}\t{source_bytes}\t{}\texact",
            units.len(),
            image.len()
        )
        .unwrap();
    }
    store_evidence(&evidence, "compiler-sources.tsv", ledger.as_bytes());
}

#[test]
fn expressions_focused_parity() {
    let Some((width, profile, evidence)) = test_target() else {
        return;
    };
    let oracle = ROLES.map(|role| {
        reference(&sources_for(role), profile)
            .unwrap_or_else(|error| panic!("Syle {role} source seed: {error}"))
    });
    let frontend = stages(&oracle);
    let cases = [
        (
            "palindrome",
            "word = \"🙂a🙂\" Display whether word is a palindrome Display scalarLength(word) Yield 1",
            "1",
            "true\n3\n",
        ),
        (
            "forwarded",
            "Function check(word: borrow Text) returns Bool Return whether word is a palindrome End function word = \"🙂a🙂\" Display check(word) Yield 1",
            "1",
            "true\n",
        ),
        (
            "find",
            "word = \"a🙂a🙂\" pattern = \"🙂\" answer = Find first occurrence of pattern in word End find Yield Match option answer with Some index then index None then -1 End match",
            "1",
            "",
        ),
    ];
    let accept = directory(&evidence, "focused-expressions");
    let mut ledger = String::from("case\twidth\toutcome\n");
    for (id, source, expected, stdout) in cases {
        let units = [("main.syl", source.as_bytes().to_vec())];
        let image = compile_image(&frontend, id, &units, width, &accept, FUEL);
        let actual = decode(&image, id);
        match_source(id, &units, &actual, profile);
        let (result, output, _, _) = observe_input(&actual, &[], 0);
        assert_eq!(
            (result.as_str(), output.as_slice()),
            (expected, stdout.as_bytes()),
            "{id}"
        );
        writeln!(ledger, "{id}\t{width}\tmatched").unwrap();
    }
    for (name, source, code) in [
        ("find-commits", "Yield Find first occurrence", "G006"),
        (
            "local-shadow",
            "Function isPalindrome(value: Int) returns Bool Return value == 0 End function word = \"\" Display whether word is a palindrome Yield 0",
            "G009",
        ),
        (
            "invalid-operand-type",
            "word = 0 Display whether word is a palindrome Yield 0",
            "G005",
        ),
    ] {
        let units = [("main.syl", source.as_bytes().to_vec())];
        let expected = reference(&units, profile).expect_err(name);
        assert_eq!(expected.diagnostic.code, code);
        let (stage, report) =
            vocabulary_compile(&frontend, name, &units, width, &accept, FUEL).expect_err(name);
        compare_native_diagnostic(name, &format!("{stage}\n{report}1\n"), &expected.diagnostic);
        store_evidence(&accept, &format!("{name}-p{width}.diag"), report.as_bytes());
        writeln!(ledger, "{name}\t{width}\t{code}").unwrap();
    }
    store_evidence(&accept, "focused.tsv", ledger.as_bytes());
}

fn hex_bytes(text: &str) -> Vec<u8> {
    let (pairs, remainder) = text.as_bytes().as_chunks::<2>();
    assert!(remainder.is_empty(), "invalid hex field length");
    pairs
        .iter()
        .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
        .collect()
}

fn retained_frontend(dir: &Path, width: u8, profile: Profile) -> [Program; 4] {
    ROLES.map(|role| {
        let id = format!("{role}-p{width}");
        let units = sources_for(role);
        assert_eq!(pack(&units), receipt_file(dir, &id, "syms"));
        let actual = decode(&receipt_file(dir, &id, "sygi"), role);
        match_source(role, &units, &actual, profile);
        actual
    })
}

fn compare_operations(name: &str, english: &Program, conventional: &Program) {
    assert_eq!(
        english.instructions(),
        conventional.instructions(),
        "{name}"
    );
    assert_eq!(english.literals(), conventional.literals(), "{name}");
    assert_eq!(english.signatures(), conventional.signatures(), "{name}");
    assert_eq!(
        english.file_capabilities(),
        conventional.file_capabilities(),
        "{name}"
    );
    assert_eq!(
        english.functions().len(),
        conventional.functions().len(),
        "{name}"
    );
    // Each program already matched its own production origins. Function names
    // are stored as byte spans, which move as the supported wording changes.
    for (phrase, call) in english.functions().iter().zip(conventional.functions()) {
        assert_eq!(
            (
                phrase.module,
                phrase.exported,
                &phrase.specialization,
                &phrase.code
            ),
            (call.module, call.exported, &call.specialization, &call.code),
            "{name}"
        );
    }
}

#[test]
fn expressions_seeded_and_application_corpus() {
    let Some((width, profile, evidence)) = test_target() else {
        return;
    };
    let components = retained_frontend(&reference_dir("SYLE_EXPRESSION_COMPILERS"), width, profile);
    let frontend = stages(&components);
    let corpus_path = PathBuf::from(env::var_os("SYLE_EXPRESSION_CORPUS").expect("corpus TSV"));
    let corpus = fs::read_to_string(corpus_path).unwrap();
    let mut rows = corpus.lines();
    assert_eq!(
        rows.next().unwrap(),
        "id\twidths\tinput_hex\tstdout_hex\tstderr_hex\tstatus\tdiagnostic\tequivalent_id\tmain_source_hex\tmodule_specs\tresult\tcompare\tprimary_span"
    );
    let case_dir = directory(&evidence, "corpus");
    let mut accepted = std::collections::BTreeMap::new();
    let mut comparisons = Vec::new();
    let mut failures = Vec::new();
    let focus = env::var("SYLE_EXPRESSION_CASE_FILTER").ok();
    let mut ledger = String::from("id\twidth\tobservation\tstatus\n");
    for line in rows {
        let fields: Vec<_> = line.split('\t').collect();
        let &[
            id,
            widths,
            input,
            stdout,
            stderr,
            status,
            diagnostic,
            other,
            source,
            modules,
            result,
            relation,
            span,
        ] = fields.as_slice()
        else {
            panic!("invalid expression fixture row");
        };
        assert!(!id.is_empty() && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-'));
        if !widths.split(',').any(|w| w == format!("P{width}"))
            || focus.as_ref().is_some_and(|prefix| !id.starts_with(prefix))
        {
            continue;
        }
        let check = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let mut units = vec![("main.syl", hex_bytes(source))];
            for module in modules.split(',').filter(|module| !module.is_empty()) {
                let (path, source) = module.split_once('=').unwrap();
                units.push((path, hex_bytes(source)));
            }
            let expected = reference(&units, profile);
            let compiled = vocabulary_compile(&frontend, id, &units, width, &case_dir, SELF_FUEL);
            if !diagnostic.is_empty() {
                let error = expected.expect_err(id).diagnostic;
                assert_eq!(error.code, diagnostic, "{id}");
                if !span.is_empty() {
                    let (start, end) = span.split_once("..").unwrap();
                    assert_eq!(error.span.start, start.parse::<usize>().unwrap(), "{id}");
                    assert_eq!(error.span.end, end.parse::<usize>().unwrap(), "{id}");
                }
                let (stage, report) = compiled.expect_err(id);
                compare_native_diagnostic(id, &format!("{stage}\n{report}1\n"), &error);
                store_evidence(&case_dir, &format!("{id}-p{width}.diag"), report.as_bytes());
                writeln!(ledger, "{id}\t{width}\tdiagnostic:{diagnostic}\tmatched").unwrap();
                return;
            }
            let production = expected.unwrap_or_else(|error| panic!("{id}: {error}"));
            let image = compiled.unwrap_or_else(|(stage, error)| panic!("{id} {stage}: {error}"));
            if id.starts_with("app-") {
                store_evidence(&case_dir, &format!("{id}-p{width}.sygi"), &image);
            }
            let actual = decode(&image, id);
            compare(id, &actual, &production);
            let input = hex_bytes(input);
            let observed = observe_input(&actual, &input, 0);
            assert_eq!(observed, observe_input(&production, &input, 0), "{id}");
            let mut observed_stdout = observed.1.clone();
            if status == "0" {
                assert_eq!(stderr, "", "{id}");
                observed_stdout.extend_from_slice(format!("{}\n", observed.0).as_bytes());
            } else {
                assert_eq!(status, "1", "{id}");
                assert_eq!(hex_bytes(stderr), format!("{result}\n").as_bytes(), "{id}");
            }
            assert_eq!(observed.0, result, "{id}");
            assert_eq!(observed_stdout, hex_bytes(stdout), "{id} stdout");
            if !other.is_empty() {
                comparisons.push((id, other, relation));
            }
            assert!(accepted.insert(id, (actual, observed)).is_none(), "{id}");
            writeln!(ledger, "{id}\t{width}\texecution\tmatched").unwrap();
        }));
        if check.is_err() {
            failures.push(id);
            writeln!(ledger, "{id}\t{width}\tcomparison\tfailed").unwrap();
        }
    }
    for (id, other, relation) in comparisons {
        let Some((right, right_observation)) = accepted.get(other) else {
            continue;
        };
        let (left, left_observation) = &accepted[id];
        let check = std::panic::catch_unwind(|| {
            assert_eq!(left_observation, right_observation, "{id}/{other}");
            if relation != "observable" {
                compare_operations(id, left, right);
            }
        });
        let status = if check.is_ok() {
            "matched"
        } else {
            failures.push(id);
            "failed"
        };
        writeln!(ledger, "{id}\t{width}\tpair:{other}\t{status}").unwrap();
    }
    store_evidence(&case_dir, "differential.tsv", ledger.as_bytes());
    assert!(
        failures.is_empty(),
        "P{width} failed fixtures: {failures:?}"
    );
}

#[test]
fn expressions_exact_capacity_and_handoffs() {
    let Some((width, profile, evidence)) = test_target() else {
        return;
    };
    let components = retained_frontend(&reference_dir("SYLE_EXPRESSION_COMPILERS"), width, profile);
    let frontend = stages(&components);
    let frozen = reference_dir("SYLE_EXPRESSION_G3_REPLAY");
    let capacity = directory(&evidence, "capacity");
    let mut ledger = String::from("case\twidth\tunits\tsource_bytes\timage_bytes\n");
    for (name, count) in [("single", 1), ("aggregate", 4)] {
        let id = format!("{name}-p{width}");
        let snapshot = receipt_file(&frozen, &id, "syms");
        let units: Vec<_> = tagged_replay::ordered_units(&snapshot)
            .into_iter()
            .map(|(path, source)| (path, source.to_vec()))
            .collect();
        assert_eq!(units.len(), count);
        assert!(
            units
                .iter()
                .all(|(_, source)| source.len() == 2 * 1024 * 1024)
        );
        let image = compile_image(&frontend, name, &units, width, &capacity, SELF_FUEL);
        assert_eq!(image, receipt_file(&frozen, &id, "sygi"), "{id}");
        assert_eq!(snapshot, receipt_file(&capacity, &id, "syms"), "{id}");
        match_source(&id, &units, &decode(&image, &id), profile);
        writeln!(
            ledger,
            "{name}\t{width}\t{count}\t{}\t{}",
            count * 2 * 1024 * 1024,
            image.len()
        )
        .unwrap();
    }
    store_evidence(&capacity, "capacity.tsv", ledger.as_bytes());
}

#[test]
fn expressions_malformed_phrase_handoffs() {
    let Some((width, profile, evidence)) = test_target() else {
        return;
    };
    let components = retained_frontend(&reference_dir("SYLE_EXPRESSION_COMPILERS"), width, profile);
    let frontend = stages(&components);
    let source = b"word = \"axa\" needle = \"x\" whereFound = Find first occurrence of needle in word End find Yield Match option whereFound with Some offset then offset None then -1 End match";
    let tape = frontend.scan.run(&[("entry::source", source)]).unwrap();
    let parsed = frontend
        .parse
        .run(&[("entry::source", source), ("entry::tokens", &tape)])
        .unwrap();
    let units = [("main.syl", source.to_vec())];
    let source_pack = pack(&units);
    let parsed_project = |frame: &[u8]| {
        let mut project = b"SYMP\x05\x01".to_vec();
        project.extend(u32::try_from(frame.len()).unwrap().to_le_bytes());
        project.extend(frame);
        project
    };
    let analyze = |frame: &[u8]| {
        frontend.analyze.run(&[
            ("graph.syl::source", &source_pack),
            ("graph.syl::parsed", &parsed_project(frame)),
            ("entry::target", &[width]),
        ])
    };
    let mut ledger = String::from("case\twidth\tstage\tdiagnostic\n");
    let parsed_count = usize::from(u16::from_le_bytes([parsed[10], parsed[11]]));
    let phrase = (0..parsed_count)
        .map(|index| 12 + 18 * index)
        .find(|&start| parsed[start] == 101)
        .unwrap();
    let swap = |frame: &mut [u8], event: usize| {
        let haystack = frame[event - 36..event - 18].to_vec();
        frame.copy_within(event - 18..event, event - 36);
        frame[event - 18..event].copy_from_slice(&haystack);
    };
    for (case, at, value) in [
        ("parsed-prior-revision", 4, 8),
        ("parsed-opcode-for-other-phrase", phrase, 100),
        ("parsed-nonzero-payload", phrase + 10, 1),
    ] {
        let mut changed = parsed.clone();
        changed[at] = value;
        let report = analyze(&changed).expect_err(case);
        assert!(report.starts_with("ERROR B109 "), "{case}: {report}");
        writeln!(ledger, "{case}\t{width}\tanalyze\tB109").unwrap();
    }
    let mut swapped = parsed.clone();
    swap(&mut swapped, phrase);
    assert!(
        analyze(&swapped)
            .expect_err("parsed reversed reads")
            .starts_with("ERROR B109 ")
    );
    writeln!(ledger, "parsed-reversed-operands\t{width}\tanalyze\tB109").unwrap();
    let resolved = analyze(&parsed).unwrap();
    let resolved_frame = 8 + 12 + "main.syl".len();
    let resolved_phrase = resolved_frame + phrase;
    assert_eq!(resolved[resolved_phrase], 95);
    let lower = |frame: &[u8]| {
        frontend
            .lower
            .run(&[("entry::source", &source_pack), ("entry::resolved", frame)])
    };
    for (case, at, value) in [
        ("resolved-prior-revision", 4, 10),
        ("resolved-wrong-intrinsic", resolved_phrase + 10, 8),
        ("resolved-removed-marker", resolved_phrase + 17, 0),
    ] {
        let mut changed = resolved.clone();
        changed[at] = value;
        let report = lower(&changed).expect_err(case);
        assert!(report.starts_with("ERROR B109 "), "{case}: {report}");
        writeln!(ledger, "{case}\t{width}\tlower\tB109").unwrap();
    }
    let mut swapped = resolved.clone();
    swap(&mut swapped, resolved_phrase);
    assert!(
        lower(&swapped)
            .expect_err("resolved reversed reads")
            .starts_with("ERROR B109 ")
    );
    writeln!(ledger, "resolved-reversed-operands\t{width}\tlower\tB109").unwrap();
    let image = lower(&resolved).unwrap();
    match_source(
        "untampered phrase",
        &units,
        &decode(&image, "untampered phrase"),
        profile,
    );
    store_evidence(
        &evidence,
        "malformed-phrase-handoffs.tsv",
        ledger.as_bytes(),
    );
}

#[test]
fn expressions_required_text_fault_cleanup() {
    let Some((width, profile, evidence)) = test_target() else {
        return;
    };
    let components = retained_frontend(&reference_dir("SYLE_EXPRESSION_COMPILERS"), width, profile);
    let frontend = stages(&components);
    let source = b"Read word as Text Display whether word is a palindrome Read pattern as Text position = Find first occurrence of pattern in word End find Yield Match option position with Some offset then offset None then -1 End match";
    let units = [("main.syl", source.to_vec())];
    let image = compile_image(
        &frontend,
        "required-text-fault",
        &units,
        width,
        &evidence,
        FUEL,
    );
    let candidate = decode(&image, "required-text-fault");
    let production = reference(&units, profile).unwrap();
    compare("required-text-fault", &candidate, &production);
    let prefix = "été\n".as_bytes();
    let long = [prefix, &vec![b'x'; 65_537], b"\nnext line\n".as_slice()].concat();
    let mut ledger = String::from("case\twidth\tresult\n");
    for offset in [prefix.len(), prefix.len() + 13, prefix.len() + 65_537] {
        let outcomes = [&candidate, &production].map(|program| {
            let mut stdout = Vec::new();
            let mut resources = Resources::default();
            let state = observe_resources_with_input_fault(
                program,
                &long,
                offset,
                &mut stdout,
                &mut resources,
            );
            (state, stdout, resources.events)
        });
        assert_eq!(outcomes[0], outcomes[1], "input offset {offset}");
        assert_eq!(outcomes[0].0, "R004");
        assert_eq!(outcomes[0].1, b"true\n");
        assert!(outcomes[0].2.iter().any(|&(event, _)| event == 'F'));
        writeln!(ledger, "host-fault-{offset}\t{width}\tR004").unwrap();
    }
    let short = "été\né\n".as_bytes();
    for (failure, expected, output) in [(1, "R006", b"".as_slice()), (2, "R006", b"true\n")] {
        let observed = observe_input(&candidate, short, failure);
        assert_eq!(observed, observe_input(&production, short, failure));
        assert_eq!(
            (observed.0.as_str(), observed.1.as_slice()),
            (expected, output)
        );
        writeln!(ledger, "allocation-fault-{failure}\t{width}\t{expected}").unwrap();
    }
    let observed = observe_input(&candidate, &long, 0);
    assert_eq!(observed, observe_input(&production, &long, 0));
    assert_eq!(observed.0, "R003");
    assert_eq!(observed.1, b"true\n");
    assert_eq!(observed.3, b"next line\n".len());
    writeln!(ledger, "required-record-over-limit\t{width}\tR003").unwrap();
    store_evidence(&evidence, "required-text-faults.tsv", ledger.as_bytes());
}
