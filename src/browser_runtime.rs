//! Shared canonical IR execution for the browser and the native test oracle.
use crate::ir::{Element, Instruction, Intrinsic, Op, Profile, Program, ReadKind, TagKind, Ty};
use std::collections::BTreeMap;

const MAX_BROWSER_FUEL: usize = 100_000;
const MAX_BROWSER_OUTPUT: usize = 64 * 1024;
const MAX_BROWSER_INPUT: usize = 64 * 1024;
const MAX_BROWSER_TAPE: usize = 64 * 1024;
const MAX_BROWSER_TAGS: usize = 4096;
const BYTES_PER_FUEL_UNIT: usize = 64;
// Counts value slots across the entry and all live invocations. One slot is
// an i128 regardless of the source type.
const MAX_BROWSER_FRAME_SLOTS: usize = 16 * 1024;

#[derive(Debug)]
struct Limit;

struct Budget {
    remaining: usize,
    browser: bool,
    frame_slots: usize,
}

impl Budget {
    fn charge(&mut self, units: usize) -> Result<(), Limit> {
        self.remaining = self.remaining.checked_sub(units).ok_or(Limit)?;
        Ok(())
    }

    fn work(&mut self, units: usize) -> Result<(), Limit> {
        if self.browser {
            self.charge(units)?;
        }
        Ok(())
    }

    fn bytes(&mut self, bytes: usize) -> Result<(), Limit> {
        // Bulk work uses fixed-size units so accounting depends on program
        // data and does not depend on host timing or allocator behavior.
        self.work(bytes.div_ceil(BYTES_PER_FUEL_UNIT))
    }

    fn allocate(&mut self, heap: &resources::Resources, bytes: usize) -> Result<(), Limit> {
        if !heap.can_allocate(bytes) {
            return Err(Limit);
        }
        self.bytes(bytes)
    }

    fn array(&mut self, heap: &resources::Resources, count: usize) -> Result<(), Limit> {
        self.allocate(heap, count * size_of::<i128>())?;
        self.work(count)
    }

    fn enter_frame(&mut self, slots: usize) -> Result<(), Limit> {
        if self.browser {
            if slots > MAX_BROWSER_FRAME_SLOTS - self.frame_slots {
                return Err(Limit);
            }
            self.work(slots)?;
            self.frame_slots += slots;
        }
        Ok(())
    }

    fn leave_frame(&mut self, slots: usize) {
        if self.browser {
            self.frame_slots -= slots;
        }
    }

    fn close_scope(&mut self, heap: &mut resources::Resources) -> Result<(), Limit> {
        if self.browser {
            self.work(heap.scope_cleanup_work())?;
        }
        heap.close();
        Ok(())
    }
}

enum Stop {
    Yield(i128),
    Fault(&'static str),
}

pub struct Execution {
    pub stdout: Vec<u8>,
    pub fault: Option<String>,
    pub limited: bool,
}

pub(crate) fn execute(program: &Program, input: &[u8]) -> Execution {
    let mut result = Execution {
        stdout: Vec::new(),
        fault: None,
        limited: false,
    };
    let tape_size = program.instructions().len()
        + program
            .functions()
            .iter()
            .map(|f| f.code.len())
            .sum::<usize>();
    if input.len() > MAX_BROWSER_INPUT || tape_size > MAX_BROWSER_TAPE {
        result.limited = true;
        return result;
    }
    let mut console = ConsoleInput {
        unread: input,
        fault_after: None,
    };
    let mut budget = Budget {
        remaining: MAX_BROWSER_FUEL,
        browser: true,
        frame_slots: 0,
    };
    let outcome = interpret(
        &mut resources::Resources::for_browser(),
        program,
        &mut console,
        &mut result.stdout,
        &mut ByteFiles::new(),
        &mut budget,
    );
    match outcome {
        Ok(Stop::Yield(value)) => {
            result.limited =
                append_output(&mut result.stdout, &value.to_string(), true, &mut budget).is_err();
        }
        Ok(Stop::Fault(code)) => result.fault = Some(code.into()),
        Err(Limit) => result.limited = true,
    }
    result
}

fn append_output(
    output: &mut Vec<u8>,
    text: &str,
    newline: bool,
    budget: &mut Budget,
) -> Result<(), Limit> {
    let bytes = text.len() + usize::from(newline);
    if budget.browser && bytes > MAX_BROWSER_OUTPUT - output.len() {
        return Err(Limit);
    }
    budget.bytes(bytes)?;
    output.extend_from_slice(text.as_bytes());
    if newline {
        output.push(b'\n');
    }
    Ok(())
}

#[derive(Clone, Copy)]
enum TaggedValue {
    Present(i128),
    Absent,
    Success(i128),
    Failure(i128),
}

#[derive(Clone, Copy)]
struct Tagged {
    value: TaggedValue,
    owned: bool,
}

fn push_tag(
    tagged: &mut Vec<Option<Tagged>>,
    value: Tagged,
    budget: &Budget,
) -> Result<i128, Limit> {
    if budget.browser && tagged.len() == MAX_BROWSER_TAGS {
        return Err(Limit);
    }
    tagged.push(Some(value));
    Ok(tagged.len() as i128)
}

fn observe_option_int(
    tagged: &mut Vec<Option<Tagged>>,
    value: Option<i128>,
    budget: &Budget,
) -> Result<i128, Limit> {
    push_tag(
        tagged,
        Tagged {
            value: value.map_or(TaggedValue::Absent, TaggedValue::Present),
            owned: false,
        },
        budget,
    )
}

fn resource(ty: Ty, value: i128, tagged: &[Option<Tagged>]) -> i128 {
    if value != 0 && matches!(ty, Ty::OwnedTagged(_)) {
        let wrapper = tagged[value as usize - 1].unwrap();
        assert!(wrapper.owned);
        match wrapper.value {
            TaggedValue::Present(payload) | TaggedValue::Success(payload) => payload,
            TaggedValue::Absent | TaggedValue::Failure(_) => 0,
        }
    } else {
        value
    }
}

enum TraversalResult {
    Each,
    MutableEach,
    Sum(i128),
    Collect(i128),
    Count(i128),
}
impl TraversalResult {
    fn publish(self, heap: &mut resources::Resources, values: &mut Vec<i128>) {
        if let Self::Collect(array) = self {
            heap.seal(array);
        }
        heap.end_call(1);
        match self {
            Self::Each | Self::MutableEach => {}
            Self::Sum(value) | Self::Collect(value) | Self::Count(value) => values.push(value),
        }
    }
}

struct Traversal {
    array: i128,
    length: usize,
    index: usize,
    binder: usize,
    visible_index: Option<usize>,
    body: usize,
    end: usize,
    result: TraversalResult,
    included: bool,
}

impl Traversal {
    fn bind(&self, heap: &mut resources::Resources, bindings: &mut [i128]) {
        if matches!(
            self.result,
            TraversalResult::Each | TraversalResult::MutableEach
        ) {
            heap.open();
        }
        if matches!(self.result, TraversalResult::MutableEach) {
            heap.element_loan(self.array, self.index);
        } else {
            bindings[self.binder] = heap.element(self.array, self.index);
        }
        if let Some(id) = self.visible_index {
            bindings[id] = self.index as i128;
        }
    }

