#![forbid(unsafe_code)]
//! Deterministic Syle frontend and target-specific execution backends.
#[cfg(not(target_arch = "wasm32"))]
mod adapter_object;
pub mod adaptive;
#[cfg(not(target_arch = "wasm32"))]
pub mod backend;
pub mod bootstrap_evolution_wire;
pub mod bootstrap_ir_wire;
#[cfg(test)]
mod bootstrap_reference;
pub mod bootstrap_scanner_wire;
#[cfg(test)]
mod bootstrap_successor_reference;
#[cfg(feature = "browser")]
pub mod browser;
#[cfg(any(test, feature = "browser"))]
mod browser_runtime;
#[cfg(not(target_arch = "wasm32"))]
pub mod editor;
#[cfg(target_arch = "wasm32")]
mod editor;
pub mod formatter;
mod formatter_meaning;
pub use formatter_meaning::same_meaning;
mod grammar;
pub mod ir;
mod lexer;
#[cfg(not(target_arch = "wasm32"))]
pub mod link;
mod modules;
#[cfg(not(target_arch = "wasm32"))]
mod msvc;
mod ownership;
pub mod package;
mod parser;
mod resolve;
pub mod source;
#[cfg(test)]
use browser_runtime as test_observer;
#[cfg(not(target_arch = "wasm32"))]
mod toolchain;
use ir::{Profile, Program};
use source::{Diagnostic, ProjectError, Result, Span};
use std::collections::BTreeMap;
use std::path::Path;
#[cfg(not(target_arch = "wasm32"))]
use std::time::Instant;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edition {
    Genesis,
    Evolution,
}

#[derive(Default)]
pub struct Timings(pub Vec<(&'static str, u128)>);
#[cfg(not(target_arch = "wasm32"))]
pub type StageStart = Instant;
#[cfg(target_arch = "wasm32")]
pub struct StageStart;

impl Timings {
    pub(crate) fn start() -> StageStart {
        #[cfg(not(target_arch = "wasm32"))]
        {
            Instant::now()
        }
        #[cfg(target_arch = "wasm32")]
        {
            StageStart
        }
    }

    pub fn record(&mut self, _name: &'static str, _start: StageStart) {
        #[cfg(not(target_arch = "wasm32"))]
        self.0.push((_name, _start.elapsed().as_nanos()));
    }
}
pub fn compile(bytes: &[u8], profile: Profile, t: &mut Timings) -> Result<Program> {
    compile_edition(bytes, profile, Edition::Genesis, t)
}
pub fn compile_edition(
    bytes: &[u8],
    profile: Profile,
    edition: Edition,
    t: &mut Timings,
) -> Result<Program> {
    modules::Graph::read(
        Path::new("<entry>"),
        bytes,
        edition,
        t,
        None,
        modules::ReadOptions::default(),
    )
    .and_then(|graph| build_program(graph, profile, t, None, None))
    .map_err(|e| *e.diagnostic)
}

/// Compile one immutable entry snapshot. The loader receives validated,
/// project-relative slash paths, once per distinct spelling. Filesystem callers
/// must enforce physical containment and reject alternate identities.
pub fn compile_project(
    entry_path: &Path,
    bytes: &[u8],
    profile: Profile,
    edition: Edition,
    timers: &mut Timings,
    mut load: impl FnMut(&str) -> std::io::Result<Vec<u8>>,
) -> std::result::Result<Program, ProjectError> {
    let graph = modules::Graph::read(
        entry_path,
        bytes,
        edition,
        timers,
        Some(&mut load),
        modules::ReadOptions::default(),
    )?;
    build_program(graph, profile, timers, None, None)
}

/// Compile an Evolution project from a verified locked package selection.
/// The caller supplies the checked project entry and its ordinary local loader.
/// Dependency sources come only from the locked selection's verified snapshots.
#[cfg(any(windows, test))]
pub(crate) fn compile_locked_package(
    root: &Path,
    locked: &package::Locked<'_>,
    bytes: &[u8],
    profile: Profile,
    timers: &mut Timings,
    mut load: impl FnMut(&str) -> std::io::Result<Vec<u8>>,
) -> std::result::Result<Program, ProjectError> {
    let graph = modules::Graph::read_locked(root, locked.plan(), bytes, timers, &mut load, None)?;
    build_program(graph, profile, timers, None, None)
}

fn namespace<'a>(
    bytes: &'a [u8],
    unit: &parser::Unit,
    module: &ir::Module,
) -> Result<resolve::Namespace<'a>> {
    let aliases = module
        .imports
        .iter()
        .map(|edge| {
            let span = edge.alias_span;
            (&bytes[span.start..span.end], (edge.target, span))
        })
        .collect();
    for span in unit
        .records
        .iter()
        .map(|r| r.name)
        .chain(unit.functions.iter().map(|f| f.name))
    {
        resolve::check_alias(bytes, &aliases, span)?;
    }
    let mut records = resolve::declare(bytes, unit.records.iter().map(|r| r.name))?;
    for (id, _) in records.values_mut() {
        *id += module.records.start;
    }
    let mut functions = resolve::declare(bytes, unit.functions.iter().map(|f| f.name))?;
    let file_capabilities = unit
        .file_claims
        .iter()
        .zip(module.file_capabilities.clone())
        .map(|(claim, id)| {
            let span = claim.name;
            (&bytes[span.start..span.end], (id, claim.mode, span))
        })
        .collect();
    let mut exported = Vec::with_capacity(module.functions.len());
    for declaration in &unit.functions {
        let span = declaration.name;
        functions.get_mut(&bytes[span.start..span.end]).unwrap().0 = exported.len();
        exported.push(declaration.exported);
        if declaration.generic.is_some() {
            exported.push(declaration.exported);
        }
    }
    Ok(resolve::Namespace {
        functions,
        records,
        aliases,
        file_capabilities,
        exported,
        function_base: module.functions.start,
        literal_base: module.literals.start,
        metadata_literals: unit.metadata_literals,
    })
}

