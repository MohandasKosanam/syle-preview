//! Executes the bounded Stage E pattern validator as predecessor-produced typed IR.
use super::*;

#[test]
fn vocabulary_pattern_portfolio() {
    if env::var_os("SYLE_VOCABULARY_PATTERN_RECEIPTS").is_none() {
        return;
    }
    let dir = reference_dir("SYLE_VOCABULARY_PATTERN_RECEIPTS");
    for (width, profile) in TARGETS {
        let id = format!("pattern-p{width}");
        let snapshot = receipt_file(&dir, &id, "syms");
        let units = unpack(&snapshot);
        let previous = decode(&receipt_file(&dir, &id, "sygi")).unwrap();
        let comparator = reference(&units, profile).unwrap_or_else(|error| panic!("{id}: {error}"));
        compare(&id, &previous, &comparator);
        let observed = inject(&previous, 0);
        assert_eq!(
            (observed.0.as_str(), observed.1.as_slice()),
            ("24", &[][..]),
            "{id}"
        );
        assert_eq!(observed, inject(&comparator, 0));
    }
}