    fn end_element(&self, heap: &mut resources::Resources) {
        if matches!(self.result, TraversalResult::MutableEach) {
            heap.end_call(1);
        }
    }
}

fn mutable_place(traversals: &[Traversal], binder: usize) -> (i128, usize) {
    let traversal = traversals
        .iter()
        .rev()
        .find(|item| item.binder == binder && matches!(item.result, TraversalResult::MutableEach))
        .expect("element operation requires a live place in the current invocation");
    (traversal.array, traversal.index)
}

struct Tape<'a> {
    code: &'a [Instruction],
    jumps: Vec<usize>,
    transfer_scopes: Vec<usize>,
    binders: usize,
}

struct ConsoleInput<'a> {
    unread: &'a [u8],
    fault_after: Option<usize>,
}

impl<'a> ConsoleInput<'a> {
    fn record(&mut self, budget: &mut Budget) -> Result<Result<Option<&'a [u8]>, ()>, Limit> {
        let bytes = self.unread;
        let inspected = &bytes[..self.fault_after.unwrap_or(bytes.len()).min(bytes.len())];
        // Reserve work for the scanner, UTF-8 validation and numeric parsing
        // by stopping at the longest prefix the remaining fuel can cover.
        let scan_limit = if budget.browser {
            inspected
                .len()
                .min(budget.remaining * BYTES_PER_FUEL_UNIT / 3)
        } else {
            inspected.len()
        };
        if let Some(lf) = inspected[..scan_limit]
            .iter()
            .position(|&byte| byte == b'\n')
        {
            budget.bytes(3 * (lf + 1))?;
            self.unread = &bytes[lf + 1..];
            if let Some(remaining) = &mut self.fault_after {
                *remaining -= lf + 1;
            }
            return Ok(Ok(Some(
                bytes[..lf].strip_suffix(b"\r").unwrap_or(&bytes[..lf]),
            )));
        }
        if scan_limit < inspected.len() {
            return Err(Limit);
        }
        budget.bytes(3 * inspected.len())?;
        if self.fault_after.is_some_and(|offset| offset <= bytes.len()) {
            self.unread = &bytes[inspected.len()..];
            self.fault_after = Some(0);
            return Ok(Err(()));
        }
        self.unread = &[];
        Ok(Ok((!bytes.is_empty()).then_some(bytes)))
    }
}

fn input_integer(line: &[u8], profile: Profile) -> Option<i64> {
    if line.len() > 4096 {
        return None;
    }
    let word = std::str::from_utf8(line).ok()?.trim_matches([' ', '\t']);
    word.parse::<i64>().ok().filter(|v| profile.fits(*v))
}

enum TypedInput<'a> {
    Int(i64),
    Bool(bool),
    Text(&'a str),
}

enum InputError {
    InvalidValue = 1,
    Missing = 2,
    Range = 3,
    Oversized = 4,
    InvalidUtf8 = 5,
}