fn signature(
    f: &parser::Declaration,
    base: usize,
    variant: Option<ir::Specialization>,
) -> Result<ir::Signature> {
    let rebase = |ty, span| match ty {
        ir::Ty::Record(_) if f.exported => Err(Diagnostic::new(
            "G005",
            "typing",
            span,
            "exported functions cannot accept or return module-local records",
        )),
        ir::Ty::Record(id) => Ok(ir::Ty::Record(base + id)),
        other => Ok(other),
    };
    let mut parameters = Vec::with_capacity(f.params.len());
    for (index, &(span, param)) in f.params.iter().enumerate() {
        let param = if let Some(v) = variant
            && v.specializes(index)
        {
            ir::Parameter::Value(v.argument.ty())
        } else {
            param
        };
        parameters.push(match param {
            ir::Parameter::Value(ty) => ir::Parameter::Value(rebase(ty, span)?),
            borrow => borrow,
        });
    }
    Ok(ir::Signature {
        parameters,
        result: match variant {
            Some(v) if v.result => v.argument.ty(),
            _ => rebase(f.result, f.name)?,
        },
    })
}

fn build_adaptive(
    graph: modules::Graph<'_>,
    profile: Profile,
    _edition: Edition,
    t: &mut Timings,
    session: &mut adaptive::Session,
) -> std::result::Result<Program, ProjectError> {
    build_program(graph, profile, t, None, Some(session))
}

