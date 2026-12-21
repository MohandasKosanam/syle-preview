use crate::editor::{SourceIndex, SymbolKind, TokenKind};
use crate::ir::{Callee, ContextRef, FileMode, Intrinsic, Located, Op, Parsed, Resolved};
use crate::source::{Diagnostic, Result, Span};
use std::collections::HashMap;
pub type Names<'a> = HashMap<&'a [u8], (usize, Span)>;
type FileCapabilities<'a> = HashMap<&'a [u8], (usize, FileMode, Span)>;

#[derive(Clone, Copy)]
struct ContextBinding {
    id: usize,
    span: Span,
}

struct TraversalContext {
    element: ContextBinding,
    index: Option<ContextBinding>,
}

#[derive(Default)]
struct Scope<'a> {
    names: Names<'a>,
    result: Option<ContextBinding>,
    traversal: Option<TraversalContext>,
}

pub fn declare(bytes: &[u8], spans: impl Iterator<Item = Span>) -> Result<Names<'_>> {
    let mut names = Names::new();
    for (id, s) in spans.enumerate() {
        if let Some((_, first)) = names.insert(&bytes[s.start..s.end], (id, s)) {
            return Err(
                Diagnostic::new("G009", "resolution", s, "duplicate declaration")
                    .related(first, "first declaration"),
            );
        }
    }
    Ok(names)
}
pub struct Namespace<'a> {
    pub functions: Names<'a>,
    pub records: Names<'a>,
    pub aliases: Names<'a>,
    pub file_capabilities: FileCapabilities<'a>,
    pub exported: Vec<bool>,
    pub function_base: usize,
    pub literal_base: usize,
    pub metadata_literals: usize,
}

pub enum ResolutionError {
    Local(Diagnostic),
    Private {
        call: Span,
        module: usize,
        declaration: Span,
    },
}
impl From<Diagnostic> for ResolutionError {
    fn from(error: Diagnostic) -> Self {
        Self::Local(error)
    }
}

pub fn check_alias(bytes: &[u8], aliases: &Names<'_>, span: Span) -> Result<()> {
    if let Some(&(_, alias)) = aliases.get(&bytes[span.start..span.end]) {
        return Err(Diagnostic::new(
            "G009",
            "resolution",
            span,
            "name conflicts with an import alias",
        )
        .related(alias, "import alias"));
    }
    Ok(())
}