fn input_typed(
    record: Option<&[u8]>,
    kind: ReadKind,
    profile: Profile,
) -> Result<TypedInput<'_>, InputError> {
    let line = record.ok_or(InputError::Missing)?;
    let limit = match kind {
        ReadKind::Int | ReadKind::Bool => 4096,
        ReadKind::Text => 65_536,
    };
    if line.len() > limit {
        return Err(InputError::Oversized);
    }
    let content = std::str::from_utf8(line).map_err(|_| InputError::InvalidUtf8)?;
    match kind {
        ReadKind::Text => Ok(TypedInput::Text(content)),
        ReadKind::Bool => match content {
            "true" => Ok(TypedInput::Bool(true)),
            "false" => Ok(TypedInput::Bool(false)),
            _ => Err(InputError::InvalidValue),
        },
        ReadKind::Int => {
            let word = content.trim_matches([' ', '\t']);
            let digits = word.strip_prefix(['+', '-']).unwrap_or(word);
            if digits.is_empty() || !digits.bytes().all(|digit| digit.is_ascii_digit()) {
                return Err(InputError::InvalidValue);
            }
            let integer = match profile {
                Profile::P32 => word.parse::<i32>().map(i64::from),
                Profile::P64 => word.parse::<i64>(),
            };
            integer.map(TypedInput::Int).map_err(|_| InputError::Range)
        }
    }
}

#[path = "browser_resources.rs"]
pub(crate) mod resources;

// Each virtual grant starts at the same point as its host equivalent. An output
// vector contains exactly the prefix written by earlier operations in this run.
#[allow(dead_code)] // Some observer consumers only execute console operations.
pub(crate) enum ByteFile {
    Input(Vec<u8>),
    Output(Vec<u8>),
}
pub(crate) type ByteFiles = BTreeMap<String, ByteFile>;

#[allow(dead_code)] // The raw-byte integration suite usually supplies grants.
pub(crate) fn observe_resources(
    program: &Program,
    input: &mut &[u8],
    output: &mut Vec<u8>,
    heap: &mut resources::Resources,
) -> String {
    observe_resources_with_files(program, input, output, heap, &mut ByteFiles::new())
}

#[allow(dead_code)] // Entry to the native semantic oracle.
pub(crate) fn observe_resources_with_files(
    program: &Program,
    input: &mut &[u8],
    output: &mut Vec<u8>,
    heap: &mut resources::Resources,
    files: &mut ByteFiles,
) -> String {
    observe_resources_with_files_bounded(program, input, output, heap, files, 1_000_000)
}

/// Allow bounded compiler-component stress tests to supply a larger test budget.
#[allow(dead_code)] // Entry to the native semantic oracle.
pub(crate) fn observe_resources_with_files_bounded(
    program: &Program,
    input: &mut &[u8],
    output: &mut Vec<u8>,
    heap: &mut resources::Resources,
    files: &mut ByteFiles,
    fuel: usize,
) -> String {
    let mut stdin = ConsoleInput {
        unread: input,
        fault_after: None,
    };
    let result = observe_with_console(program, &mut stdin, output, heap, files, fuel);
    *input = stdin.unread;
    result
}

#[allow(dead_code)] // Only the integrated input profile supplies stream faults.
pub(crate) fn observe_resources_with_input_fault(
    program: &Program,
    input: &[u8],
    fault_after: usize,
    output: &mut Vec<u8>,
    heap: &mut resources::Resources,
) -> String {
    let mut stdin = ConsoleInput {
        unread: input,
        fault_after: Some(fault_after),
    };
    observe_with_console(
        program,
        &mut stdin,
        output,
        heap,
        &mut ByteFiles::new(),
        1_000_000,
    )
}