fn build_program(
    mut graph: modules::Graph<'_>,
    profile: Profile,
    t: &mut Timings,
    mut editor: Option<&mut editor::SourceIndex>,
    adaptive: Option<&mut adaptive::Session>,
) -> std::result::Result<Program, ProjectError> {
    let start = Timings::start();
    let mut namespaces = Vec::new();
    let mut records = Vec::new();
    let mut signatures = Vec::new();
    let mut variants = Vec::new();
    let mut bodies = Vec::new();
    let mut foreign_symbols = BTreeMap::<String, (usize, Span)>::new();
    // Gather every signature before resolving even the first body. Binding IDs
    // stay local to an invocation. Only declaration and literal IDs are rebased.
    for (id, unit) in graph.units.iter_mut().enumerate() {
        let source = &graph.sources[id];
        let module = &graph.modules[id];
        let names = namespace(&source.bytes, unit, module).map_err(|e| source.error(e))?;
        records.append(&mut unit.records);
        for f in unit.functions.drain(..) {
            let first = signatures.len();
            if let Some(generic) = &f.generic {
                for argument in [ir::Element::Int, ir::Element::Bool] {
                    let variant = Some(ir::Specialization {
                        argument,
                        binder: generic.binder,
                        parameters: generic.parameters,
                        result: generic.result,
                    });
                    signatures.push(
                        signature(&f, module.records.start, variant)
                            .map_err(|e| source.error(e))?,
                    );
                    variants.push(variant);
                }
            } else {
                signatures
                    .push(signature(&f, module.records.start, None).map_err(|e| source.error(e))?);
                variants.push(None);
            }
            let instances = first..signatures.len();
            let params: Vec<_> = f.params.iter().map(|p| p.0).collect();
            let scope = resolve::declare(&source.bytes, params.iter().copied())
                .map_err(|e| source.error(e))?;
            for &span in &params {
                resolve::check_alias(&source.bytes, &names.aliases, span)
                    .map_err(|e| source.error(e))?;
            }
            if let Some(external) = &f.external {
                if profile != Profile::P64 {
                    return Err(source.error(Diagnostic::new(
                        "F003",
                        "interop",
                        f.name,
                        "external functions require P64",
                    )));
                }
                let symbol = &external.binding.symbol;
                if let Some(&(first_id, first_span)) = foreign_symbols.get(symbol) {
                    let diagnostic = Diagnostic::new(
                        "F004",
                        "interop",
                        external.symbol_span,
                        format!("duplicate native symbol {symbol}"),
                    );
                    let label = "first external symbol declaration";
                    return Err(if first_id == id {
                        source.error(diagnostic.related(first_span, label))
                    } else {
                        let first = &graph.sources[first_id];
                        source.error(diagnostic).with_location(
                            &first.file,
                            &first.bytes,
                            first_span,
                            label,
                        )
                    });
                }
                if foreign_symbols.len() == ir::MAX_FOREIGN_FUNCTIONS {
                    return Err(source.error(Diagnostic::new(
                        "F002",
                        "interop",
                        f.name,
                        format!(
                            "a project supports at most {} external functions",
                            ir::MAX_FOREIGN_FUNCTIONS
                        ),
                    )));
                }
                foreign_symbols.insert(symbol.clone(), (id, external.symbol_span));
            }
            let external = f.external.map(|external| external.binding);
            bodies.push((
                id, f.name, f.exported, params, scope, f.body, instances, external,
            ));
        }
        namespaces.push(names);
    }

    let resolution_error = |id: usize, e| {
        let source = &graph.sources[id];
        match e {
            resolve::ResolutionError::Local(diagnostic) => source.error(diagnostic),
            resolve::ResolutionError::Private {
                call,
                module,
                declaration,
            } => {
                let target = &graph.sources[module];
                source
                    .error(Diagnostic::new(
                        "G001",
                        "resolution",
                        call,
                        "function is private to its module",
                    ))
                    .with_location(
                        &target.file,
                        &target.bytes,
                        declaration,
                        "private declaration",
                    )
            }
        }
    };
    for (id, unit) in graph.units.iter().enumerate() {
        let source = &graph.sources[id];
        for &(callee, count) in &unit.extension_targets {
            let target = resolve::resolve_call(
                &source.bytes,
                callee,
                count,
                id,
                &namespaces,
                callee.name,
                editor.as_deref_mut().filter(|index| index.observes(id)),
            )
            .map_err(|error| resolution_error(id, error))?;
            let arity = match target {
                ir::Op::Call(function, _) => signatures[function].parameters.len(),
                ir::Op::Intrinsic(intrinsic, _) => intrinsic.arity(),
                _ => unreachable!("callee resolution always produces a callable operation"),
            };
            if count != arity {
                return Err(source.error(Diagnostic::new(
                    "G018",
                    "grammar extension",
                    callee.name,
                    format!(
                        "target requires {arity} arguments but the expression maps {count} slots"
                    ),
                )));
            }
        }
    }
    let mut resolve_body = |id: usize, body, scope| {
        let source = &graph.sources[id];
        resolve::resolve(
            &source.bytes,
            body,
            scope,
            id,
            &namespaces,
            editor.as_deref_mut().filter(|index| index.observes(id)),
        )
        .map_err(|error| resolution_error(id, error))
    };
    let bodies = bodies
        .into_iter()
        .map(
            |(id, name, exported, params, scope, body, instances, external)| {
                resolve_body(id, body, scope).map(|ops| adaptive::functions::Body {
                    module: id,
                    name,
                    exported,
                    parameters: params,
                    ops,
                    instances,
                    external,
                })
            },
        )
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let resolved = resolve_body(
        0,
        std::mem::take(&mut graph.units[0].root),
        Default::default(),
    )?;
    t.record("resolve", start);
    let start = Timings::start();

    let context = adaptive::functions::Context {
        sources: &graph.sources,
        profile,
        signatures: &signatures,
        variants: &variants,
        records: &records,
    };
    let parallel = adaptive.as_ref().is_some_and(|session| session.parallel());
    let (functions, workers) = context.functions(bodies, parallel);
    if let Some(session) = adaptive {
        session.worker_count(workers);
    }
    let functions = functions?;
    let entry = &graph.sources[0];
    let (code, origins) = ir::typecheck(
        &entry.bytes,
        resolved,
        profile,
        (&signatures, &variants),
        None,
        &[],
        &records,
    )
    .map_err(|e| entry.error(e))?;
    t.record("type_and_construct", start);
    let start = Timings::start();
    let package = graph
        .package
        .map(|policy| ir::PackageContext::new(policy, &graph.modules));
    let program = Program {
        modules: graph.modules,
        records,
        functions,
        signatures,
        literals: graph.literals,
        file_capabilities: graph.file_capabilities,
        profile,
        code,
        origins,
        package,
    };
    program
        .validate_structure()
        .map_err(|e| entry.error(Diagnostic::new("C002", "IR", Span::default(), e)))?;
    program.validate_package_authority().map_err(|denial| {
        graph.sources[denial.module].error(Diagnostic::new(
            "K007",
            "packages",
            denial.span,
            denial.message,
        ))
    })?;
    t.record("validate_ir", start);
    Ok(program)
}
#[cfg(test)]
mod tests {
    use super::*;

    // A fixture digest provider isolates frontend and IR tests from the host's
    // SHA-256 implementation, which is covered by package qualification.
    fn locked_fixture(a: &str, b: &str, grants: &[&str]) -> package::Plan {
        let digest = "a".repeat(64);
        let mut root = format!(
            "syle-package 1\nkind project\nname demo\nversion 1.0.0\nedition evolution\nentry app/main.syl\nrequires a 1.0.0 {digest}\n"
        );
        for name in grants {
            root.push_str(&format!("grant {name} 1.0.0 {digest} stdout\n"));
        }
        let a_manifest = format!(
            "syle-package 1\nkind library\nname a\nversion 1.0.0\nedition evolution\nentry lib.syl\nauthority stdout\nrequires b 1.0.0 {digest}\nsource lib.syl {digest}\n"
        );
        let b_manifest = format!(
            "syle-package 1\nkind library\nname b\nversion 1.0.0\nedition evolution\nentry lib.syl\nauthority stdout\nsource lib.syl {digest}\n"
        );
        let files = BTreeMap::from([
            ("Syle.package", root.as_bytes()),
            ("packages/a/Syle.package", a_manifest.as_bytes()),
            ("packages/a/src/lib.syl", a.as_bytes()),
            ("packages/b/Syle.package", b_manifest.as_bytes()),
            ("packages/b/src/lib.syl", b.as_bytes()),
        ]);
        package::resolve(|name, _| Ok(files[name].to_vec()), |_| Ok(digest.clone())).unwrap()
    }