pub fn resolve<'a>(
    bytes: &'a [u8],
    parsed: Parsed,
    params: Names<'a>,
    module: usize,
    namespaces: &[Namespace<'_>],
    mut editor: Option<&mut SourceIndex>,
) -> std::result::Result<Resolved, ResolutionError> {
    let local = &namespaces[module];
    // Import paths and expression templates are leading compile-time text.
    let literal = |id: usize| local.literal_base + (id - local.metadata_literals);
    let mut next_id = params.len();
    let mut scopes = vec![Scope {
        names: params,
        ..Scope::default()
    }];
    let mut expired = HashMap::new();
    let mut ops = Vec::with_capacity(parsed.len());
    for mut event in parsed {
        // Parser-produced markers delimit the declaration environments of sibling bodies.
        if matches!(
            event.op,
            Op::Otherwise
                | Op::EndIf
                | Op::EndLoop
                | Op::RepeatEnd
                | Op::EachEnd
                | Op::SumEnd
                | Op::CollectEnd
                | Op::CountEnd
                | Op::MatchElse(_)
                | Op::MatchEnd
        ) {
            for (name, (_, span)) in scopes.pop().unwrap().names {
                expired.insert(name, span);
            }
        }
        if matches!(
            event.op,
            Op::IfStart
                | Op::Otherwise
                | Op::LoopTest
                | Op::RepeatStart
                | Op::EachStart(..)
                | Op::EachMutableStart(..)
                | Op::SumStart(..)
                | Op::CollectStart(..)
                | Op::CountStart(..)
                | Op::MatchStart(..)
                | Op::MatchElse(_)
        ) {
            scopes.push(Scope::default());
        }
        if let Some(index) = editor.as_deref_mut() {
            match &event.op {
                Op::Bind(span) | Op::MatchStart(_, span) | Op::MatchElse(Some(span)) => {
                    index.symbol(*span, SymbolKind::Variable)
                }
                Op::EachStart(span, secondary)
                | Op::EachMutableStart(span, secondary)
                | Op::SumStart(span, secondary)
                | Op::CountStart(span, secondary)
                | Op::CollectStart(span, secondary, _) => {
                    index.symbol(*span, SymbolKind::Variable);
                    if let Some(secondary) = secondary {
                        index.symbol(*secondary, SymbolKind::Variable);
                    }
                }
                _ => {}
            }
        }
        let op = match event.op {
            Op::ContextRead(reference) => {
                let binding = contextual_binding(&scopes, reference, event.origin.span)?;
                if let Some(index) = editor.as_deref_mut() {
                    index.local(event.origin.span, binding.span, TokenKind::Variable);
                }
                event.origin.related = Some(binding.span);
                Op::Read(binding.id)
            }
            Op::Read(s)
            | Op::Update(s)
            | Op::Input(s)
            | Op::ReadField(s, _)
            | Op::WriteField(s, _) => {
                let name = &bytes[s.start..s.end];
                let (id, declaration) = scopes
                    .iter()
                    .rev()
                    .find_map(|scope| scope.names.get(name))
                    .ok_or_else(|| {
                        if let Some(&declaration) = expired.get(name) {
                            return Diagnostic::new(
                                "G001",
                                "resolution",
                                s,
                                "binding is outside its lexical scope",
                            )
                            .related(declaration, "out-of-scope declaration");
                        }
                        Diagnostic::new(
                            "G001",
                            "resolution",
                            s,
                            "no earlier binding for this identifier",
                        )
                    })?;
                if let Some(index) = editor.as_deref_mut() {
                    index.local(s, *declaration, TokenKind::Variable);
                }
                match event.op {
                    Op::Input(_) => Op::Input(*id),
                    Op::Update(_) => Op::Update(*id),
                    Op::ReadField(_, field) => Op::ReadField(*id, field),
                    Op::WriteField(_, field) => Op::WriteField(*id, field),
                    _ => Op::Read(*id),
                }
            }
            Op::NewRecord(span, arity) => {
                let name = &bytes[span.start..span.end];
                let (id, declaration) = local.records.get(name).ok_or_else(|| {
                    Diagnostic::new("G001", "resolution", span, "unknown record type")
                })?;
                if let Some(index) = editor.as_deref_mut() {
                    index.local(span, *declaration, TokenKind::Type);
                }
                Op::NewRecord(*id, arity)
            }
            Op::Bind(s) => Op::Bind(bind_local(
                bytes,
                &mut scopes,
                &mut next_id,
                s,
                &local.aliases,
            )?),
            Op::BindScalar(span) => {
                // The initializer has already been resolved against the preceding context.
                let id = next_id;
                next_id += 1;
                scopes.last_mut().unwrap().result = Some(ContextBinding { id, span });
                Op::BindScalar(id)
            }
            Op::EachStart(s, index)
            | Op::EachMutableStart(s, index)
            | Op::SumStart(s, index)
            | Op::CollectStart(s, index, _)
            | Op::CountStart(s, index) => {
                let element = bind_local(bytes, &mut scopes, &mut next_id, s, &local.aliases)?;
                let index = index
                    .map(|span| {
                        bind_local(bytes, &mut scopes, &mut next_id, span, &local.aliases)
                            .map(|id| ContextBinding { id, span })
                    })
                    .transpose()?;
                scopes.last_mut().unwrap().traversal = Some(TraversalContext {
                    element: ContextBinding {
                        id: element,
                        span: s,
                    },
                    index,
                });
                let index = index.map(|binding| binding.id);
                match event.op {
                    Op::EachStart(..) => Op::EachStart(element, index),
                    Op::EachMutableStart(..) => Op::EachMutableStart(element, index),
                    Op::SumStart(..) => Op::SumStart(element, index),
                    Op::CollectStart(..) => Op::CollectStart(element, index, None),
                    Op::CountStart(..) => Op::CountStart(element, index),
                    _ => unreachable!(),
                }
            }
            Op::MatchStart(kind, span) => Op::MatchStart(
                kind,
                bind_local(bytes, &mut scopes, &mut next_id, span, &local.aliases)?,
            ),
            Op::MatchElse(span) => Op::MatchElse(
                span.map(|s| bind_local(bytes, &mut scopes, &mut next_id, s, &local.aliases))
                    .transpose()?,
            ),
            Op::MatchEnd => Op::MatchEnd,
            Op::TagSome(kind) => Op::TagSome(kind),
            Op::TagNone(payload) => Op::TagNone(payload),
            Op::TagError(payload) => Op::TagError(payload),
            Op::TagNoneText => Op::TagNoneText,
            Op::TagErrorText => Op::TagErrorText,
            Op::NewText(id) => Op::NewText(literal(id)),
            Op::ArrayStart(n, ty) => Op::ArrayStart(n, ty),
            Op::ArrayElement(i) => Op::ArrayElement(i),
            Op::ArrayEnd => Op::ArrayEnd,
            Op::Index => Op::Index,
            Op::IndexCheck => Op::IndexCheck,
            Op::IndexWrite => Op::IndexWrite,
            Op::Move(_)
            | Op::Inspect(_)
            | Op::Loan(_)
            | Op::TraversalLoan(_)
            | Op::MutableTraversalLoan(_)
            | Op::ExclusiveLoan(_)
            | Op::ReserveArray(_)
            | Op::ReadElement(_)
            | Op::WriteElement(_)
            | Op::InputElement(_) => {
                unreachable!("only typed IR has ownership accesses")
            }
            Op::Display => Op::Display,
            Op::DisplayText(id) => Op::DisplayText(literal(id)),
            Op::DisplayPart => Op::DisplayPart,
            Op::DisplayTextPart(id) => Op::DisplayTextPart(literal(id)),
            Op::ReadLine(kind) => Op::ReadLine(kind),
            Op::ReadRequired(kind) => Op::ReadRequired(kind),
            Op::ReadBytes(span) | Op::WriteBytes(span) => {
                let expected = if matches!(event.op, Op::ReadBytes(_)) {
                    FileMode::Input
                } else {
                    FileMode::Output
                };
                let &(id, mode, declaration) = local
                    .file_capabilities
                    .get(&bytes[span.start..span.end])
                    .ok_or_else(|| {
                        Diagnostic::new(
                            "H002",
                            "resolution",
                            span,
                            "no file capability with this name is declared in this module",
                        )
                    })?;
                if mode != expected {
                    return Err(Diagnostic::new(
                        "H002",
                        "resolution",
                        span,
                        match expected {
                            FileMode::Input => "Read bytes requires an input file capability",
                            FileMode::Output => "Write bytes requires an output file capability",
                        },
                    )
                    .related(declaration, "file capability declaration")
                    .into());
                }
                if let Some(index) = editor.as_deref_mut() {
                    index.local(span, declaration, TokenKind::Variable);
                }
                match expected {
                    FileMode::Input => Op::ReadBytes(id),
                    FileMode::Output => Op::WriteBytes(id),
                }
            }
            Op::Assert => Op::Assert,
            Op::Bool(b) => Op::Bool(b),
            Op::Int(s) => Op::Int(s),
            Op::Add => Op::Add,
            Op::Sub => Op::Sub,
            Op::Mul => Op::Mul,
            Op::Rem => Op::Rem,
            Op::Neg => Op::Neg,
            Op::Lt => Op::Lt,
            Op::Le => Op::Le,
            Op::Ge => Op::Ge,
            Op::Ne => Op::Ne,
            Op::Not => Op::Not,
            Op::Div => Op::Div,
            Op::Gt => Op::Gt,
            Op::Eq => Op::Eq,
            Op::Branch => Op::Branch,
            Op::Else => Op::Else,
            Op::Join => Op::Join,
            Op::IfStart => Op::IfStart,
            Op::Otherwise => Op::Otherwise,
            Op::EndIf => Op::EndIf,
            Op::LoopHead => Op::LoopHead,
            Op::LoopTest => Op::LoopTest,
            Op::EndLoop => Op::EndLoop,
            Op::RepeatStart => Op::RepeatStart,
            Op::RepeatEnd => Op::RepeatEnd,
            Op::EachEnd => Op::EachEnd,
            Op::ExitLoop(target) => Op::ExitLoop(target),
            Op::ContinueLoop(target) => Op::ContinueLoop(target),
            Op::SumFilter => Op::SumFilter,
            Op::SumEnd => Op::SumEnd,
            Op::CollectFilter => Op::CollectFilter,
            Op::CollectEnd => Op::CollectEnd,
            Op::CountEnd => Op::CountEnd,
            Op::Call(callee, n) => resolve_call(
                bytes,
                callee,
                n,
                module,
                namespaces,
                event.origin.span,
                editor.as_deref_mut(),
            )?,
            Op::Intrinsic(intrinsic, n) => {
                let name: &[u8] = match intrinsic {
                    Intrinsic::IsPalindrome => b"isPalindrome",
                    Intrinsic::TextIndexOf => b"textIndexOf",
                    _ => unreachable!("only English Text forms select intrinsics in the parser"),
                };
                // Keep the named-call shadowing rule and preserve equivalence for every admitted phrase.
                if let Some(&(_, declaration)) = local.functions.get(name) {
                    return Err(Diagnostic::new(
                        "G009",
                        "resolution",
                        event.origin.span,
                        "English Text expression conflicts with a local function of the corresponding name",
                    )
                    .related(declaration, "local function declaration")
                    .into());
                }
                Op::Intrinsic(intrinsic, n)
            }
            Op::Return => Op::Return,
            Op::Yield => Op::Yield,
        };
        ops.push(Located {
            op,
            origin: event.origin,
        });
    }
    Ok(ops)
}

