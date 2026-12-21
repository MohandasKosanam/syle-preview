//! Compare canonical computational content independently of relocated source spans.
use crate::ir::Program;

fn pairwise<T, U>(a: &[T], b: &[U], equal: impl Fn(&T, &U) -> bool) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| equal(x, y))
}

/// Compare validated programs under the same edition and source-unit identities.
/// Locations are diagnostic metadata. Types, declarations, effects, and ordered
/// instructions are part of the executable meaning.
pub fn same_meaning(a: &Program, b: &Program) -> bool {
    a.profile() == b.profile()
        && a.instructions() == b.instructions()
        && a.literals() == b.literals()
        && a.signatures() == b.signatures()
        && pairwise(a.records(), b.records(), |a, b| {
            pairwise(&a.fields, &b.fields, |a, b| a.1 == b.1)
        })
        && pairwise(a.functions(), b.functions(), |a, b| {
            a.module == b.module
                && a.exported == b.exported
                && a.external == b.external
                && a.parameters.len() == b.parameters.len()
                && a.code == b.code
                && a.specialization
                    .map(|s| (s.argument, s.parameters, s.result))
                    == b.specialization
                        .map(|s| (s.argument, s.parameters, s.result))
        })
        && pairwise(a.modules(), b.modules(), |a, b| {
            a.source == b.source
                && a.functions == b.functions
                && a.records == b.records
                && a.literals == b.literals
                && a.file_capabilities == b.file_capabilities
                && pairwise(&a.imports, &b.imports, |a, b| {
                    a.alias == b.alias && a.target == b.target
                })
        })
        && pairwise(a.file_capabilities(), b.file_capabilities(), |a, b| {
            a.module == b.module && a.mode == b.mode && a.name == b.name
        })
}