    #[test]
    fn locked_graph_checks_each_import_and_seals_provenance() {
        let a = r#"Import "packages/b/lib.syl" as b Export Function value() returns Int Return b::value() End function"#;
        let b = "Export Function value() returns Int Return 1 End function";
        let plan = locked_fixture(a, b, &[]);
        let locked = plan.verify_lock(plan.lock()).unwrap();
        let source =
            br#"Import "own.syl" as own Import "packages/a/lib.syl" as a Yield a::value()"#;
        let load = |name: &str| {
            assert_eq!(name, "app/own.syl");
            Ok(Vec::new())
        };
        for profile in [Profile::P32, Profile::P64] {
            let compile = |bytes| {
                compile_locked_package(
                    Path::new("root"),
                    &locked,
                    bytes,
                    profile,
                    &mut Timings::default(),
                    load,
                )
            };
            let mut program = compile(source).unwrap();
            let names: Vec<_> = program.modules.iter().map(|m| m.source.as_str()).collect();
            assert_eq!(
                names,
                [
                    "app/main.syl",
                    "app/own.syl",
                    "packages/a/lib.syl",
                    "packages/b/lib.syl"
                ]
            );
            program.modules[3].source = "app/b.syl".to_owned();
            assert!(program.validate().is_err());
            let mut program = compile(source).unwrap();
            program.modules[2].imports[0].target = 1;
            assert!(program.validate().is_err());
            let forbidden =
                br#"Import "packages/a/lib.syl" as a Import "packages/b/lib.syl" as b Yield 0"#;
            let error = compile(forbidden).unwrap_err();
            assert_eq!(error.diagnostic.code, "K006");
            assert_eq!(error.source, Path::new("root").join("app/main.syl"));
        }
    }

    #[test]
    fn locked_authority_covers_recursive_private_functions_and_revalidates_ir() {
        use ir::{Instruction, Op, Ty};
        let a = r#"Import "packages/b/lib.syl" as b
            Export Function value() returns Int Return 1 End function
            Function first() returns Int Return second() End function
            Function second() returns Int Return if false then first() else b::value() End function"#;
        let b = "Export Function value() returns Int Display 1 Return 1 End function";
        let source = br#"Import "packages/a/lib.syl" as a Yield 0"#;
        let compile = |plan: &package::Plan| {
            let locked = plan.verify_lock(plan.lock()).unwrap();
            compile_locked_package(
                Path::new("root"),
                &locked,
                source,
                Profile::P64,
                &mut Timings::default(),
                |_| unreachable!("all imports are vendored"),
            )
        };
        let error = compile(&locked_fixture(a, b, &["b"])).unwrap_err();
        assert_eq!(error.diagnostic.code, "K007");
        assert!(error.diagnostic.message.contains("package a"));
        assert_eq!(
            error.source,
            Path::new("root").join("packages/a/src/lib.syl")
        );
        let error = compile(&locked_fixture(a, b, &["a"])).unwrap_err();
        assert_eq!(error.diagnostic.code, "K007");
        assert!(error.diagnostic.message.contains("package b"));
        compile(&locked_fixture(a, b, &["a", "b"]))
            .unwrap()
            .validate()
            .unwrap();

        let pure = "Export Function value() returns Int Return 1 End function";
        let mut program = compile(&locked_fixture(a, pure, &[])).unwrap();
        let target = program.functions.last_mut().unwrap();
        let origin = target.origins[0];
        target.origins.splice(0..0, [origin, origin]);
        target.code.splice(
            0..0,
            [
                Instruction {
                    op: Op::Int(1),
                    ty: Some(Ty::Int),
                },
                Instruction {
                    op: Op::Display,
                    ty: None,
                },
            ],
        );
        program.validate_structure().unwrap();
        assert!(
            program
                .validate()
                .unwrap_err()
                .contains("requires a root grant")
        );
        assert!(backend::object(&program, &mut Timings::default()).is_err());
    }

    fn front(s: &str) -> Result<Program> {
        compile(s.as_bytes(), Profile::P64, &mut Timings::default())
    }
    #[test]
    fn grammar_and_canonical_names() {
        let a = front("Let x be 1 y=x plus 2 Yield y").unwrap();
        let b = front("Let a=1.\r\nLet b be (a + 2).Yield b.").unwrap();
        assert_eq!(a.instructions(), b.instructions());
        assert_ne!(a.origins()[0].span, b.origins()[0].span);
        assert_ne!(
            front("a=1 b=1 Yield a").unwrap().instructions(),
            front("a=1 b=1 Yield b").unwrap().instructions()
        );
    }

    #[test]
    fn external_binding_uses_ordinary_resolution_and_keeps_metadata_out_of_literals() {
        let source = r#"
            Import "binding.syl" as binding
            Define expression score version 1 "foreign score {x}" using binding::score(x) End expression
            Use expression score version 1
            Display "entry"
            Yield foreign score 7
        "#;
        let binding = br#"
            Export External Function score(x: Int) returns Int From "math" symbol "syle_ext_score" ABI "windows-x64-c-v1" End external.
            Function helper() returns Int Display "helper" Return 0 End function
        "#;
        let build = |source: &str| {
            compile_project(
                Path::new("entry.syl"),
                source.as_bytes(),
                Profile::P64,
                Edition::Evolution,
                &mut Timings::default(),
                |name| {
                    assert_eq!(name, "binding.syl");
                    Ok(binding.to_vec())
                },
            )
            .unwrap()
        };
        let phrase = build(source);
        let direct = build(&source.replace("Yield foreign score 7", "Yield binding::score(7)"));
        assert_eq!(phrase.instructions(), direct.instructions());
        assert!(
            phrase
                .instructions()
                .iter()
                .any(|i| i.op == ir::Op::Call(0, 1))
        );
        assert_eq!(phrase.literals(), ["entry", "helper"]);
        let f = &phrase.functions()[0];
        assert_eq!(f.module, 1);
        assert!(f.exported && f.code.is_empty() && f.origins.is_empty());
        assert_eq!(
            f.external,
            Some(ir::ForeignFunction {
                abi: ir::ForeignAbi::WindowsX64C1,
                adapter: "math".to_owned(),
                symbol: "syle_ext_score".to_owned(),
            })
        );

        let identifiers = b"External=1 From=2 symbol=3 ABI=4 external=5 Yield External + From + symbol + ABI + external";
        for edition in [Edition::Genesis, Edition::Evolution] {
            compile_edition(identifiers, Profile::P64, edition, &mut Timings::default()).unwrap();
        }
    }