pub(crate) fn resolve_call(
    bytes: &[u8],
    callee: Callee,
    count: usize,
    module: usize,
    namespaces: &[Namespace<'_>],
    origin: Span,
    editor: Option<&mut SourceIndex>,
) -> std::result::Result<Op<usize, Span>, ResolutionError> {
    // Lowered vocabulary calls carry their template header callee span but
    // their occurrence is the phrase. The parser records the phrase separately.
    let editor = editor.filter(|_| origin == callee.name);
    let local = &namespaces[module];
    let name = &bytes[callee.name.start..callee.name.end];
    if let Some(alias) = callee.alias {
        let alias_span = if origin == callee.name { alias } else { origin };
        let &(target, import_alias) = local
            .aliases
            .get(&bytes[alias.start..alias.end])
            .ok_or_else(|| {
                Diagnostic::new("G001", "resolution", alias_span, "unknown module alias")
            })?;
        let imported = &namespaces[target];
        let &(id, declaration) = imported.functions.get(name).ok_or_else(|| {
            Diagnostic::new(
                "G001",
                "resolution",
                origin,
                "unknown function in imported module",
            )
        })?;
        if !imported.exported[id] {
            return Err(ResolutionError::Private {
                call: origin,
                module: target,
                declaration,
            });
        }
        if let Some(index) = editor {
            index.local(alias, import_alias, TokenKind::Namespace);
            index.reference(callee.name, target, declaration, TokenKind::Function);
        }
        Ok(Op::Call(imported.function_base + id, count))
    } else if let Some(&(id, declaration)) = local.functions.get(name) {
        if let Some(index) = editor {
            index.local(callee.name, declaration, TokenKind::Function);
        }
        Ok(Op::Call(local.function_base + id, count))
    } else if let Some(intrinsic) = Intrinsic::named(name) {
        Ok(Op::Intrinsic(intrinsic, count))
    } else {
        Err(Diagnostic::new("G001", "resolution", origin, "unknown function").into())
    }
}

fn contextual_binding(
    scopes: &[Scope<'_>],
    reference: ContextRef,
    span: Span,
) -> Result<ContextBinding> {
    let nearest_traversal = || {
        scopes
            .iter()
            .rev()
            .find_map(|scope| scope.traversal.as_ref())
            .ok_or_else(|| {
                Diagnostic::new(
                    "G001",
                    "resolution",
                    span,
                    "this reference requires an enclosing traversal",
                )
            })
    };
    match reference {
        ContextRef::Result => scopes
            .iter()
            .rev()
            .find_map(|scope| scope.result)
            .ok_or_else(|| {
                let suffix = Span::new(span.end - b"result".len(), span.end);
                Diagnostic::new(
                    "G006",
                    "resolution",
                    suffix,
                    "the result requires a visible preceding Compute",
                )
            }),
        ContextRef::Element => Ok(nearest_traversal()?.element),
        ContextRef::Index => {
            let traversal = nearest_traversal()?;
            traversal.index.ok_or_else(|| {
                Diagnostic::new(
                    "G001",
                    "resolution",
                    span,
                    "the current index requires an explicit index binding in the innermost traversal",
                )
                .related(traversal.element.span, "innermost traversal element binding")
            })
        }
    }
}

fn bind_local<'a>(
    bytes: &'a [u8],
    scopes: &mut [Scope<'a>],
    next: &mut usize,
    span: Span,
    aliases: &Names<'_>,
) -> Result<usize> {
    check_alias(bytes, aliases, span)?;
    let key = &bytes[span.start..span.end];
    if let Some((_, first)) = scopes.iter().rev().find_map(|scope| scope.names.get(key)) {
        let message = if scopes.last().unwrap().names.contains_key(key) {
            "duplicate binding"
        } else {
            "declaration would shadow a visible binding"
        };
        return Err(Diagnostic::new("G009", "resolution", span, message)
            .related(*first, "first declaration"));
    }
    let id = *next;
    *next += 1;
    scopes.last_mut().unwrap().names.insert(key, (id, span));
    Ok(id)
}
