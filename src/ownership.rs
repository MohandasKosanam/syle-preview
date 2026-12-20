//! Availability on normal and loop continuations. Returns terminate; faults drain live owners.
//! Run after structural/type checking, including when validating a constructed Program.
use crate::{
    ir::{Access, Instruction, LoanEnd, Op, Origin, Signature, Ty},
    source::{Diagnostic, Result, Span},
};
use std::collections::BTreeMap;

#[derive(Clone, Copy)]
enum State {
    Live,
    Moved(Span),
    Maybe(Span),
}
impl State {
    fn merge(self, other: Self) -> Self {
        use State::*;
        match (self, other) {
            (Live, Live) => Live,
            (Moved(s), Moved(_)) => Moved(s),
            (Maybe(s), _) | (_, Maybe(s)) | (Moved(s), Live) | (Live, Moved(s)) => Maybe(s),
        }
    }
}
type States = BTreeMap<usize, State>;
struct Fork {
    entry: States,
    entry_falls_through: bool,
    first: Option<(States, bool)>,
}
struct Loop {
    entry: States,
    entry_falls_through: bool,
    fork_depth: usize,
    exit: Option<States>,
    start: Span,
}
struct Active {
    binding: usize,
    end: usize,
    access: Access,
    start: Span,
}

pub(crate) fn check(
    code: &[Instruction],
    origins: &[Origin],
    signature: Option<&Signature>,
    loans: &BTreeMap<usize, LoanEnd>,
    source: Option<(&[u8], &[Span])>,
) -> Result<()> {
    let mut live = States::new();
    if let Some(signature) = signature {
        for (id, parameter) in signature.parameters.iter().enumerate() {
            if parameter.owned() {
                live.insert(id, State::Live);
            }
        }
    }
    let parameter = |id: usize| signature.and_then(|s| s.parameters.get(id)).copied();
    let is_borrowed = |id: usize| parameter(id).is_some_and(|p| p.borrowed());
    // Each entry holds the binding and instruction that ends access to it.
    // Nested calls and index computations complete in stack order.
    let mut active = Vec::<Active>::new();
    let mut forks = Vec::<Fork>::new();
    let mut loops = Vec::<Loop>::new();
    let mut depth = 0;
    // Track fallthrough relative to the innermost arm or loop. Even in a
    // diagnostic-only suffix, check each nested region from its own entry.
    let mut falls_through = true;
    let spelling = |span: Span| {
        source
            .and_then(|(bytes, _)| bytes.get(span.start..span.end))
            .and_then(|bytes| std::str::from_utf8(bytes).ok())
            .unwrap_or("value")
    };

    for (at, instruction) in code.iter().enumerate() {
        let span = origins[at].span;
        let invalid = |message: &str| Diagnostic::new("G015", "ownership", span, message);
        let conflict = |message: String| Diagnostic::new("G017", "borrowing", span, message);
        let denied = |id: usize, help: &str| {
            let name = spelling(span);
            let mut error = conflict(format!("{name} is borrowed. {help}"));
            if let Some((_, parameters)) = source
                && let Some(parameter_span) = parameters.get(id)
            {
                let label = if parameter(id).is_some_and(|p| p.exclusive()) {
                    "exclusive parameter declared here"
                } else {
                    "read-only parameter declared here"
                };
                error = error.related(*parameter_span, label);
            }
            error
        };
        let is_text = instruction.ty == Some(Ty::Text);
        let is_owner_type = instruction.ty.is_some_and(Ty::owned);

        let loan_end = loans.get(&at).copied();
        let access = match instruction.op {
            Op::Loan(_) => Some(Access::Shared),
            Op::TraversalLoan(_) => Some(Access::Traversal),
            Op::MutableTraversalLoan(_) => Some(Access::MutableTraversal),
            Op::ExclusiveLoan(_) => Some(Access::Exclusive),
            Op::ReserveArray(_) => Some(Access::IndexedWrite),
            _ => None,
        };
        if loan_end.map(|loan| loan.access) != access {
            return Err(conflict(if is_text {
                "borrow Text requires an available named Text binding or borrowed parameter. Bind a temporary to a name first".into()
            } else {
                "array access requires an available named binding. Bind a temporary to a name first"
                    .into()
            }));
        }

        if let Op::Move(id) | Op::Update(id) = instruction.op {
            let name = spelling(span);
            if is_borrowed(id) {
                let help = if parameter(id).is_some_and(|p| p.ty() == Ty::Text) {
                    "It can only be displayed or passed to another borrow Text parameter"
                } else if parameter(id).is_some_and(|p| p.exclusive()) {
                    "An exclusive borrower cannot move or replace the array"
                } else {
                    "A read-only borrower cannot move or replace the array"
                };
                return Err(denied(id, help));
            }
            if let Some(loan) = active.iter().rev().find(|loan| loan.binding == id) {
                return Err(conflict(format!(
                    "{name} still has an active loan or indexed update. Complete that access first"
                ))
                .related(loan.start, "loan begins here"));
            }
        }

        match instruction.op {
            Op::Read(_) if is_owner_type => return Err(invalid("owned values cannot be copied")),
            Op::Loan(id)
            | Op::TraversalLoan(id)
            | Op::MutableTraversalLoan(id)
            | Op::ExclusiveLoan(id)
            | Op::ReserveArray(id) => {
                let loan = loan_end.expect("typed access has a completing operation");
                let end_op = code.get(loan.end).map(|i| i.op);
                let valid = match loan.access {
                    Access::Shared => {
                        matches!(
                            end_op,
                            Some(Op::Call(..) | Op::Intrinsic(..) | Op::Index | Op::WriteBytes(_))
                        )
                    }
                    Access::Traversal => {
                        matches!(instruction.ty, Some(Ty::Array(_)))
                            && matches!(
                                end_op,
                                Some(Op::EachEnd | Op::SumEnd | Op::CollectEnd | Op::CountEnd)
                            )
                    }
                    Access::MutableTraversal => {
                        matches!(instruction.ty, Some(Ty::Array(_)))
                            && matches!(
                                code.get(at + 1).map(|i| i.op),
                                Some(Op::EachMutableStart(..))
                            )
                            && end_op == Some(Op::EachEnd)
                    }
                    Access::Exclusive => {
                        matches!(instruction.ty, Some(Ty::Array(_)))
                            && matches!(end_op, Some(Op::Call(..)))
                    }
                    Access::IndexedWrite => {
                        matches!(instruction.ty, Some(Ty::Array(_)))
                            && end_op == Some(Op::IndexWrite)
                    }
                };
                if !is_owner_type || loan.end <= at || !valid {
                    return Err(conflict("invalid loan producer or access boundary".into()));
                }
                if !loan.access.shared()
                    && parameter(id).is_some_and(|p| p.borrowed() && !p.exclusive())
                {
                    return Err(denied(
                        id,
                        "Read-only access cannot authorize mutation or an exclusive loan",
                    ));
                }
                // A callee's exclusive parameter denotes its unique incoming
                // permission. Reborrows of that slot follow the same local
                // conflict rules as loans issued by the original owner.
                if let Some(earlier) = active.iter().rev().find(|earlier| {
                    earlier.binding == id
                        && (!loan.access.shared()
                            || matches!(
                                earlier.access,
                                Access::Exclusive | Access::MutableTraversal
                            ))
                }) {
                    let name = spelling(span);
                    return Err(conflict(format!(
                        "{name} has a conflicting active access. Complete that access before borrowing again"
                    )).related(earlier.start, "earlier access begins here"));
                }
                if !is_borrowed(id) {
                    let state = live
                        .get(&id)
                        .ok_or_else(|| conflict("no local resource owner".into()))?;
                    if let State::Moved(previous) | State::Maybe(previous) = *state {
                        let name = spelling(span);
                        let reason = if matches!(state, State::Maybe(_)) {
                            "may already have moved on another path"
                        } else {
                            "has already moved"
                        };
                        return Err(conflict(format!(
                            "{name} {reason}. Use Set to initialize it before borrowing"
                        ))
                        .related(previous, "earlier ownership transfer"));
                    }
                }
                active.push(Active {
                    binding: id,
                    end: loan.end,
                    access: loan.access,
                    start: span,
                });
            }
            Op::Move(id) | Op::Inspect(id) => {
                let display = code
                    .get(at + 1)
                    .is_some_and(|next| next.op.displays_value());
                if !is_owner_type
                    || display != matches!(instruction.op, Op::Inspect(_))
                    || display && !is_text
                {
                    return Err(invalid("invalid owned access or escaping Display access"));
                }
                if !is_borrowed(id) {
                    let state = live
                        .get_mut(&id)
                        .ok_or_else(|| invalid("no local resource owner"))?;
                    if let State::Moved(previous) | State::Maybe(previous) = *state {
                        let name = spelling(span);
                        let reason = if matches!(state, State::Maybe(_)) {
                            "may already have moved on another path"
                        } else {
                            "has already moved"
                        };
                        return Err(invalid(&format!(
                            "{name} {reason}. Use Set to initialize it before reading it again"
                        ))
                        .related(previous, "earlier ownership transfer"));
                    }
                    if matches!(instruction.op, Op::Move(_)) {
                        *state = State::Moved(span);
                    }
                }
            }
            Op::Bind(id) | Op::Update(id) if code[at - 1].ty.is_some_and(Ty::owned) => {
                live.insert(id, State::Live);
            }
            Op::Return => falls_through = false,
            Op::ExitLoop(_) | Op::ContinueLoop(_) => {
                if let Some(loan) = active.iter().find(|loan| {
                    !matches!(loan.access, Access::Traversal | Access::MutableTraversal)
                }) {
                    let error = conflict("loop transfer interrupts a prepared access".into());
                    return Err(error.related(loan.start, "access begins here"));
                }
                // The typed tape proves the target is the nearest statement loop.
                // The lexical traversal stack stays intact for subsequent tape validation.
                let frame = loops.last_mut().unwrap();
                // Validate the loop from its own entry, even inside a dead suffix.
                // An enclosing dead path still supplies no reachable continuation.
                if falls_through
                    && forks[frame.fork_depth..]
                        .iter()
                        .all(|fork| fork.entry_falls_through)
                {
                    if matches!(instruction.op, Op::ContinueLoop(_)) {
                        check_repeat(frame, &live, span, spelling, false)?;
                    } else {
                        // The false While guard already seeded its ordinary exit.
                        // Repeat and Each can skip their bodies, and the repetition
                        // invariant bounds all ordinary completions by the entry state.
                        let exit = frame.exit.get_or_insert_with(|| frame.entry.clone());
                        for (&id, state) in exit {
                            *state = state.merge(live[&id]);
                        }
                    }
                }
                falls_through = false;
            }
            Op::IfStart | Op::Branch | Op::MatchStart(..) => {
                if instruction.op == Op::IfStart {
                    depth += 1
                }
                forks.push(Fork {
                    entry: live.clone(),
                    entry_falls_through: std::mem::replace(&mut falls_through, true),
                    first: None,
                });
                if let Op::MatchStart(_, binder) = instruction.op
                    && is_owner_type
                {
                    live.insert(binder, State::Live);
                }
            }
            Op::Otherwise | Op::Else | Op::MatchElse(_) => {
                let fork = forks.last_mut().unwrap();
                fork.first = Some((
                    std::mem::replace(&mut live, fork.entry.clone()),
                    std::mem::replace(&mut falls_through, true),
                ));
            }
            Op::EndIf | Op::Join | Op::MatchEnd => {
                if instruction.op == Op::EndIf {
                    depth -= 1
                }
                let fork = forks.pop().unwrap();
                let (first, first_falls_through) = fork.first.unwrap();
                live = fork
                    .entry
                    .keys()
                    .map(|&id| {
                        let state = match (first_falls_through, falls_through) {
                            (true, false) => first[&id],
                            (false, true) => live[&id],
                            // If both terminate, keep a state for checking the dead suffix.
                            _ => first[&id].merge(live[&id]),
                        };
                        (id, state)
                    })
                    .collect();
                falls_through = fork.entry_falls_through && (first_falls_through || falls_through);
            }
            Op::LoopHead
            | Op::RepeatStart
            | Op::EachStart(..)
            | Op::EachMutableStart(..)
            | Op::SumStart(..)
            | Op::CollectStart(..)
            | Op::CountStart(..) => {
                if matches!(
                    instruction.op,
                    Op::LoopHead | Op::RepeatStart | Op::EachStart(..) | Op::EachMutableStart(..)
                ) {
                    depth += 1;
                }
                loops.push(Loop {
                    entry: live.clone(),
                    entry_falls_through: std::mem::replace(&mut falls_through, true),
                    fork_depth: forks.len(),
                    exit: None,
                    start: span,
                });
            }
            Op::LoopTest => loops.last_mut().unwrap().exit = Some(live.clone()),
            Op::EndLoop
            | Op::RepeatEnd
            | Op::EachEnd
            | Op::SumFilter
            | Op::SumEnd
            | Op::CollectFilter
            | Op::CollectEnd
            | Op::CountEnd => {
                let filter = matches!(instruction.op, Op::SumFilter | Op::CollectFilter);
                let aggregation =
                    !matches!(instruction.op, Op::EndLoop | Op::RepeatEnd | Op::EachEnd);
                let frame = loops.last().unwrap();
                // A false filter repeats without running the projection.
                if falls_through {
                    check_repeat(frame, &live, span, spelling, aggregation)?;
                }
                if !filter {
                    if !aggregation {
                        depth -= 1;
                    }
                    let frame = loops.pop().unwrap();
                    // While exits after its false guard. Repeat and traversal can skip the body.
                    falls_through = frame.entry_falls_through;
                    live = frame.exit.unwrap_or(frame.entry);
                }
            }
            _ => {}
        }

        // Successful calls and indexed operations complete their access.
        // Fault edges instead expire all prepared loans before owner cleanup.
        while active.last().is_some_and(|loan| loan.end == at) {
            active.pop();
        }
        if depth > 48 {
            return Err(invalid("excessive lexical scope depth"));
        }
    }
    if !active.is_empty() {
        return Err(Diagnostic::new(
            "G017",
            "borrowing",
            Span::default(),
            "unterminated loan",
        ));
    }
    Ok(())
}

fn check_repeat<'a>(
    frame: &Loop,
    live: &States,
    span: Span,
    spelling: impl Fn(Span) -> &'a str,
    sum: bool,
) -> Result<()> {
    for (&id, &before) in &frame.entry {
        match (before, live[&id]) {
            (State::Live, State::Moved(s) | State::Maybe(s)) => {
                let name = spelling(s);
                let advice = if sum {
                    "Use a shared loan or create a fresh value for each contribution"
                } else {
                    "Restore it with Set before repeating the loop"
                };
                let message = format!("{name} may be unavailable on the next iteration. {advice}");
                return Err(Diagnostic::new("G016", "ownership", s, message)
                    .related(frame.start, "loop repeats here"));
            }
            (State::Moved(s), State::Live | State::Maybe(_)) => {
                let name = spelling(s);
                let message = format!(
                    "{name} was moved before the loop. Its availability must match at entry and repetition"
                );
                return Err(Diagnostic::new("G016", "ownership", span, message)
                    .related(s, "earlier ownership transfer"));
            }
            _ => {}
        }
    }
    Ok(())
}