    #[test]
    fn foreign_binding_ir_rejects_forged_metadata() {
        let source = br#"
            External Function a(x: Int) returns Int From "first" symbol "syle_ext_a" ABI "windows-x64-c-v1" End external
            External Function b() returns Int From "second" symbol "syle_ext_b" ABI "windows-x64-c-v1" End external
            Yield a(b())
        "#;
        let compile = || {
            compile_edition(
                source,
                Profile::P64,
                Edition::Evolution,
                &mut Timings::default(),
            )
            .unwrap()
        };
        let invalid: [fn(&mut Program); 7] = [
            |p| p.profile = Profile::P32,
            |p| p.functions[0].external.as_mut().unwrap().adapter = "First".to_owned(),
            |p| p.functions[0].external.as_mut().unwrap().symbol = "syle_ext_".to_owned(),
            |p| p.functions[1].external.as_mut().unwrap().symbol = "syle_ext_a".to_owned(),
            |p| p.signatures[0].parameters[0] = ir::Parameter::BorrowText,
            |p| p.functions[0].code.push(p.code[0]),
            |p| p.functions[0].origins.push(p.origins[0]),
        ];
        for (index, mutate) in invalid.into_iter().enumerate() {
            let mut program = compile();
            mutate(&mut program);
            assert!(program.validate().is_err(), "forgery {index}");
        }
        assert_eq!(
            compile_edition(
                source,
                Profile::P32,
                Edition::Evolution,
                &mut Timings::default()
            )
            .unwrap_err()
            .code,
            "F003"
        );
    }

    #[test]
    fn incomplete_and_nested() {
        for s in [
            "Yield 1 + .",
            "Yield if true then 1",
            "x=1 + y=2 Yield x",
            "Yield (2 3)",
        ] {
            assert!(front(s).is_err());
        }
        let deep = format!("Yield {}1{}", "(".repeat(3000), ")".repeat(3000));
        assert_eq!(front(&deep).unwrap_err().code, "C001");
        let wide = format!("Yield 1{}", " + 1".repeat(4000));
        front(&wide).unwrap();
    }
    #[test]
    fn long_lexemes_and_size_limits() {
        let name = "x".repeat(100_000);
        front(&format!("{name}=42 Yield {name}")).unwrap();
        assert_eq!(
            front(&format!("Yield {}", "9".repeat(100_000)))
                .unwrap_err()
                .code,
            "G008"
        );
        assert_eq!(
            front(&" ".repeat(source::MAX_BYTES + 1)).unwrap_err().code,
            "C001"
        );
        assert_eq!(front(&"x=1 ".repeat(22_000)).unwrap_err().code, "C001");
    }
    #[test]
    fn invalid_ir_cannot_lower() {
        let mut p = front("x=1 Yield x").unwrap();
        p.code[2].op = ir::Op::Read(3);
        assert!(p.validate().is_err());
        assert!(backend::object(&p, &mut Timings::default()).is_err());
        let mut q = front("Yield if true then 1 else 2").unwrap();
        q.code[0].ty = Some(ir::Ty::Int);
        assert!(q.validate().is_err());
    }
    #[test]
    fn evolution_validator_checks_update_identity_and_type() {
        for invalid in [ir::Op::Update(9), ir::Op::Update(0)] {
            let mut p = compile_edition(
                b"flag=true x=1 Set x to 2 Yield x",
                Profile::P64,
                Edition::Evolution,
                &mut Timings::default(),
            )
            .unwrap();
            let update = p
                .code
                .iter_mut()
                .find(|i| matches!(i.op, ir::Op::Update(_)))
                .unwrap();
            update.op = invalid;
            assert!(p.validate().is_err());
            assert!(backend::object(&p, &mut Timings::default()).is_err());
        }
    }

    #[test]
    fn control_flow_validator_checks_scopes_and_delimiters() {
        use ir::Op::*;
        let compile = || {
            compile_edition(
            b"outer=1 If true then v=2 else v=3 End if While false do v=4 End while Yield outer",
            Profile::P64,Edition::Evolution,&mut Timings::default()).unwrap()
        };
        let identities: Vec<_> = compile()
            .code
            .iter()
            .filter_map(|ins| {
                if let Bind(id) = ins.op {
                    Some(id)
                } else {
                    None
                }
            })
            .collect();
        assert_eq!(identities, [0, 1, 2, 3]);
        for (before, after) in [
            (Read(0), Read(1)),
            (Read(0), Read(2)),
            (Read(0), Read(3)),
            (Int(1), Read(0)),
            (Int(3), Read(1)),
            (Otherwise, EndLoop),
            (EndLoop, EndIf),
            (LoopTest, IfStart),
            (LoopHead, EndIf),
            (EndIf, Yield),
        ] {
            let mut program = compile();
            let instruction = program.code.iter_mut().find(|i| i.op == before).unwrap();
            instruction.op = after;
            assert!(program.validate().is_err(), "{before:?} -> {after:?}");
            assert!(backend::object(&program, &mut Timings::default()).is_err());
        }
    }