fn observe_with_console(
    program: &Program,
    input: &mut ConsoleInput<'_>,
    output: &mut Vec<u8>,
    heap: &mut resources::Resources,
    files: &mut ByteFiles,
    fuel: usize,
) -> String {
    assert!(
        program.functions().iter().all(|f| f.external.is_none()),
        "test observer cannot execute programs with external bindings"
    );
    let mut budget = Budget {
        remaining: fuel,
        browser: false,
        frame_slots: 0,
    };
    let stop = interpret(heap, program, input, output, files, &mut budget)
        .expect("test-only semantic observation fuel exhausted");
    heap.finish(matches!(stop, Stop::Fault(_)));
    match stop {
        Stop::Yield(value) => value.to_string(),
        Stop::Fault(code) => code.into(),
    }
}
fn interpret(
    heap: &mut resources::Resources,
    program: &Program,
    input: &mut ConsoleInput<'_>,
    output: &mut Vec<u8>,
    files: &mut ByteFiles,
    budget: &mut Budget,
) -> Result<Stop, Limit> {
    let (lo, hi) = match program.profile() {
        Profile::P32 => (i64::from(i32::MIN), i64::from(i32::MAX)),
        Profile::P64 => (i64::MIN, i64::MAX),
    };
    let mut values: Vec<i128> = Vec::new();
    // Test-only immutable record snapshots use a separate identity space from
    // the heap model. Updating a slot creates a fresh value for that binding.
    let mut records = Vec::<Vec<i128>>::new();
    // Wrapper identities are distinct from heap resources. Copies share
    // immutable scalar snapshots, and consuming a Text wrapper retires it.
    let mut tagged = Vec::<Option<Tagged>>::new();
    let mut match_binders = Vec::new();
    fn tape(code: &[Instruction]) -> Tape<'_> {
        // Match the validated structured tape once. The observer uses integer slots and
        // an instruction pointer, independently of the native backend's SSA variables.
        let mut jumps = vec![0; code.len()];
        let mut transfer_scopes = vec![0; code.len()];
        let mut delimiters = Vec::<usize>::new();
        for (at, ins) in code.iter().enumerate() {
            match ins.op {
                Op::Branch
                | Op::IfStart
                | Op::LoopHead
                | Op::LoopTest
                | Op::RepeatStart
                | Op::EachStart(..)
                | Op::EachMutableStart(..)
                | Op::SumStart(..)
                | Op::CollectStart(..)
                | Op::CountStart(..)
                | Op::MatchStart(..) => delimiters.push(at),
                Op::Else | Op::Otherwise | Op::MatchElse(_) => {
                    jumps[delimiters.pop().unwrap()] = at + 1;
                    delimiters.push(at);
                }
                Op::Join
                | Op::EndIf
                | Op::EachEnd
                | Op::SumEnd
                | Op::CollectEnd
                | Op::CountEnd
                | Op::MatchEnd => jumps[delimiters.pop().unwrap()] = at + 1,
                Op::EndLoop => {
                    jumps[delimiters.pop().unwrap()] = at + 1;
                    let head = delimiters.pop().unwrap();
                    jumps[head] = at + 1;
                    jumps[at] = head + 1;
                }
                Op::RepeatEnd => {
                    let start = delimiters.pop().unwrap();
                    jumps[start] = at + 1;
                    jumps[at] = start + 1;
                }
                Op::ExitLoop(target) | Op::ContinueLoop(target) => {
                    transfer_scopes[at] = delimiters
                        .iter()
                        .rev()
                        .take_while(|&&opener| opener != target)
                        .filter(|&&opener| matches!(code[opener].op, Op::IfStart | Op::Otherwise))
                        .count();
                }
                _ => {}
            }
        }
        Tape {
            code,
            jumps,
            transfer_scopes,
            binders: code
                .iter()
                .map(|i| match i.op {
                    Op::Bind(_)
                    | Op::BindScalar(_)
                    | Op::MatchStart(..)
                    | Op::MatchElse(Some(_)) => 1,
                    Op::EachStart(_, index)
                    | Op::EachMutableStart(_, index)
                    | Op::SumStart(_, index)
                    | Op::CollectStart(_, index, _)
                    | Op::CountStart(_, index) => 1 + usize::from(index.is_some()),
                    _ => 0,
                })
                .sum(),
        }
    }
    let functions: Vec<_> = program.functions().iter().map(|f| tape(&f.code)).collect();
    let root = tape(program.instructions());
    let mut current = &root;
    budget.enter_frame(root.binders)?;
    let mut bindings = vec![0; root.binders];
    let mut callers = Vec::new();
    let mut constructions = Vec::new();
    let mut traversals = Vec::<Traversal>::new();
    let mut repetitions = Vec::<(i128, i128)>::new();
    let mut loop_base = (0, 0);
    let mut indexed_target = None;
    let mut pc = 0;
    heap.enter();
    loop {
        // Each instruction can add only a fixed number of entries to the
        // operand, scope, loan, loop and construction stacks. Dispatch
        // bounds those stacks even when later instructions never pop them.
        budget.charge(1)?;
        // Capacity runs validate the live heap and loans at every step. Only
        // discard the optional event log when the caller explicitly opts out.
        if heap.discard_trace && heap.events.len() >= 65_536 {
            heap.events.clear();
        }
        let Tape {
            code,
            jumps,
            transfer_scopes,
            ..
        } = current;
        let at = pc;
        let ins = &code[at];
        pc += 1;
        match ins.op {
            Op::ContextRead(_) => unreachable!("observer requires resolved contextual reads"),
            Op::TagSome(_)
            | Op::TagNone(_)
            | Op::TagError(_)
            | Op::TagNoneText
            | Op::TagErrorText => {
                let value = match ins.op {
                    Op::TagSome(TagKind::Option) => TaggedValue::Present(values.pop().unwrap()),
                    Op::TagSome(TagKind::Result) => TaggedValue::Success(values.pop().unwrap()),
                    Op::TagNone(_) | Op::TagNoneText => TaggedValue::Absent,
                    Op::TagError(_) | Op::TagErrorText => {
                        TaggedValue::Failure(values.pop().unwrap())
                    }
                    _ => unreachable!(),
                };
                let owned = matches!(ins.ty, Some(Ty::OwnedTagged(_)));
                values.push(push_tag(&mut tagged, Tagged { value, owned }, budget)?);
            }
            Op::MatchStart(kind, binder) => {
                let selector = &mut tagged[values.pop().unwrap() as usize - 1];
                let wrapper = selector.unwrap();
                if wrapper.owned {
                    selector.take();
                }
                match (kind, wrapper.value) {
                    (TagKind::Option, TaggedValue::Present(value))
                    | (TagKind::Result, TaggedValue::Success(value)) => {
                        bindings[binder] = value;
                        if wrapper.owned {
                            budget.work(heap.owner_work())?;
                            heap.bind(binder, value, true);
                        }
                        match_binders.push(wrapper.owned.then_some(binder));
                    }
                    (TagKind::Option, TaggedValue::Absent) => pc = jumps[at],
                    (TagKind::Result, TaggedValue::Failure(code_value)) => {
                        pc = jumps[at];
                        let Op::MatchElse(Some(error)) = code[pc - 1].op else {
                            unreachable!("validated result match has an error binder")
                        };
                        bindings[error] = code_value;
                    }
                    _ => unreachable!("validated match selector has the requested tagged kind"),
                }
            }
            Op::MatchElse(_) => {
                if let Some(binder) = match_binders.pop().unwrap() {
                    budget.work(heap.owner_work())?;
                    heap.release(std::mem::take(&mut bindings[binder]));
                }
                pc = jumps[at];
            }
            Op::MatchEnd => {}
            Op::Branch | Op::IfStart | Op::LoopTest => {
                let selected = values.pop().unwrap() != 0;
                if ins.op == Op::IfStart || ins.op == Op::LoopTest && selected {
                    heap.open()
                }
                if !selected {
                    pc = jumps[at];
                }
            }
            Op::Else => pc = jumps[at],
            Op::Otherwise | Op::EndLoop => {
                budget.close_scope(heap)?;
                pc = jumps[at]
            }
            Op::EndIf => budget.close_scope(heap)?,
            Op::Join | Op::LoopHead => {}
            Op::RepeatStart => {
                let count = values.pop().unwrap();
                if count <= 0 {
                    pc = jumps[at];
                } else {
                    repetitions.push((1, count));
                    heap.open();
                }
            }
            Op::RepeatEnd => {
                budget.close_scope(heap)?;
                let (iteration, count) = repetitions.last_mut().unwrap();
                if iteration == count {
                    repetitions.pop();
                } else {
                    *iteration += 1;
                    heap.open();
                    pc = jumps[at];
                }
            }
            Op::ExitLoop(target) | Op::ContinueLoop(target) => {
                for _ in 0..transfer_scopes[at] {
                    budget.close_scope(heap)?;
                }
                pc = jumps[target];
                if matches!(ins.op, Op::ContinueLoop(_)) {
                    // The ordinary terminator closes the iteration and advances its state.
                    pc -= 1;
                } else {
                    budget.close_scope(heap)?;
                    match code[target].op {
                        Op::LoopHead => {}
                        Op::RepeatStart => {
                            repetitions.pop();
                        }
                        Op::EachStart(..) | Op::EachMutableStart(..) => {
                            let traversal = traversals.pop().unwrap();
                            traversal.end_element(heap);
                            traversal.result.publish(heap, &mut values);
                        }
                        _ => unreachable!("validated transfer target must be a statement loop"),
                    }
                }
            }
            Op::NewRecord(_, count) => {
                let fields = values.split_off(values.len() - count);
                values.push(records.len() as i128);
                records.push(fields);
            }
            Op::ReadField(id, field) => values.push(records[bindings[id] as usize][field as usize]),
            Op::WriteField(id, field) => {
                let mut next = records[bindings[id] as usize].clone();
                next[field as usize] = values.pop().unwrap();
                bindings[id] = records.len() as i128;
                records.push(next);
            }
            Op::EachStart(binder, visible_index)
            | Op::EachMutableStart(binder, visible_index)
            | Op::SumStart(binder, visible_index)
            | Op::CollectStart(binder, visible_index, _)
            | Op::CountStart(binder, visible_index) => {
                budget.work(heap.access_work())?;
                let array = values.pop().unwrap();
                let length = heap.length(array) as usize;
                let result = match ins.op {
                    Op::EachStart(..) => TraversalResult::Each,
                    Op::EachMutableStart(..) => TraversalResult::MutableEach,
                    Op::SumStart(..) => TraversalResult::Sum(0),
                    Op::CollectStart(_, _, kind) => {
                        budget.array(heap, length)?;
                        let Some(output) = heap.collect(kind.unwrap(), length) else {
                            return Ok(Stop::Fault("R006"));
                        };
                        TraversalResult::Collect(output)
                    }
                    Op::CountStart(..) => TraversalResult::Count(0),
                    _ => unreachable!(),
                };
                if length == 0 {
                    result.publish(heap, &mut values);
                    pc = jumps[at];
                } else {
                    let traversal = Traversal {
                        array,
                        length,
                        index: 0,
                        binder,
                        visible_index,
                        body: pc,
                        end: jumps[at] - 1,
                        result,
                        included: true,
                    };
                    traversal.bind(heap, &mut bindings);
                    traversals.push(traversal);
                }
            }
            Op::SumFilter | Op::CollectFilter => {
                let traversal = traversals.last_mut().unwrap();
                traversal.included = values.pop().unwrap() != 0;
                if !traversal.included {
                    pc = traversal.end;
                }
            }
            Op::EachEnd | Op::SumEnd | Op::CollectEnd | Op::CountEnd => {
                budget.work(heap.access_work())?;
                let traversal = traversals.last_mut().unwrap();
                match &mut traversal.result {
                    TraversalResult::Each | TraversalResult::MutableEach => {
                        budget.close_scope(heap)?;
                        traversal.end_element(heap);
                    }
                    TraversalResult::Sum(total) if traversal.included => {
                        *total += values.pop().unwrap();
                        if !(i128::from(lo)..=i128::from(hi)).contains(total) {
                            return Ok(Stop::Fault("R001"));
                        }
                    }
                    TraversalResult::Collect(output) if traversal.included => {
                        heap.append(*output, values.pop().unwrap());
                    }
                    TraversalResult::Count(total) if values.pop().unwrap() != 0 => {
                        *total += 1;
                        if *total > i128::from(hi) {
                            return Ok(Stop::Fault("R001"));
                        }
                    }
                    _ => {}
                }
                traversal.included = true;
                traversal.index += 1;
                if traversal.index == traversal.length {
                    traversals.pop().unwrap().result.publish(heap, &mut values);
                } else {
                    traversal.bind(heap, &mut bindings);
                    pc = traversal.body;
                }
            }
            Op::Int(n) => values.push(n.into()),
            Op::Bool(v) => values.push(i128::from(v)),
            Op::NewText(id) => {
                let literal = &program.literals()[id];
                budget.allocate(heap, literal.len())?;
                match heap.create(literal.clone()) {
                    Some(v) => values.push(v),
                    None => return Ok(Stop::Fault("R006")),
                }
            }
            Op::Loan(id) | Op::ExclusiveLoan(id) => {
                budget.work(heap.access_work())?;
                heap.loan(id, bindings[id], matches!(ins.op, Op::ExclusiveLoan(_)));
                values.push(bindings[id])
            }
            Op::TraversalLoan(id) => {
                budget.work(heap.access_work())?;
                let array = bindings[id];
                heap.loan(id, array, false);
                heap.trace('H', array);
                values.push(array);
            }
            Op::MutableTraversalLoan(id) => {
                budget.work(heap.access_work())?;
                let array = bindings[id];
                heap.mutable_traversal(id, array);
                values.push(array);
            }
            Op::ReserveArray(id) => {
                budget.work(heap.access_work())?;
                heap.reserve(id, bindings[id]);
                values.push(bindings[id]);
            }
            Op::ArrayStart(count, element) => {
                budget.array(heap, count)?;
                let Some(array) = heap.array(element.unwrap(), count) else {
                    return Ok(Stop::Fault("R006"));
                };
                constructions.push(array);
            }
            Op::ArrayElement(index) => {
                heap.initialize(*constructions.last().unwrap(), index, values.pop().unwrap());
            }
            Op::ArrayEnd => values.push(constructions.pop().unwrap()),
            Op::Index | Op::IndexCheck => {
                budget.work(heap.access_work())?;
                let index = values.pop().unwrap();
                let array = values.pop().unwrap();
                let Some(index) = heap.bounds(array, index) else {
                    return Ok(Stop::Fault("R007"));
                };
                if ins.op == Op::Index {
                    values.push(heap.element(array, index));
                    heap.end_call(1);
                } else {
                    indexed_target = Some((array, index));
                }
            }
            Op::IndexWrite => {
                budget.work(heap.access_work())?;
                let (array, index) = indexed_target.take().unwrap();
                heap.update(array, index, values.pop().unwrap());
                heap.end_call(1);
            }
            Op::Move(id) => {
                budget.work(heap.owner_work())?;
                let v = std::mem::take(&mut bindings[id]);
                heap.prepare(resource(ins.ty.unwrap(), v, &tagged), false);
                values.push(v)
            }
            Op::Inspect(id) | Op::Read(id) => values.push(bindings[id]),
            Op::ReadElement(id) => {
                budget.work(heap.access_work())?;
                let (array, index) = mutable_place(&traversals[loop_base.0..], id);
                values.push(heap.element(array, index));
            }
            Op::WriteElement(id) => {
                budget.work(heap.access_work())?;
                let (array, index) = mutable_place(&traversals[loop_base.0..], id);
                heap.update(array, index, values.pop().unwrap());
            }
            Op::Input(id) | Op::InputElement(id) => {
                let Ok(record) = input.record(budget)? else {
                    return Ok(Stop::Fault("R004"));
                };
                let Some(value) = record.and_then(|line| input_integer(line, program.profile()))
                else {
                    return Ok(Stop::Fault("R003"));
                };
                if matches!(ins.op, Op::InputElement(_)) {
                    let (array, index) = mutable_place(&traversals[loop_base.0..], id);
                    heap.update(array, index, i128::from(value));
                } else {
                    bindings[id] = i128::from(value);
                }
            }
            Op::ReadLine(kind) | Op::ReadRequired(kind) => {
                let required = matches!(ins.op, Op::ReadRequired(_));
                let Ok(record) = input.record(budget)? else {
                    return Ok(Stop::Fault("R004"));
                };
                let tagged_value = match input_typed(record, kind, program.profile()) {
                    Ok(payload) => {
                        let value = match payload {
                            TypedInput::Int(value) => i128::from(value),
                            TypedInput::Bool(value) => i128::from(value),
                            TypedInput::Text(text) => {
                                budget.allocate(heap, text.len())?;
                                let Some(owner) = heap.create(text.to_owned()) else {
                                    return Ok(Stop::Fault("R006"));
                                };
                                owner
                            }
                        };
                        if required {
                            values.push(value);
                            continue;
                        }
                        TaggedValue::Success(value)
                    }
                    Err(_) if required => return Ok(Stop::Fault("R003")),
                    Err(code) => TaggedValue::Failure(code as i128),
                };
                values.push(push_tag(
                    &mut tagged,
                    Tagged {
                        value: tagged_value,
                        owned: kind == ReadKind::Text,
                    },
                    budget,
                )?);
            }
            Op::ReadBytes(capability) => {
                let length = values.pop().unwrap();
                let offset = values.pop().unwrap();
                if offset < 0 || !(0..=4096).contains(&length) || offset + length > i128::from(hi) {
                    return Ok(Stop::Fault("R010"));
                }
                let Some(ByteFile::Input(file)) = files.get(&program.capability_key(capability))
                else {
                    return Ok(Stop::Fault("R009"));
                };
                let rest = usize::try_from(offset)
                    .ok()
                    .and_then(|offset| file.get(offset..))
                    .unwrap_or_default();
                let bytes = &rest[..rest.len().min(length as usize)];
                budget.array(heap, bytes.len())?;
                let Some(array) = heap.array(Element::Int, bytes.len()) else {
                    return Ok(Stop::Fault("R006"));
                };
                for (index, &byte) in bytes.iter().enumerate() {
                    heap.initialize(array, index, i128::from(byte));
                }
                values.push(array);
            }
            Op::WriteBytes(capability) => {
                let array = values.pop().unwrap();
                let bytes = heap.shared_array(array);
                if bytes.iter().any(|byte| !(0..=255).contains(byte)) {
                    return Ok(Stop::Fault("R010"));
                }
                let Some(ByteFile::Output(file)) =
                    files.get_mut(&program.capability_key(capability))
                else {
                    return Ok(Stop::Fault("R009"));
                };
                if file.len() as u128 + bytes.len() as u128 > i64::MAX as u128 {
                    return Ok(Stop::Fault("R010"));
                }
                file.extend(bytes.iter().map(|&byte| byte as u8));
                heap.end_call(1);
            }
            Op::Assert => {
                if values.pop().unwrap() == 0 {
                    return Ok(Stop::Fault("R012"));
                }
            }
            Op::DisplayText(id) | Op::DisplayTextPart(id) => {
                append_output(
                    output,
                    &program.literals()[id],
                    matches!(ins.op, Op::DisplayText(_)),
                    budget,
                )?;
            }
            Op::Display | Op::DisplayPart => {
                let v = values.pop().unwrap();
                let newline = ins.op == Op::Display;
                if code[at - 1].ty == Some(Ty::Text) {
                    let release = !matches!(code[at - 1].op, Op::Inspect(_));
                    if release {
                        budget.work(heap.owner_work())?;
                    }
                    append_output(output, heap.view(v), newline, budget)?;
                    if release {
                        heap.release(v);
                    }
                } else if code[at - 1].ty == Some(Ty::Bool) {
                    append_output(
                        output,
                        if v != 0 { "true" } else { "false" },
                        newline,
                        budget,
                    )?;
                } else {
                    append_output(output, &v.to_string(), newline, budget)?;
                }
            }
            Op::Update(id) | Op::Bind(id) | Op::BindScalar(id) => {
                let v = values.pop().unwrap();
                if let Some(ty) = code[at - 1].ty.filter(|ty| ty.owned()) {
                    budget.work(heap.owner_work())?;
                    let fresh = matches!(ins.op, Op::Bind(_) | Op::BindScalar(_));
                    if !fresh {
                        let old = bindings[id];
                        heap.release(resource(ty, old, &tagged));
                        if old != 0 && matches!(ty, Ty::OwnedTagged(_)) {
                            tagged[old as usize - 1].take();
                        }
                    }
                    heap.bind(id, resource(ty, v, &tagged), fresh);
                }
                bindings[id] = v;
            }
            Op::Neg => {
                let n = -values.pop().unwrap();
                if n > i128::from(hi) {
                    return Ok(Stop::Fault("R001"));
                }
                values.push(n);
            }
            Op::Not => {
                let v = values.pop().unwrap();
                values.push(i128::from(v == 0));
            }

            Op::Intrinsic(intrinsic, n) => {
                budget.work(heap.access_work() * intrinsic.borrowed_arguments())?;
                let args = values.split_off(values.len() - n);
                let result = match intrinsic {
                    Intrinsic::ArrayLength => heap.length(args[0]),
                    Intrinsic::ByteLength => heap.access_text(args[0]).len() as i128,
                    Intrinsic::TextEquals => {
                        let (first, second) = heap.access_text_pair([args[0], args[1]]);
                        budget.bytes(first.len().min(second.len()))?;
                        i128::from(first == second)
                    }
                    Intrinsic::ScalarLength => {
                        let text = heap.access_text(args[0]);
                        budget.bytes(text.len())?;
                        text.chars().count() as i128
                    }
                    Intrinsic::CodePointAt => {
                        let text = heap.access_text(args[0]);
                        let scalar = if let Ok(index) = usize::try_from(args[1]) {
                            budget
                                .bytes(text.len().min(index.saturating_add(1).saturating_mul(4)))?;
                            text.chars().nth(index)
                        } else {
                            None
                        };
                        observe_option_int(
                            &mut tagged,
                            scalar.map(|ch| i128::from(u32::from(ch))),
                            budget,
                        )?
                    }
                    Intrinsic::ReverseText => {
                        let length = heap.text_len(args[0]);
                        budget.allocate(heap, length)?;
                        let mut reversed = String::with_capacity(length);
                        reversed.extend(heap.access_text(args[0]).chars().rev());
                        let Some(value) = heap.create(reversed) else {
                            return Ok(Stop::Fault("R006"));
                        };
                        value
                    }
                    Intrinsic::TextIndexOf => {
                        let index_and_bound = {
                            // This uses the standard string search rather than duplicating
                            // the runtime prefix table or its scalar-index counter.
                            let (text, pattern) = heap.access_text_pair([args[0], args[1]]);
                            budget.bytes(2 * (text.len() + pattern.len()))?;
                            let index = text
                                .find(pattern)
                                .map(|byte| text[..byte].chars().count() as i128);
                            (index, 2 * (text.len() + pattern.len()) as i128)
                        };
                        if heap.detailed {
                            heap.events.push(('q', index_and_bound.1));
                        }
                        observe_option_int(&mut tagged, index_and_bound.0, budget)?
                    }
                    Intrinsic::IsPalindrome => {
                        let text = heap.access_text(args[0]);
                        budget.bytes(text.len())?;
                        let scalars = text.chars();
                        i128::from(scalars.clone().eq(scalars.rev()))
                    }
                    Intrinsic::Concat => {
                        let length = heap.text_len(args[0]) + heap.text_len(args[1]);
                        // Preserve the oracle's two access events before reporting
                        // a language fault for an oversized concatenation.
                        if length > 65_536 {
                            heap.access_text_pair([args[0], args[1]]);
                            return Ok(Stop::Fault("R008"));
                        }
                        budget.allocate(heap, length)?;
                        let (first, second) = heap.access_text_pair([args[0], args[1]]);
                        let mut combined = String::with_capacity(length);
                        combined.push_str(first);
                        combined.push_str(second);
                        let Some(value) = heap.create(combined) else {
                            return Ok(Stop::Fault("R006"));
                        };
                        value
                    }
                    Intrinsic::CloneText => {
                        budget.allocate(heap, heap.text_len(args[0]))?;
                        let first = heap.access_text(args[0]).to_owned();
                        let Some(value) = heap.create(first) else {
                            return Ok(Stop::Fault("R006"));
                        };
                        value
                    }
                    Intrinsic::NewIntArray | Intrinsic::NewBoolArray => {
                        let count = args[0];
                        if !(0..=4096).contains(&count) {
                            return Ok(Stop::Fault("R008"));
                        }
                        let count = count as usize;
                        let element = if intrinsic == Intrinsic::NewIntArray {
                            Element::Int
                        } else {
                            Element::Bool
                        };
                        budget.array(heap, count)?;
                        let Some(array) = heap.array(element, count) else {
                            return Ok(Stop::Fault("R006"));
                        };
                        for i in 0..count {
                            heap.initialize(array, i, args[1]);
                        }
                        array
                    }
                };
                heap.end_call(intrinsic.borrowed_arguments());
                values.push(result);
            }
            Op::Call(id, n) => {
                if callers.len() == crate::ir::MAX_CALL_DEPTH {
                    return Ok(Stop::Fault("R005"));
                }
                let parameters = &program.signatures()[id].parameters;
                let slots = n + functions[id].binders;
                budget.enter_frame(slots)?;
                budget.work(parameters.iter().filter(|p| p.owned()).count() * heap.owner_work())?;
                let mut args = values.split_off(values.len() - n);
                let borrowed =
                    heap.enter_call(parameters, &args, |ty, value| resource(ty, value, &tagged));
                args.resize(slots, 0);
                callers.push((
                    current,
                    pc,
                    bindings,
                    std::mem::take(&mut values),
                    borrowed,
                    std::mem::take(&mut constructions),
                    indexed_target.take(),
                    loop_base,
                ));
                current = &functions[id];
                bindings = args;
                loop_base = (traversals.len(), repetitions.len());
                pc = 0;
            }
            Op::Return => {
                let result = values.pop().unwrap();
                let (traversal_base, repetition_base) = loop_base;
                budget.work((traversals.len() - traversal_base) * heap.access_work())?;
                for traversal in traversals.drain(traversal_base..).rev() {
                    assert!(matches!(
                        traversal.result,
                        TraversalResult::Each | TraversalResult::MutableEach
                    ));
                    traversal.end_element(heap);
                    heap.end_call(1);
                }
                repetitions.truncate(repetition_base);
                if let Some(ty) = code[at - 1].ty.filter(|ty| ty.owned()) {
                    budget.work(heap.owner_work())?;
                    heap.prepare(resource(ty, result, &tagged), true)
                }
                if budget.browser {
                    budget.work(heap.frame_cleanup_work())?;
                }
                heap.leave();
                budget.leave_frame(bindings.len());
                let borrowed;
                (
                    current,
                    pc,
                    bindings,
                    values,
                    borrowed,
                    constructions,
                    indexed_target,
                    loop_base,
                ) = callers.pop().unwrap();
                heap.end_call(borrowed);
                values.push(result);
            }
            Op::Yield => return Ok(Stop::Yield(values.pop().unwrap())),
            Op::Add
            | Op::Sub
            | Op::Mul
            | Op::Rem
            | Op::Div
            | Op::Eq
            | Op::Ne
            | Op::Gt
            | Op::Lt
            | Op::Ge
            | Op::Le => {
                let b = values.pop().unwrap();
                let a = values.pop().unwrap();
                let n = match ins.op {
                    Op::Add => a + b,
                    Op::Div | Op::Rem if b == 0 => return Ok(Stop::Fault("R002")),
                    Op::Sub => a - b,
                    Op::Mul => a * b,
                    Op::Rem => a % b,
                    Op::Lt => i128::from(a < b),
                    Op::Le => i128::from(a <= b),
                    Op::Ge => i128::from(a >= b),
                    Op::Ne => i128::from(a != b),
                    Op::Div => a / b,
                    Op::Eq => i128::from(a == b),
                    _ => i128::from(a > b),
                };
                if n < i128::from(lo) || n > i128::from(hi) {
                    return Ok(Stop::Fault("R001"));
                }
                values.push(n);
            }
        }
    }
}