    #[test]
    fn invalid_io_cannot_lower() {
        use ir::Op::*;
        let compile = || {
            compile_edition(b"b=true x=1 If false then z=2 End if While false do Read x End while Display \"abc\" Yield 0",Profile::P64,Edition::Evolution,&mut Timings::default()).unwrap()
        };
        for (before, after) in [
            (Input(1), Input(0)),
            (Input(1), Input(2)),
            (Input(1), Input(9)),
            (DisplayText(0), DisplayText(1)),
            (DisplayText(0), Display),
            (LoopTest, Display),
            (LoopHead, Display),
        ] {
            let mut p = compile();
            p.code.iter_mut().find(|i| i.op == before).unwrap().op = after;
            assert!(p.validate().is_err());
            assert!(backend::object(&p, &mut Timings::default()).is_err());
        }
        let mut p = compile();
        p.literals[0].push('\0');
        assert!(p.validate().is_err());
    }

    #[test]
    fn invalid_functions_cannot_lower() {
        use ir::Op::*;
        let compile = || {
            compile_edition(
                b"Function f(x:Int) returns Int Return f(x) End function Yield f(2)",
                Profile::P64,
                Edition::Evolution,
                &mut Timings::default(),
            )
            .unwrap()
        };
        for (index, op) in [(0, Read(1)), (1, Call(2, 1)), (1, Call(0, 0)), (2, Yield)] {
            let mut p = compile();
            p.functions[0].code[index].op = op;
            assert!(p.validate().is_err());
            assert!(backend::object(&p, &mut Timings::default()).is_err());
        }
        let mut p = compile();
        p.signatures[0].result = ir::Ty::Bool;
        assert!(p.validate().is_err());
        let mut p = compile();
        p.functions.clear();
        assert!(p.validate().is_err());
        let mut p = compile();
        p.code.last_mut().unwrap().op = Return;
        assert!(p.validate().is_err());
    }
    #[test]
    fn forged_ownership_cannot_lower() {
        use ir::Op::*;
        let compile = |src: &[u8]| {
            compile_edition(
                src,
                Profile::P64,
                Edition::Evolution,
                &mut Timings::default(),
            )
            .unwrap()
        };
        for (at, op) in [
            (0, NewText(9)),
            (2, Read(0)),
            (2, Inspect(0)),
            (4, Move(1)),
            (4, Inspect(0)),
            (4, Inspect(99)),
            (5, Return),
        ] {
            let mut p = compile(b"x=\"a\" y=x Display y Yield 0");
            p.code[at].op = op;
            assert!(p.validate().is_err(), "{op:?}");
            assert!(backend::object(&p, &mut Timings::default()).is_err());
        }
        let mut p = compile(b"x=\"a\" If true then y=x End if Set x to \"b\" Display x Yield 0");
        let at = p.code.iter().position(|i| i.op == Update(0)).unwrap();
        p.code.drain(at - 1..=at);
        p.origins.drain(at - 1..=at);
        assert!(p.validate().is_err());
        let mut p = compile(
            b"Function f(x:Text) returns Text Return x End function Display f(\"a\") Yield 0",
        );
        p.functions[0].code[0].op = Inspect(0);
        assert!(p.validate().is_err());
    }
    #[test]
    fn moved_diagnostics_preserve_both_locations() {
        let src = b"x=\"a\" y=x Display x Yield 0";
        let err = compile_edition(
            src,
            Profile::P64,
            Edition::Evolution,
            &mut Timings::default(),
        )
        .unwrap_err();
        assert_eq!(
            (err.code, err.span, err.related.unwrap().0),
            ("G015", source::Span::new(18, 19), source::Span::new(8, 9))
        );
    }
    #[test]
    fn borrowing_invariants() {
        use ir::Op::*;
        let compile = |s: &[u8]| {
            compile_edition(s, Profile::P64, Edition::Evolution, &mut Timings::default())
        };
        let valid=b"Function f(v:borrow Text) returns Int Display v Return 0 End function x=\"a\" Yield f(x)";
        for op in [Move(0), Inspect(0), Read(0), Loan(1), NewText(0)] {
            let mut p = compile(valid).unwrap();
            p.code[2].op = op;
            assert!(p.validate().is_err());
            assert!(backend::object(&p, &mut Timings::default()).is_err());
        }
        let mut p = compile(valid).unwrap();
        p.signatures[0].parameters[0] = ir::Parameter::Value(ir::Ty::Text);
        assert!(p.validate().is_err());
        let mut p =
            compile(b"Function f(v:Text) returns Text Return v End function Yield 0").unwrap();
        p.signatures[0].parameters[0] = ir::Parameter::BorrowText;
        assert!(p.validate().is_err());
        let src=b"Function f(a:borrow Text,b:Text) returns Int Return 0 End function x=\"a\" Yield f(x,x)";
        let err = compile(src).unwrap_err();
        assert_eq!(err.code, "G017");
        assert_eq!(err.span.start, src.len() - 2);
        assert_eq!(err.related.unwrap().0.start, src.len() - 4);
    }
    #[test]
    fn array_ir_checks_initialization_and_write_permissions() {
        use ir::{Element, Op};
        let compile = |src: &[u8]| {
            compile_edition(
                src,
                Profile::P64,
                Edition::Evolution,
                &mut Timings::default(),
            )
            .unwrap()
        };
        let example = b"a=[1,2] Set a[0] to a[1] Yield a[0]";
        for (original, forged) in [
            (
                Op::ArrayStart(2, Some(Element::Int)),
                Op::ArrayStart(2, Some(Element::Bool)),
            ),
            (
                Op::ArrayStart(2, Some(Element::Int)),
                Op::ArrayStart(2, None),
            ),
            (
                Op::ArrayStart(2, Some(Element::Int)),
                Op::ArrayStart(3, Some(Element::Int)),
            ),
            (Op::ArrayElement(0), Op::ArrayElement(1)),
            (Op::ReserveArray(0), Op::Loan(0)),
            (Op::Loan(0), Op::Move(0)),
            (Op::IndexCheck, Op::IndexWrite),
        ] {
            let mut program = compile(example);
            program
                .code
                .iter_mut()
                .find(|i| i.op == original)
                .unwrap()
                .op = forged;
            assert!(program.validate().is_err(), "{forged:?}");
            assert!(backend::object(&program, &mut Timings::default()).is_err());
        }
        let mut program = compile(
            b"Function f(a:Array<Int>) returns Int Set a[0] to 9 Return 0 End function Yield 0",
        );
        program.signatures[0].parameters[0] = ir::Parameter::BorrowArray(Element::Int);
        assert!(program.validate().is_err());
        let mut program = compile(b"x=\"a\" Yield byteLength(x)");
        let call = program
            .code
            .iter_mut()
            .find(|i| matches!(i.op, Op::Intrinsic(..)))
            .unwrap();
        call.op = Op::Intrinsic(ir::Intrinsic::ByteLength, 0);
        assert!(program.validate().is_err());
    }

    #[test]
    fn mutable_borrow_ir_rejects_aliases_and_mode_changes() {
        use ir::{Element, Op, Parameter};
        let compile = |source: &[u8]| {
            compile_edition(
                source,
                Profile::P64,
                Edition::Evolution,
                &mut Timings::default(),
            )
            .unwrap()
        };
        let mut program = compile(b"Function f(a:borrow mutable Array<Int>,b:borrow Array<Int>) returns Int Return length(b) End function a=[1] b=[2] Yield f(a,b)");
        program
            .code
            .iter_mut()
            .find(|i| i.op == Op::Loan(1))
            .unwrap()
            .op = Op::Loan(0);
        assert!(program.validate().is_err());
        assert!(backend::object(&program, &mut Timings::default()).is_err());

        let mut program = compile(b"Function f(a:borrow mutable Array<Int>) returns Int Set a[0] to 3 Return 0 End function Yield 0");
        program.signatures[0].parameters[0] = Parameter::BorrowArray(Element::Int);
        assert!(program.validate().is_err());

        let mut program = compile(b"Function f(a:borrow mutable Array<Int>) returns Int Return length(a) End function a=[1] Yield f(a)");
        program
            .code
            .iter_mut()
            .find(|i| i.op == Op::ExclusiveLoan(0))
            .unwrap()
            .op = Op::Loan(0);
        assert!(program.validate().is_err());
    }

    #[test]
    fn for_each_ir_guards_scope_and_access() {
        use ir::Op;
        let compile = |src: &[u8]| {
            compile_edition(
                src,
                Profile::P64,
                Edition::Evolution,
                &mut Timings::default(),
            )
            .unwrap()
        };
        let src = b"a=[1] b=[2] For each x in a do Set b[0] to x End for Yield 0";
        for (original, forged) in [
            (Op::TraversalLoan(0), Op::Loan(0)),
            (Op::TraversalLoan(0), Op::TraversalLoan(1)),
            (Op::EachStart(2, None), Op::EachStart(1, None)),
            (Op::EachEnd, Op::EndLoop),
        ] {
            let mut p = compile(src);
            p.code.iter_mut().find(|i| i.op == original).unwrap().op = forged;
            assert!(p.validate().is_err(), "{forged:?}");
            assert!(backend::object(&p, &mut Timings::default()).is_err());
        }
        let mut p = compile(src);
        p.code
            .iter_mut()
            .find(|i| i.op == Op::EachStart(2, None))
            .unwrap()
            .ty = Some(ir::Ty::Bool);
        assert!(p.validate().is_err());
    }

    #[test]
    fn for_each_normalizes_across_layouts() {
        let source = include_bytes!("../examples/evolution/for-each-integers.syl");
        let compact = b"values=[10,20,30]. total=0 For each value in values do Set total to total+value. End for. Yield total.";
        for profile in [Profile::P32, Profile::P64] {
            let compile = |src: &[u8]| {
                compile_edition(src, profile, Edition::Evolution, &mut Timings::default()).unwrap()
            };
            assert_eq!(
                compile(source).instructions(),
                compile(compact).instructions()
            );
        }
    }

    #[test]
    fn record_ir_rejects_invalid_field_and_nominal_identity() {
        use ir::Op;
        let compile = || {
            compile_edition(
                b"Record A(x:Int) Record B(x:Int) p=New record A(1) Set Field named x of p to 2 Yield Field named x of p",
                Profile::P64, Edition::Evolution, &mut Timings::default()
            ).unwrap()
        };
        for (from, to) in [
            (Op::NewRecord(0, 1), Op::NewRecord(99, 1)),
            (Op::NewRecord(0, 1), Op::NewRecord(1, 1)),
            (Op::NewRecord(0, 1), Op::NewRecord(0, 0)),
            (Op::ReadField(0, 0), Op::ReadField(0, -1)),
            (Op::WriteField(0, 0), Op::WriteField(0, 1)),
        ] {
            let mut program = compile();
            program.code.iter_mut().find(|i| i.op == from).unwrap().op = to;
            assert!(program.validate().is_err(), "{to:?}");
            assert!(backend::object(&program, &mut Timings::default()).is_err());
        }
    }

    #[test]
    fn record_expansion_keeps_native_frame_guard() {
        let mut src = String::from(
            "Record Wide(a:Int,b:Int,c:Int,d:Int,e:Int,f:Int,g:Int,h:Int) Function wide(",
        );
        let parameters: Vec<_> = (0..64).map(|i| format!("p{i}:Wide")).collect();
        src.push_str(&parameters.join(","));
        src.push_str(") returns Int Return Field named h of p63 End function p=New record Wide(1,2,3,4,5,6,7,8) Yield wide(");
        src.push_str(&["p"; 64].join(","));
        src.push(')');
        let program = compile_edition(
            src.as_bytes(),
            Profile::P64,
            Edition::Evolution,
            &mut Timings::default(),
        )
        .unwrap();
        let error = backend::object(&program, &mut Timings::default())
            .unwrap_err()
            .to_string();
        assert!(error.contains("native frame exceeds 3072 bytes"), "{error}");
    }

    #[test]
    fn indexed_binders_are_distinct_and_scoped_in_ir() {
        use ir::Op;
        for (source, expected, forged) in [
            (
                b"a=[1] For each x at i in a do Display i End for Yield 0".as_slice(),
                Op::EachStart(1, Some(2)),
                Op::EachStart(1, Some(1)),
            ),
            (
                b"a=[1] Yield Sum of x+i for x at i in a End sum".as_slice(),
                Op::SumStart(1, Some(2)),
                Op::SumStart(1, Some(4)),
            ),
        ] {
            let mut program = compile_edition(
                source,
                Profile::P64,
                Edition::Evolution,
                &mut Timings::default(),
            )
            .unwrap();
            program
                .code
                .iter_mut()
                .find(|i| i.op == expected)
                .unwrap()
                .op = forged;
            assert!(program.validate().is_err());
            assert!(backend::object(&program, &mut Timings::default()).is_err());
        }
    }

    #[test]
    fn sum_ir_checks_filter_and_operand_boundaries() {
        use ir::Op;
        let source = b"a=[1] Yield 5+Sum of x for x in a where x>0 End sum";
        let compile = || {
            compile_edition(
                source,
                Profile::P64,
                Edition::Evolution,
                &mut Timings::default(),
            )
            .unwrap()
        };
        for (from, to) in [
            (Op::TraversalLoan(0), Op::Loan(0)),
            (Op::SumStart(1, None), Op::SumStart(0, None)),
            (Op::SumFilter, Op::SumEnd),
            (Op::SumEnd, Op::EachEnd),
            (Op::Read(1), Op::Add),
        ] {
            let mut program = compile();
            program.code.iter_mut().find(|i| i.op == from).unwrap().op = to;
            assert!(program.validate().is_err(), "{to:?}");
            assert!(backend::object(&program, &mut Timings::default()).is_err());
        }
        let mut program = compile();
        for i in program.code.iter_mut().filter(|i| i.op == Op::Gt) {
            i.op = Op::Add;
            i.ty = Some(ir::Ty::Int);
        }
        assert!(program.validate().is_err());
    }

    #[test]
    fn sum_normalizes_across_layouts() {
        let source = include_bytes!("../examples/evolution/sum-filtered.syl");
        let paragraph = b"values=[1,2,3,4,5,6]. Yield Sum\n of x for x\n in values where x modulo 2 equals 0 End sum.";
        for profile in [Profile::P32, Profile::P64] {
            let compile = |src: &[u8]| {
                compile_edition(src, profile, Edition::Evolution, &mut Timings::default()).unwrap()
            };
            assert_eq!(
                compile(source).instructions(),
                compile(paragraph).instructions()
            );
        }
    }

    #[test]
    fn arrays_normalize_across_layouts() {
        let compile = |src: &[u8]| {
            compile_edition(
                src,
                Profile::P32,
                Edition::Evolution,
                &mut Timings::default(),
            )
            .unwrap()
        };
        let a =
            compile(b"Let numbers be [2, 3] Set numbers[0] to numbers[1] plus 1 Yield numbers[0]");
        let b = compile(b"a=[2,3].\r\nSet a[0] to a[1]+1.\r\nYield (a[0]).");
        assert_eq!(a.instructions(), b.instructions());
        assert_ne!(a.origins(), b.origins());
    }

    #[test]
    fn guard_location() {
        let unicode = "Yield π.".as_bytes();
        let bad = compile(unicode, Profile::P64, &mut Timings::default()).unwrap_err();
        assert!(
            bad.render(std::path::Path::new("unicode.syl"), unicode)
                .contains("1:7-1:8 bytes [6,8)")
        );

        let bytes = b"x = 2.\r\nYield if\r\n x then 2 else 0.";
        let e = compile(bytes, Profile::P32, &mut Timings::default()).unwrap_err();
        assert_eq!(
            (e.code, e.span, e.related.unwrap().0),
            ("G005", source::Span::new(19, 20), source::Span::new(14, 34))
        );
        assert!(
            e.render(std::path::Path::new("test.syl"), bytes)
                .contains("2:7-3:17")
        );
    }
}
