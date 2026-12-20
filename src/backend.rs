use crate::Timings;
use crate::ir::{
    Element, ForeignAbi, Intrinsic, MAX_RECORD_FIELDS, Op, Profile, Program, ReadKind, Ty,
};
use cranelift_codegen::{
    ir::{
        AbiParam, Block, InstBuilder, MemFlagsData, StackSlotData, StackSlotKind, Value,
        condcodes::IntCC, types,
    },
    isa, settings,
};
use cranelift_frontend::{FunctionBuilder, FunctionBuilderContext, Variable};
use cranelift_module::{DataDescription, DataId, Linkage, Module, default_libcall_names};
use cranelift_object::{ObjectBuilder, ObjectModule};
use std::{error::Error, time::Instant};

fn runtime_import(
    module: &mut ObjectModule,
    func: &mut cranelift_codegen::ir::Function,
    name: &str,
    params: &[cranelift_codegen::ir::Type],
) -> Result<cranelift_codegen::ir::FuncRef, Box<dyn Error>> {
    let mut signature = module.make_signature();
    signature
        .params
        .extend(params.iter().copied().map(AbiParam::new));
    signature.returns.push(AbiParam::new(types::I32));
    let id = module.declare_function(name, Linkage::Import, &signature)?;
    Ok(module.declare_func_in_func(id, func))
}

#[derive(Default)]
struct StaticData {
    literals: Option<DataId>,
    literal_slices: Vec<(i64, i64)>,
    file_keys: Option<DataId>,
    file_offsets: Vec<i64>,
}

fn define_static_data(
    module: &mut ObjectModule,
    name: &str,
    bytes: Vec<u8>,
) -> Result<DataId, Box<dyn Error>> {
    let id = module.declare_data(name, Linkage::Local, false, false)?;
    let mut data = DataDescription::new();
    data.define(bytes.into_boxed_slice());
    module.define_data(id, &data)?;
    Ok(id)
}

struct Branch {
    alternative: Block,
    join: Block,
    match_payload: Option<Value>,
    owned_binder: Option<usize>,
    then_falls_through: bool,
}
struct ArrayHelpers {
    allocate: cranelift_codegen::ir::FuncRef,
    initialize: cranelift_codegen::ir::FuncRef,
    check: cranelift_codegen::ir::FuncRef,
    get: cranelift_codegen::ir::FuncRef,
    set: cranelift_codegen::ir::FuncRef,
    length: cranelift_codegen::ir::FuncRef,
}
struct CollectHelpers {
    allocate: cranelift_codegen::ir::FuncRef,
    append: cranelift_codegen::ir::FuncRef,
    finish: cranelift_codegen::ir::FuncRef,
}
struct StatementLoop {
    opener: usize,
    scope: i64,
    header: Block,
    exit: Block,
    step: Option<(Value, i64)>,
    mutable_element: bool,
}
impl StatementLoop {
    fn next_iteration(&self, b: &mut FunctionBuilder) {
        if let Some((value, step)) = self.step {
            let next = b.ins().iadd_imm_s(value, step);
            b.ins().jump(self.header, &[next.into()]);
        } else {
            b.ins().jump(self.header, &[]);
        }
    }
}
enum TraversalResult {
    Each,
    Accumulator(Value),
    Collect(Value),
}
struct Traversal {
    header: Block,
    exit: Block,
    index: Value,
    result: TraversalResult,
    // The mutable binder denotes this array at the traversal's private index.
    element_place: Option<(usize, Value)>,
}
fn element_target(traversals: &[Traversal], binder: usize) -> (Value, Value) {
    traversals
        .iter()
        .rev()
        .find_map(|traversal| {
            let (id, array) = traversal.element_place?;
            (id == binder).then_some((array, traversal.index))
        })
        .expect("validated element access has a live mutable traversal")
}
#[derive(Default)]
struct Bindings {
    starts: Vec<usize>,
    words: Vec<Variable>,
}
impl Bindings {
    fn record_id(&mut self) {
        self.starts.push(self.words.len());
    }

    fn push(&mut self, b: &mut FunctionBuilder, values: &[Value]) {
        self.record_id();
        for &value in values {
            let variable = b.declare_var(b.func.dfg.value_type(value));
            b.def_var(variable, value);
            self.words.push(variable);
        }
    }
    fn words(&self, id: usize) -> &[Variable] {
        let end = self.starts.get(id + 1).copied().unwrap_or(self.words.len());
        &self.words[self.starts[id]..end]
    }
    fn word(&self, id: usize) -> Variable {
        self.words(id)[0]
    }
    fn read(&self, b: &mut FunctionBuilder, id: usize) -> Vec<Value> {
        self.words(id).iter().map(|&word| b.use_var(word)).collect()
    }
}

/// All stack and binder accesses below follow the checked IR transfer rules.
pub fn object(program: &Program, times: &mut Timings) -> Result<Vec<u8>, Box<dyn Error>> {
    emit(program, times, false)
}
pub(crate) fn emit(
    program: &Program,
    times: &mut Timings,
    trace_loans: bool,
) -> Result<Vec<u8>, Box<dyn Error>> {
    if program.profile() != Profile::P64 {
        return Err("native output requires Windows x86-64 P64".into());
    }
    program.validate()?;
    let start = Instant::now();
    let isa = isa::lookup_by_name("x86_64-pc-windows-msvc")?
        .finish(settings::Flags::new(settings::builder()))?;
    let mut module = ObjectModule::new(ObjectBuilder::new(isa, "syle", default_libcall_names())?);
    let mut ids = Vec::new();
    for (index, (f, s)) in program
        .functions()
        .iter()
        .zip(program.signatures())
        .enumerate()
    {
        let mut sig = module.make_signature();
        if let Some(external) = &f.external {
            match external.abi {
                ForeignAbi::WindowsX64C1 => {
                    debug_assert_eq!(sig.call_conv, isa::CallConv::WindowsFastcall);
                    sig.params
                        .resize(s.parameters.len(), AbiParam::new(types::I64));
                    sig.returns.push(AbiParam::new(types::I64));
                }
            }
            ids.push(module.declare_function(&external.symbol, Linkage::Import, &sig)?);
            continue;
        }
        sig.params.push(AbiParam::new(types::I64));
        sig.params.push(AbiParam::new(types::I32));
        for &parameter in &s.parameters {
            sig.params
                .extend(native_lanes(parameter.ty(), program).map(AbiParam::new));
        }
        sig.returns.push(AbiParam::new(types::I32));
        ids.push(module.declare_function(&format!("syle_fn_{index}"), Linkage::Local, &sig)?);
    }
    let mut sig = module.make_signature();
    sig.params.push(AbiParam::new(types::I64));
    sig.returns.push(AbiParam::new(types::I32));
    let id = module.declare_function("syle_result", Linkage::Export, &sig)?;
    let mut data = StaticData::default();
    if !program.literals().is_empty() {
        let mut bytes = Vec::new();
        for s in program.literals() {
            data.literal_slices
                .push((bytes.len() as i64, (s.len() + 1) as i64));
            bytes.extend_from_slice(s.as_bytes());
            bytes.push(b'\n');
        }
        data.literals = Some(define_static_data(&mut module, "syle_literals", bytes)?);
    }
    if !program.file_capabilities().is_empty() {
        let unused = -1;
        let mut keys = Vec::new();
        data.file_offsets = vec![unused; program.file_capabilities().len()];
        let operations = program
            .instructions()
            .iter()
            .chain(program.functions().iter().flat_map(|f| &f.code));
        for instruction in operations {
            if let Op::ReadBytes(index) | Op::WriteBytes(index) = instruction.op
                && data.file_offsets[index] == unused
            {
                data.file_offsets[index] = keys.len() as i64;
                keys.extend_from_slice(program.capability_key(index).as_bytes());
                keys.push(0);
            }
        }
        if !keys.is_empty() {
            data.file_keys = Some(define_static_data(&mut module, "syle_file_keys", keys)?);
        }
    }

    for ((&fid, f), sig) in ids
        .iter()
        .zip(program.functions())
        .zip(program.signatures())
    {
        if f.external.is_some() {
            continue;
        }
        lower(
            &mut module,
            fid,
            (&f.code, Some(sig)),
            &ids,
            &data,
            program,
            trace_loans,
        )?;
    }
    lower(
        &mut module,
        id,
        (program.instructions(), None),
        &ids,
        &data,
        program,
        trace_loans,
    )?;
    times.record("backend", start);
    let start = Instant::now();
    let bytes = module.finish().emit()?;
    times.record("object", start);
    Ok(bytes)
}

fn native(ty: Ty) -> cranelift_codegen::ir::Type {
    match ty {
        Ty::Bool => types::I8,
        Ty::Int | Ty::Text | Ty::Array(_) => types::I64,
        Ty::Record(_) | Ty::Tagged(..) | Ty::OwnedTagged(_) => {
            unreachable!("aggregate lanes require a layout")
        }
    }
}
fn words(ty: Ty, program: &Program) -> usize {
    match ty {
        Ty::Record(id) => program.records()[id].fields.len(),
        Ty::Tagged(..) | Ty::OwnedTagged(_) => 2,
        _ => 1,
    }
}
fn native_lanes(
    ty: Ty,
    program: &Program,
) -> impl Iterator<Item = cranelift_codegen::ir::Type> + '_ {
    (0..words(ty, program)).map(move |lane| match ty {
        Ty::Record(id) => native(program.records()[id].fields[lane].1.ty()),
        Ty::Tagged(..) | Ty::OwnedTagged(_) => [types::I8, types::I64][lane],
        _ => native(ty),
    })
}
fn lower(
    module: &mut ObjectModule,
    id: cranelift_module::FuncId,
    body: (&[crate::ir::Instruction], Option<&crate::ir::Signature>),
    ids: &[cranelift_module::FuncId],
    data: &StaticData,
    program: &Program,
    trace_loans: bool,
) -> Result<(), Box<dyn Error>> {
    let (code, signature) = body;
    let mut ctx = module.make_context();
    ctx.func.signature = module
        .declarations()
        .get_function_decl(id)
        .signature
        .clone();
    let slices = &data.literal_slices;
    let text = data
        .literals
        .map(|id| module.declare_data_in_func(id, &mut ctx.func));
    let read = runtime_import(module, &mut ctx.func, "syle_read_int", &[types::I64])?;
    let is_typed_read =
        |i: &crate::ir::Instruction| matches!(i.op, Op::ReadLine(_) | Op::ReadRequired(_));
    let typed_read = if code.iter().any(is_typed_read) {
        Some(runtime_import(
            module,
            &mut ctx.func,
            "syle_read_typed",
            &[types::I64, types::I32, types::I32, types::I32],
        )?)
    } else {
        None
    };
    let enable_console = if signature.is_none()
        && (typed_read.is_some()
            || program
                .functions()
                .iter()
                .any(|f| f.code.iter().any(is_typed_read)))
    {
        Some(runtime_import(
            module,
            &mut ctx.func,
            "syle_enable_console_input",
            &[],
        )?)
    } else {
        None
    };
    let enable_files = if signature.is_none() && !program.file_capabilities().is_empty() {
        Some(runtime_import(
            module,
            &mut ctx.func,
            "syle_file_enable",
            &[],
        )?)
    } else {
        None
    };
    let file_read = if code.iter().any(|i| matches!(i.op, Op::ReadBytes(_))) {
        use types::{I32, I64};
        Some(runtime_import(
            module,
            &mut ctx.func,
            "syle_file_read",
            &[I64, I64, I64, I64, I32],
        )?)
    } else {
        None
    };
    let file_write = if code.iter().any(|i| matches!(i.op, Op::WriteBytes(_))) {
        Some(runtime_import(
            module,
            &mut ctx.func,
            "syle_file_write",
            &[types::I64, types::I64],
        )?)
    } else {
        None
    };
    let file_keys = (file_read.is_some() || file_write.is_some())
        .then(|| module.declare_data_in_func(data.file_keys.unwrap(), &mut ctx.func));
    let integer = runtime_import(module, &mut ctx.func, "syle_display_int", &[types::I64])?;
    let boolean = runtime_import(module, &mut ctx.func, "syle_display_bool", &[types::I32])?;
    let write = runtime_import(
        module,
        &mut ctx.func,
        "syle_write_bytes",
        &[types::I64, types::I32],
    )?;
    let params = signature.map_or(&[][..], |s| s.parameters.as_slice());
    let owns = params.iter().any(|p| p.owned())
        || code.iter().any(|i| {
            i.ty.is_some_and(Ty::owned)
                && !matches!(
                    i.op,
                    Op::Inspect(_)
                        | Op::Loan(_)
                        | Op::TraversalLoan(_)
                        | Op::MutableTraversalLoan(_)
                        | Op::ExclusiveLoan(_)
                        | Op::ReserveArray(_)
                )
        });
    let create = runtime_import(
        module,
        &mut ctx.func,
        "syle_create",
        &[types::I64, types::I64, types::I32, types::I32],
    )?;
    let transfer = runtime_import(
        module,
        &mut ctx.func,
        "syle_transfer",
        &[types::I64, types::I32],
    )?;
    let release = runtime_import(module, &mut ctx.func, "syle_release", &[types::I64])?;
    let leave = runtime_import(module, &mut ctx.func, "syle_leave", &[types::I32])?;
    let show = runtime_import(module, &mut ctx.func, "syle_show", &[types::I64])?;
    let write_part = if code.iter().any(|i| matches!(i.op, Op::DisplayPart)) {
        Some((
            runtime_import(module, &mut ctx.func, "syle_write_int", &[types::I64])?,
            runtime_import(module, &mut ctx.func, "syle_write_bool", &[types::I32])?,
            runtime_import(module, &mut ctx.func, "syle_write_text", &[types::I64])?,
        ))
    } else {
        None
    };
    let arrays = if code.iter().any(|i| {
        matches!(
            i.op,
            Op::ArrayStart(..)
                | Op::Index
                | Op::IndexCheck
                | Op::EachStart(..)
                | Op::EachMutableStart(..)
                | Op::SumStart(..)
                | Op::CollectStart(..)
                | Op::CountStart(..)
        )
    }) {
        use types::{I32, I64};
        let mut import = |name, params: &[_]| runtime_import(module, &mut ctx.func, name, params);
        Some(ArrayHelpers {
            allocate: import("syle_new_array", &[I64, I32, I32, I32])?,
            initialize: import("syle_array_init", &[I64, I32, I64])?,
            check: import("syle_array_check", &[I64, I64])?,
            get: import("syle_array_get", &[I64, I64, I64])?,
            set: import("syle_array_set", &[I64, I64, I64])?,
            length: import("syle_array_length", &[I64, I64])?,
        })
    } else {
        None
    };
    let collectors = if code.iter().any(|i| matches!(i.op, Op::CollectStart(..))) {
        use types::{I32, I64};
        let mut import = |name, params: &[_]| runtime_import(module, &mut ctx.func, name, params);
        Some(CollectHelpers {
            allocate: import("syle_collect_new", &[I64, I32, I32, I32])?,
            append: import("syle_collect_append", &[I64, I64])?,
            finish: import("syle_collect_finish", &[I64])?,
        })
    } else {
        None
    };
    // Accounting builds observe preparation and successful return. Production
    // passes the immutable word directly and emits neither hook.
    let hooks = if trace_loans {
        Some((
            runtime_import(
                module,
                &mut ctx.func,
                "syle_loan",
                &[types::I64, types::I32, types::I32],
            )?,
            runtime_import(module, &mut ctx.func, "syle_end_loans", &[types::I32])?,
        ))
    } else {
        None
    };
    let element_hook = if trace_loans
        && code
            .iter()
            .any(|i| matches!(i.op, Op::EachMutableStart(..)))
    {
        Some(runtime_import(
            module,
            &mut ctx.func,
            "syle_element_loan",
            &[types::I64, types::I64, types::I32],
        )?)
    } else {
        None
    };
    let finish_access = |b: &mut FunctionBuilder, count: usize| {
        if let Some((_, end)) = hooks
            && count != 0
        {
            let count = b.ins().iconst(types::I32, count as i64);
            b.ins().call(end, &[count]);
        }
    };
    let mut scratch = FunctionBuilderContext::new();
    let mut b = FunctionBuilder::new(&mut ctx.func, &mut scratch);
    let entry = b.create_block();
    let exhausted = b.create_block();
    let overflow = b.create_block();
    let zero = b.create_block();
    let failure = b.create_block();
    b.append_block_param(failure, types::I32);
    b.append_block_params_for_function_params(entry);
    b.seal_block(entry);
    b.switch_to_block(entry);
    let out = b.block_params(entry)[0];
    if let Some(enable) = enable_files {
        call_checked(&mut b, enable, &[], failure);
    }
    if let Some(enable) = enable_console {
        b.ins().call(enable, &[]);
    }
    // Each frame has its own aggregate result slot for calls, intrinsics and typed reads.
    // All successful result lanes are loaded before the slot can be reused.
    let aggregate_out = code
        .iter()
        .filter_map(|i| match i.op {
            Op::ReadLine(_) | Op::ReadRequired(_) => Some(2),
            Op::Call(..) | Op::Intrinsic(..) => match i.ty {
                Some(Ty::Record(_)) => Some(MAX_RECORD_FIELDS),
                Some(ty @ (Ty::Tagged(..) | Ty::OwnedTagged(_))) => Some(words(ty, program)),
                _ => None,
            },
            _ => None,
        })
        .max()
        .map(|lanes| {
            b.create_sized_stack_slot(StackSlotData::new(
                StackSlotKind::ExplicitSlot,
                (8 * lanes) as u32,
                3,
            ))
        });
    let mut stack = Vec::new();
    let mut constructions = Vec::new();
    let mut indexed_target = None;
    let mut names = Bindings::default();
    let mut loops = Vec::new();
    let mut traversals = Vec::<Traversal>::new();
    let mut branches: Vec<Branch> = Vec::new();
    let depth = if signature.is_some() {
        let args = b.block_params(entry)[2..].to_vec();
        let mut at = 0;
        for &parameter in params {
            let end = at + words(parameter.ty(), program);
            names.push(&mut b, &args[at..end]);
            at = end;
        }
        b.block_params(entry)[1]
    } else {
        b.ins().iconst(types::I32, 0)
    };
    let mut callees = std::collections::HashMap::new();
    let mut intrinsics = std::collections::HashMap::new();
    // One rank band per invocation. Lexical scopes occupy 0..48 and
    // prepared values occupy 255, above all locals but below the next frame.
    let mut scopes = vec![0i64; params.len()];
    let mut scope = 0i64;
    let mut falls_through = true;
    let mut skipped_scopes = 0;
    let base = b.ins().ishl_imm_s(depth, 8);
    let temporary = b.ins().iadd_imm_s(base, 255);
    for (index, ty) in params.iter().enumerate() {
        if ty.owned() {
            let values = names.read(&mut b, index);
            with_active_owner(&mut b, ty.ty(), &values, |b, owner| {
                b.ins().call(transfer, &[owner, base]);
            });
        }
    }
    for (at, ins) in code.iter().enumerate() {
        if !falls_through {
            // The IR still assigns IDs inside dead statements. Record them
            // without SSA variables so live siblings keep their original IDs.
            let binders = match ins.op {
                Op::Bind(_) | Op::BindScalar(_) | Op::MatchStart(..) | Op::MatchElse(Some(_)) => 1,
                Op::EachStart(_, index)
                | Op::EachMutableStart(_, index)
                | Op::SumStart(_, index)
                | Op::CollectStart(_, index, _)
                | Op::CountStart(_, index) => 1 + usize::from(index.is_some()),
                _ => 0,
            };
            for _ in 0..binders {
                names.record_id();
                scopes.push(scope);
            }

            // Only the boundary of an already-lowered statement can bring
            // execution back from an alternative arm or a loop exit.
            match ins.op {
                Op::Otherwise | Op::EndIf | Op::EndLoop | Op::RepeatEnd | Op::EachEnd
                    if skipped_scopes == 0 => {}
                Op::IfStart
                | Op::LoopHead
                | Op::RepeatStart
                | Op::EachStart(..)
                | Op::EachMutableStart(..) => {
                    skipped_scopes += 1;
                    continue;
                }
                Op::EndIf | Op::EndLoop | Op::RepeatEnd | Op::EachEnd => {
                    skipped_scopes -= 1;
                    continue;
                }
                _ => continue,
            }
        }
        let operand_type = at.checked_sub(1).and_then(|i| code[i].ty);
        let owner_operand = operand_type.is_some_and(Ty::owned);
        match ins.op {
            Op::IfStart
            | Op::LoopTest
            | Op::RepeatStart
            | Op::EachStart(..)
            | Op::EachMutableStart(..) => scope += 1,
            Op::Otherwise | Op::EndIf | Op::EndLoop | Op::RepeatEnd | Op::EachEnd => {
                if owns && falls_through {
                    let rank = b.ins().iadd_imm_s(base, scope);
                    b.ins().call(leave, &[rank]);
                }
                if ins.op != Op::Otherwise {
                    scope -= 1
                }
            }
            _ => {}
        }
        let v = match ins.op {
            Op::Int(n) => b.ins().iconst(types::I64, n),
            Op::Bool(v) => b.ins().iconst(types::I8, i64::from(v)),
            Op::ContextRead(_) => return Err("unresolved contextual reference".into()),
            Op::Read(id) => {
                stack.extend(names.words(id).iter().map(|&word| b.use_var(word)));
                continue;
            }
            Op::Inspect(id) => b.use_var(names.word(id)),
            Op::NewRecord(..) => continue, // Constructor operands already occupy the lanes.
            Op::TagSome(_) => {
                let payload = scalar_word(&mut b, stack.pop().unwrap());
                stack.push(b.ins().iconst(types::I8, 1));
                stack.push(payload);
                continue;
            }
            Op::TagNone(_) | Op::TagNoneText => {
                stack.push(b.ins().iconst(types::I8, 0));
                stack.push(b.ins().iconst(types::I64, 0));
                continue;
            }
            Op::TagError(_) | Op::TagErrorText => {
                let payload = stack.pop().unwrap();
                stack.push(b.ins().iconst(types::I8, 0));
                stack.push(payload);
                continue;
            }
            Op::ReadField(id, field) => b.use_var(names.words(id)[field as usize]),
            Op::WriteField(id, field) => {
                b.def_var(names.words(id)[field as usize], stack.pop().unwrap());
                continue;
            }
            Op::Loan(id)
            | Op::TraversalLoan(id)
            | Op::MutableTraversalLoan(id)
            | Op::ExclusiveLoan(id)
            | Op::ReserveArray(id) => {
                let value = b.use_var(names.word(id));
                if let Some((begin, _)) = hooks {
                    let parameter = params.get(id);
                    let mutable = parameter.is_some_and(|p| p.exclusive());
                    // Modes are private to the test adapter. Depth locates
                    // the incoming grant when a mutable parameter reborrows.
                    let mode = match ins.op {
                        Op::ReserveArray(_) if mutable => 6,
                        Op::ReserveArray(_) => 2,
                        Op::ExclusiveLoan(_) | Op::MutableTraversalLoan(_) if mutable => 4,
                        Op::ExclusiveLoan(_) | Op::MutableTraversalLoan(_) => 3,
                        _ if mutable => 5,
                        _ => i64::from(parameter.is_some_and(|p| p.borrowed())),
                    };
                    let traversal = i64::from(matches!(
                        ins.op,
                        Op::TraversalLoan(_) | Op::MutableTraversalLoan(_)
                    )) * 8;
                    let flag = b.ins().iconst(types::I32, mode + traversal);
                    b.ins().call(begin, &[value, flag, depth]);
                }
                value
            }
            Op::Move(id) => {
                let values = names.read(&mut b, id);
                for (&slot, &value) in names.words(id).iter().zip(&values) {
                    let lane = b.func.dfg.value_type(value);
                    let empty = b.ins().iconst(lane, 0);
                    b.def_var(slot, empty);
                }
                with_active_owner(&mut b, ins.ty.unwrap(), &values, |b, owner| {
                    b.ins().call(transfer, &[owner, temporary]);
                });
                stack.extend(values);
                continue;
            }
            Op::NewText(id) => {
                let data = b.ins().symbol_value(types::I64, text.unwrap());
                let (offset, size) = slices[id];
                let address = b.ins().iadd_imm_s(data, offset);
                let length = b.ins().iconst(types::I32, size - 1);
                call_checked(&mut b, create, &[out, address, length, temporary], failure);
                b.ins().load(types::I64, MemFlagsData::new(), out, 0)
            }
            Op::ArrayStart(count, element) => {
                let count = b.ins().iconst(types::I32, count as i64);
                let kind = array_kind(&mut b, element.unwrap());
                call_checked(
                    &mut b,
                    arrays.as_ref().unwrap().allocate,
                    &[out, count, kind, temporary],
                    failure,
                );
                constructions.push(b.ins().load(types::I64, MemFlagsData::new(), out, 0));
                continue;
            }
            Op::ArrayElement(index) => {
                let array = *constructions.last().unwrap();
                let index = b.ins().iconst(types::I32, index as i64);
                let value = scalar_word(&mut b, stack.pop().unwrap());
                call_checked(
                    &mut b,
                    arrays.as_ref().unwrap().initialize,
                    &[array, index, value],
                    failure,
                );
                continue;
            }
            Op::ArrayEnd => constructions.pop().unwrap(),
            Op::Index => {
                let index = stack.pop().unwrap();
                let array = stack.pop().unwrap();
                call_checked(
                    &mut b,
                    arrays.as_ref().unwrap().get,
                    &[out, array, index],
                    failure,
                );
                finish_access(&mut b, 1);
                b.ins()
                    .load(native(ins.ty.unwrap()), MemFlagsData::new(), out, 0)
            }
            Op::IndexCheck => {
                let index = stack.pop().unwrap();
                let array = stack.pop().unwrap();
                call_checked(
                    &mut b,
                    arrays.as_ref().unwrap().check,
                    &[array, index],
                    failure,
                );
                indexed_target = Some((array, index));
                continue;
            }
            Op::IndexWrite => {
                let value = scalar_word(&mut b, stack.pop().unwrap());
                let (array, index) = indexed_target.take().unwrap();
                call_checked(
                    &mut b,
                    arrays.as_ref().unwrap().set,
                    &[array, index, value],
                    failure,
                );
                finish_access(&mut b, 1);
                continue;
            }
            Op::ReadElement(id) => {
                let (array, index) = element_target(&traversals, id);
                call_checked(
                    &mut b,
                    arrays.as_ref().unwrap().get,
                    &[out, array, index],
                    failure,
                );
                b.ins()
                    .load(native(ins.ty.unwrap()), MemFlagsData::new(), out, 0)
            }
            Op::WriteElement(id) | Op::InputElement(id) => {
                let (array, index) = element_target(&traversals, id);
                let value = if matches!(ins.op, Op::InputElement(_)) {
                    call_checked(&mut b, read, &[out], failure);
                    b.ins().load(types::I64, MemFlagsData::new(), out, 0)
                } else {
                    scalar_word(&mut b, stack.pop().unwrap())
                };
                call_checked(
                    &mut b,
                    arrays.as_ref().unwrap().set,
                    &[array, index, value],
                    failure,
                );
                continue;
            }
            Op::Input(id) => {
                call_checked(&mut b, read, &[out], failure);
                let v = b.ins().load(types::I64, MemFlagsData::new(), out, 0);
                b.def_var(names.word(id), v);
                continue;
            }
            Op::ReadLine(kind) | Op::ReadRequired(kind) => {
                let required = matches!(ins.op, Op::ReadRequired(_));
                let result = b.ins().stack_addr(types::I64, aggregate_out.unwrap(), 0);
                let kind_code = b.ins().iconst(
                    types::I32,
                    match kind {
                        ReadKind::Int => 0,
                        ReadKind::Bool => 1,
                        ReadKind::Text => 2,
                    },
                );
                let mode = b.ins().iconst(types::I32, i64::from(required));
                call_checked(
                    &mut b,
                    typed_read.unwrap(),
                    &[result, kind_code, mode, temporary],
                    failure,
                );
                if !required {
                    load_result_lanes(&mut b, &mut stack, result, ins.ty.unwrap(), program);
                    continue;
                }
                let payload = b.ins().load(types::I64, MemFlagsData::new(), result, 8);
                match kind {
                    ReadKind::Bool => b.ins().ireduce(types::I8, payload),
                    ReadKind::Int | ReadKind::Text => payload,
                }
            }
            Op::ReadBytes(index) => {
                let length = stack.pop().unwrap();
                let offset = stack.pop().unwrap();
                let keys = b.ins().symbol_value(types::I64, file_keys.unwrap());
                let key = b.ins().iadd_imm_s(keys, data.file_offsets[index]);
                call_checked(
                    &mut b,
                    file_read.unwrap(),
                    &[out, key, offset, length, temporary],
                    failure,
                );
                b.ins().load(types::I64, MemFlagsData::new(), out, 0)
            }
            Op::WriteBytes(index) => {
                let array = stack.pop().unwrap();
                let keys = b.ins().symbol_value(types::I64, file_keys.unwrap());
                let key = b.ins().iadd_imm_s(keys, data.file_offsets[index]);
                call_checked(&mut b, file_write.unwrap(), &[key, array], failure);
                finish_access(&mut b, 1);
                continue;
            }
            Op::Assert => {
                let condition = stack.pop().unwrap();
                let status = b.ins().iconst(types::I32, 12);
                let next = b.create_block();
                b.ins()
                    .brif(condition, next, &[], failure, &[status.into()]);
                b.seal_block(next);
                b.switch_to_block(next);
                continue;
            }
            Op::Display | Op::DisplayPart => {
                let (integer, boolean, show) = if matches!(ins.op, Op::DisplayPart) {
                    write_part.unwrap()
                } else {
                    (integer, boolean, show)
                };
                let v = stack.pop().unwrap();
                if operand_type == Some(Ty::Text) {
                    call_checked(&mut b, show, &[v], failure);
                    if !matches!(code[at - 1].op, Op::Inspect(_)) {
                        b.ins().call(release, &[v]);
                    }
                } else if b.func.dfg.value_type(v) == types::I8 {
                    let value = b.ins().uextend(types::I32, v);
                    call_checked(&mut b, boolean, &[value], failure);
                } else {
                    call_checked(&mut b, integer, &[v], failure);
                }
                continue;
            }
            Op::DisplayText(id) | Op::DisplayTextPart(id) => {
                let base = b.ins().symbol_value(types::I64, text.unwrap());
                let (offset, length) = slices[id];
                let length = length - i64::from(matches!(ins.op, Op::DisplayTextPart(_)));
                let address = b.ins().iadd_imm_s(base, offset);
                let size = b.ins().iconst(types::I32, length);
                call_checked(&mut b, write, &[address, size], failure);
                continue;
            }
            Op::Update(id) => {
                let start = stack.len() - names.words(id).len();
                if owner_operand {
                    let ty = operand_type.unwrap();
                    let old = names.read(&mut b, id);
                    with_active_owner(&mut b, ty, &old, |b, owner| {
                        b.ins().call(release, &[owner]);
                    });
                    let rank = b.ins().iadd_imm_s(base, scopes[id]);
                    with_active_owner(&mut b, ty, &stack[start..], |b, owner| {
                        b.ins().call(transfer, &[owner, rank]);
                    });
                }
                for (&variable, value) in names.words(id).iter().zip(stack.drain(start..)) {
                    b.def_var(variable, value);
                }
                continue;
            }
            Op::Neg => {
                let value = stack.pop().unwrap();
                let base = b.ins().iconst(types::I64, 0);
                let (result, flag) = b.ins().ssub_overflow(base, value);
                guard(&mut b, flag, overflow);
                result
            }
            Op::Not => b.ins().icmp_imm_s(IntCC::Equal, stack.pop().unwrap(), 0),
            Op::Bind(_) | Op::BindScalar(_) => {
                let start = stack.len() - words(operand_type.unwrap(), program);
                scopes.push(scope);
                if owner_operand {
                    let rank = b.ins().iadd_imm_s(base, scope);
                    with_active_owner(
                        &mut b,
                        operand_type.unwrap(),
                        &stack[start..],
                        |b, owner| {
                            b.ins().call(transfer, &[owner, rank]);
                        },
                    );
                }
                names.push(&mut b, &stack[start..]);
                stack.truncate(start);
                continue;
            }
            Op::Add
            | Op::Sub
            | Op::Mul
            | Op::Rem
            | Op::Div
            | Op::Eq
            | Op::Ne
            | Op::Gt
            | Op::Ge
            | Op::Lt
            | Op::Le => {
                let rhs = stack.pop().unwrap();
                let lhs = stack.pop().unwrap();
                match ins.op {
                    Op::Add | Op::Sub | Op::Mul => {
                        let (sum, flag) = match ins.op {
                            Op::Sub => b.ins().ssub_overflow(lhs, rhs),
                            Op::Mul => b.ins().smul_overflow(lhs, rhs),
                            _ => b.ins().sadd_overflow(lhs, rhs),
                        };
                        guard(&mut b, flag, overflow);
                        sum
                    }
                    Op::Div => {
                        let flag = b.ins().icmp_imm_s(IntCC::Equal, rhs, 0);
                        guard(&mut b, flag, zero);
                        let min = b.ins().icmp_imm_s(IntCC::Equal, lhs, i64::MIN);
                        let neg = b.ins().icmp_imm_s(IntCC::Equal, rhs, -1);
                        let flag = b.ins().band(min, neg);
                        guard(&mut b, flag, overflow);
                        b.ins().sdiv(lhs, rhs)
                    }
                    Op::Rem => {
                        let flag = b.ins().icmp_imm_s(IntCC::Equal, rhs, 0);
                        guard(&mut b, flag, zero);
                        // Replace -1 with 1 to avoid the native MIN / -1 trap.
                        let neg_one = b.ins().icmp_imm_s(IntCC::Equal, rhs, -1);
                        let one = b.ins().iconst(types::I64, 1);
                        let divisor = b.ins().select(neg_one, one, rhs);
                        b.ins().srem(lhs, divisor)
                    }
                    Op::Ne => b.ins().icmp(IntCC::NotEqual, lhs, rhs),
                    Op::Lt => b.ins().icmp(IntCC::SignedLessThan, lhs, rhs),
                    Op::Le => b.ins().icmp(IntCC::SignedLessThanOrEqual, lhs, rhs),
                    Op::Ge => b.ins().icmp(IntCC::SignedGreaterThanOrEqual, lhs, rhs),
                    Op::Eq => b.ins().icmp(IntCC::Equal, lhs, rhs),
                    _ => b.ins().icmp(IntCC::SignedGreaterThan, lhs, rhs),
                }
            }
            Op::LoopHead => {
                let header = b.create_block();
                let exit = b.create_block();
                b.ins().jump(header, &[]);
                b.switch_to_block(header);
                loops.push(StatementLoop {
                    opener: at,
                    scope: scope + 1,
                    header,
                    exit,
                    step: None,
                    mutable_element: false,
                });
                continue;
            }
            Op::LoopTest => {
                let exit = loops.last().unwrap().exit;
                let body = b.create_block();
                b.ins().brif(stack.pop().unwrap(), body, &[], exit, &[]);
                b.seal_block(body);
                b.switch_to_block(body);
                continue;
            }
            Op::EndLoop | Op::RepeatEnd => {
                let target = loops.pop().unwrap();
                if falls_through {
                    target.next_iteration(&mut b);
                }
                b.seal_block(target.header);
                b.seal_block(target.exit);
                b.switch_to_block(target.exit);
                falls_through = true;
                continue;
            }
            Op::RepeatStart => {
                let count = stack.pop().unwrap();
                let header = b.create_block();
                let body = b.create_block();
                let exit = b.create_block();
                let remaining = b.append_block_param(header, types::I64);
                b.ins().jump(header, &[count.into()]);
                b.switch_to_block(header);
                let more = b.ins().icmp_imm_s(IntCC::SignedGreaterThan, remaining, 0);
                b.ins().brif(more, body, &[], exit, &[]);
                b.seal_block(body);
                b.switch_to_block(body);
                loops.push(StatementLoop {
                    opener: at,
                    scope,
                    header,
                    exit,
                    step: Some((remaining, -1)),
                    mutable_element: false,
                });
                continue;
            }
            Op::ExitLoop(opener) | Op::ContinueLoop(opener) => {
                let target = loops
                    .last()
                    .filter(|target| target.opener == opener)
                    .expect("validated transfer targets the nearest statement loop");
                // Drain the iteration and every nested scope abandoned by this edge.
                if owns {
                    let rank = b.ins().iadd_imm_s(base, target.scope);
                    b.ins().call(leave, &[rank]);
                }
                finish_access(&mut b, usize::from(target.mutable_element));
                if matches!(ins.op, Op::ExitLoop(_)) {
                    b.ins().jump(target.exit, &[]);
                } else {
                    target.next_iteration(&mut b);
                }
                falls_through = false;
                continue;
            }
            Op::EachStart(binder, visible)
            | Op::EachMutableStart(binder, visible)
            | Op::SumStart(binder, visible)
            | Op::CollectStart(binder, visible, _)
            | Op::CountStart(binder, visible) => {
                let helpers = arrays.as_ref().unwrap();
                let array = stack.pop().unwrap();
                call_checked(&mut b, helpers.length, &[out, array], failure);
                let length = b.ins().load(types::I64, MemFlagsData::new(), out, 0);
                let header = b.create_block();
                let body = b.create_block();
                let exit = b.create_block();
                let index = b.append_block_param(header, types::I64);
                let result = match ins.op {
                    Op::SumStart(..) | Op::CountStart(..) => {
                        TraversalResult::Accumulator(b.append_block_param(header, types::I64))
                    }
                    Op::CollectStart(_, _, Some(element)) => {
                        let capacity = b.ins().ireduce(types::I32, length);
                        let kind = array_kind(&mut b, element);
                        call_checked(
                            &mut b,
                            collectors.as_ref().unwrap().allocate,
                            &[out, capacity, kind, temporary],
                            failure,
                        );
                        // Later calls can reuse out while this traversal holds its private owner.
                        let result = b.ins().load(types::I64, MemFlagsData::new(), out, 0);
                        TraversalResult::Collect(result)
                    }
                    Op::EachStart(..) | Op::EachMutableStart(..) => TraversalResult::Each,
                    _ => unreachable!("traversal must have a checked result kind"),
                };
                let start = b.ins().iconst(types::I64, 0);
                if matches!(result, TraversalResult::Accumulator(_)) {
                    b.ins().jump(header, &[start.into(), start.into()]);
                } else {
                    b.ins().jump(header, &[start.into()]);
                }
                b.switch_to_block(header);
                let more = b.ins().icmp(IntCC::UnsignedLessThan, index, length);
                b.ins().brif(more, body, &[], exit, &[]);
                b.seal_block(body);
                let mutable_element = matches!(ins.op, Op::EachMutableStart(..));
                if matches!(result, TraversalResult::Each) {
                    loops.push(StatementLoop {
                        opener: at,
                        scope,
                        header,
                        exit,
                        step: Some((index, 1)),
                        mutable_element,
                    });
                }
                b.switch_to_block(body);
                if mutable_element {
                    if let Some(begin) = element_hook {
                        b.ins().call(begin, &[array, index, depth]);
                    }
                    names.record_id();
                } else {
                    call_checked(&mut b, helpers.get, &[out, array, index], failure);
                    let ty = native(ins.ty.unwrap());
                    let value = b.ins().load(ty, MemFlagsData::new(), out, 0);
                    names.push(&mut b, &[value]);
                }
                scopes.push(scope);
                if visible.is_some() {
                    names.push(&mut b, &[index]);
                    scopes.push(scope);
                }
                traversals.push(Traversal {
                    header,
                    exit,
                    index,
                    result,
                    element_place: mutable_element.then_some((binder, array)),
                });
                continue;
            }
            Op::SumFilter | Op::CollectFilter => {
                let traversal = traversals.last().unwrap();
                let project = b.create_block();
                let next = b.ins().iadd_imm_s(traversal.index, 1);
                let predicate = stack.pop().unwrap();
                if let TraversalResult::Accumulator(total) = traversal.result {
                    b.ins().brif(
                        predicate,
                        project,
                        &[],
                        traversal.header,
                        &[next.into(), total.into()],
                    );
                } else {
                    b.ins()
                        .brif(predicate, project, &[], traversal.header, &[next.into()]);
                }
                b.seal_block(project);
                b.switch_to_block(project);
                continue;
            }
            Op::EachEnd | Op::SumEnd | Op::CollectEnd | Op::CountEnd => {
                let Traversal {
                    header,
                    exit,
                    index,
                    result,
                    ..
                } = traversals.pop().unwrap();
                // The body runs only below the checked, fixed array length.
                let value = match result {
                    TraversalResult::Accumulator(total) => {
                        let next = b.ins().iadd_imm_s(index, 1);
                        let value = stack.pop().unwrap();
                        let addend = if ins.op == Op::CountEnd {
                            let selected = b.create_block();
                            b.ins().brif(
                                value,
                                selected,
                                &[],
                                header,
                                &[next.into(), total.into()],
                            );
                            b.seal_block(selected);
                            b.switch_to_block(selected);
                            b.ins().iconst(types::I64, 1)
                        } else {
                            value
                        };
                        let (sum, flag) = b.ins().sadd_overflow(total, addend);
                        guard(&mut b, flag, overflow);
                        b.ins().jump(header, &[next.into(), sum.into()]);
                        Some(total)
                    }
                    TraversalResult::Collect(result) => {
                        let next = b.ins().iadd_imm_s(index, 1);
                        let value = scalar_word(&mut b, stack.pop().unwrap());
                        call_checked(
                            &mut b,
                            collectors.as_ref().unwrap().append,
                            &[result, value],
                            failure,
                        );
                        b.ins().jump(header, &[next.into()]);
                        Some(result)
                    }
                    TraversalResult::Each => {
                        let target = loops.pop().unwrap();
                        if falls_through {
                            finish_access(&mut b, usize::from(target.mutable_element));
                            target.next_iteration(&mut b);
                        }
                        None
                    }
                };
                b.seal_block(header);
                b.seal_block(exit);
                b.switch_to_block(exit);
                falls_through = true;
                if let TraversalResult::Collect(result) = result {
                    call_checked(
                        &mut b,
                        collectors.as_ref().unwrap().finish,
                        &[result],
                        failure,
                    );
                }
                finish_access(&mut b, 1);
                stack.extend(value);
                continue;
            }
            Op::Branch | Op::IfStart | Op::MatchStart(..) => {
                let match_payload =
                    matches!(ins.op, Op::MatchStart(..)).then(|| stack.pop().unwrap());
                let yes = b.create_block();
                let alternative = b.create_block();
                let join = b.create_block();
                b.ins()
                    .brif(stack.pop().unwrap(), yes, &[], alternative, &[]);
                b.seal_block(yes);
                b.seal_block(alternative);
                b.switch_to_block(yes);
                let mut owned_binder = None;
                if let Op::MatchStart(_, binder) = ins.op {
                    debug_assert_eq!(binder, scopes.len());
                    let payload = match_payload.unwrap();
                    let value = if ins.ty == Some(Ty::Bool) {
                        b.ins().ireduce(types::I8, payload)
                    } else {
                        payload
                    };
                    names.push(&mut b, &[value]);
                    scopes.push(scope);
                    if ins.ty == Some(Ty::Text) {
                        // The expression arm cannot reinstall enclosing
                        // bindings. Nested binders unwind newest first.
                        let rank = b.ins().iadd_imm_s(base, scope);
                        b.ins().call(transfer, &[value, rank]);
                        owned_binder = Some(binder);
                    }
                }
                branches.push(Branch {
                    alternative,
                    join,
                    match_payload,
                    owned_binder,
                    then_falls_through: false,
                });
                continue;
            }
            Op::Otherwise => {
                let f = branches.last_mut().unwrap();
                f.then_falls_through = falls_through;
                if falls_through {
                    b.ins().jump(f.join, &[]);
                }
                b.switch_to_block(f.alternative);
                falls_through = true;
                continue;
            }
            Op::EndIf => {
                let f = branches.pop().unwrap();
                if falls_through {
                    b.ins().jump(f.join, &[]);
                }
                b.seal_block(f.join);
                falls_through |= f.then_falls_through;
                if falls_through {
                    b.switch_to_block(f.join);
                }
                continue;
            }
            Op::Else | Op::MatchElse(_) => {
                let f = branches.last().unwrap();
                let ty = operand_type.unwrap();
                for lane in native_lanes(ty, program) {
                    b.append_block_param(f.join, lane);
                }
                if let Some(binder) = f.owned_binder {
                    // A rank drain would also free pending arguments and
                    // could free the result of this arm.
                    let owner = b.use_var(names.word(binder));
                    b.ins().call(release, &[owner]);
                }
                jump_with_value(&mut b, &mut stack, f.join, ty);
                b.switch_to_block(f.alternative);
                if let Op::MatchElse(Some(binder)) = ins.op {
                    debug_assert_eq!(binder, scopes.len());
                    names.push(&mut b, &[f.match_payload.unwrap()]);
                    scopes.push(scope);
                }
                continue;
            }
            Op::Join | Op::MatchEnd => {
                let f = branches.pop().unwrap();
                jump_with_value(&mut b, &mut stack, f.join, ins.ty.unwrap());
                b.seal_block(f.join);
                b.switch_to_block(f.join);
                stack.extend_from_slice(b.block_params(f.join));
                continue;
            }
            Op::Intrinsic(intrinsic, n) => {
                let result = ins.ty.unwrap();
                let tagged = matches!(result, Ty::Tagged(..));
                let result_out = if tagged {
                    b.ins().stack_addr(types::I64, aggregate_out.unwrap(), 0)
                } else {
                    out
                };
                let mut args = vec![result_out];
                args.extend(stack.drain(stack.len() - n..));
                if result.owned() {
                    args.push(temporary);
                }
                let callee = if let Some(&callee) = intrinsics.get(&intrinsic) {
                    callee
                } else {
                    let name = match intrinsic {
                        Intrinsic::ByteLength => "syle_byte_length",
                        Intrinsic::TextEquals => "syle_text_equals",
                        Intrinsic::Concat => "syle_concat",
                        Intrinsic::CloneText => "syle_clone_text",
                        Intrinsic::ScalarLength => "syle_scalar_length",
                        Intrinsic::CodePointAt => "syle_code_point_at",
                        Intrinsic::ReverseText => "syle_reverse_text",
                        Intrinsic::TextIndexOf => "syle_text_index_of",
                        Intrinsic::IsPalindrome => "syle_is_palindrome",
                        Intrinsic::ArrayLength => "syle_array_length",
                        Intrinsic::NewIntArray => "syle_new_int_array",
                        Intrinsic::NewBoolArray => "syle_new_bool_array",
                    };
                    let params: Vec<_> =
                        args.iter().map(|&arg| b.func.dfg.value_type(arg)).collect();
                    let callee = runtime_import(module, b.func, name, &params)?;
                    intrinsics.insert(intrinsic, callee);
                    callee
                };
                call_checked(&mut b, callee, &args, failure);
                finish_access(&mut b, intrinsic.borrowed_arguments());
                if tagged {
                    load_result_lanes(&mut b, &mut stack, result_out, result, program);
                    continue;
                }
                b.ins().load(native(result), MemFlagsData::new(), out, 0)
            }
            Op::Call(index, arity) if program.functions()[index].external.is_some() => {
                // A foreign scalar call consumes only its already evaluated operands.
                let callee = *callees
                    .entry(index)
                    .or_insert_with(|| module.declare_func_in_func(ids[index], b.func));
                let first = stack.len() - arity;
                let call = b.ins().call(callee, &stack[first..]);
                stack.truncate(first);
                b.inst_results(call)[0]
            }
            Op::Call(index, _) => {
                // Arguments are already evaluated. The depth travels by value, so siblings
                // share a budget without a mutable counter or fault-path cleanup.
                let full = b.ins().icmp_imm_s(
                    IntCC::UnsignedGreaterThanOrEqual,
                    depth,
                    crate::ir::MAX_CALL_DEPTH as i64,
                );
                guard(&mut b, full, exhausted);
                let next = b.ins().iadd_imm_s(depth, 1);
                let ty = ins.ty.unwrap();
                let result = if matches!(ty, Ty::Record(_) | Ty::Tagged(..) | Ty::OwnedTagged(_)) {
                    b.ins().stack_addr(types::I64, aggregate_out.unwrap(), 0)
                } else {
                    out
                };
                let widths: usize = program.signatures()[index]
                    .parameters
                    .iter()
                    .map(|p| words(p.ty(), program))
                    .sum();
                let mut args = vec![result, next];
                args.extend(stack.drain(stack.len() - widths..));
                let callee = *callees
                    .entry(index)
                    .or_insert_with(|| module.declare_func_in_func(ids[index], b.func));
                call_checked(&mut b, callee, &args, failure);
                load_result_lanes(&mut b, &mut stack, result, ty, program);
                continue;
            }
            Op::Return | Op::Yield => {
                // An abrupt return bypasses the normal traversal exits.
                // Incoming grants still belong to the caller until local cleanup.
                debug_assert!(
                    traversals
                        .iter()
                        .all(|t| matches!(t.result, TraversalResult::Each))
                );
                let local_accesses = traversals
                    .iter()
                    .map(|t| 1 + usize::from(t.element_place.is_some()))
                    .sum();
                finish_access(&mut b, local_accesses);
                if owner_operand {
                    // The caller immediately owns the returned temporary, even during cleanup.
                    let caller = b.ins().iadd_imm_s(base, -1);
                    with_active_owner(&mut b, operand_type.unwrap(), &stack, |b, owner| {
                        b.ins().call(transfer, &[owner, caller]);
                    });
                }
                if owns {
                    b.ins().call(leave, &[base]);
                }
                // End prepared loans exactly once at successful completion, after local cleanup.
                finish_access(&mut b, params.iter().filter(|p| p.borrowed()).count());
                for (i, value) in stack.drain(..).enumerate() {
                    b.ins().store(MemFlagsData::new(), value, out, 8 * i as i32);
                }
                let status = b.ins().iconst(types::I32, 0);
                b.ins().return_(&[status]);
                falls_through = false;
                continue;
            }
        };
        debug_assert_eq!(
            b.func.dfg.value_type(v),
            if ins.ty == Some(Ty::Bool) {
                types::I8
            } else {
                types::I64
            }
        );
        stack.push(v);
    }
    b.switch_to_block(failure);
    let status = b.block_params(failure)[0];
    b.ins().return_(&[status]);
    for (block, code) in [(overflow, 1), (zero, 2), (exhausted, 5)] {
        b.switch_to_block(block);
        let n = b.ins().iconst(types::I32, code);
        b.ins().return_(&[n]);
    }
    b.seal_all_blocks();
    b.finalize(module.target_config());
    module.define_function(id, &mut ctx)?;

    // Pinned Win64 layout includes outgoing arguments, spills and saved registers.
    // Leave room for saved RBP and the return address within one page per call.
    if owns
        || !ids.is_empty()
        || !program.records().is_empty()
        || typed_read.is_some()
        || code.iter().any(|i| {
            matches!(i.op, Op::RepeatStart | Op::BindScalar(_))
                || matches!(i.ty, Some(Ty::Tagged(..) | Ty::OwnedTagged(_)))
        })
    {
        let frame = ctx
            .compiled_code()
            .and_then(|c| c.buffer.frame_layout())
            .ok_or("missing native frame layout")?;
        if frame.frame_to_fp_offset > 3072 {
            return Err(format!(
                "native frame exceeds 3072 bytes ({} bytes)",
                frame.frame_to_fp_offset
            )
            .into());
        }
    }
    Ok(())
}
fn load_result_lanes(
    b: &mut FunctionBuilder,
    stack: &mut Vec<Value>,
    result: Value,
    ty: Ty,
    program: &Program,
) {
    for (i, lane) in native_lanes(ty, program).enumerate() {
        stack.push(
            b.ins()
                .load(lane, MemFlagsData::new(), result, 8 * i as i32),
        );
    }
}
fn jump_with_value(b: &mut FunctionBuilder, stack: &mut Vec<Value>, join: Block, ty: Ty) {
    let payload = stack.pop().unwrap();
    if matches!(ty, Ty::Tagged(..)) {
        let tag = stack.pop().unwrap();
        b.ins().jump(join, &[tag.into(), payload.into()]);
    } else {
        b.ins().jump(join, &[payload.into()]);
    }
}
fn with_active_owner(
    b: &mut FunctionBuilder,
    ty: Ty,
    values: &[Value],
    access: impl FnOnce(&mut FunctionBuilder, Value),
) {
    if matches!(ty, Ty::OwnedTagged(_)) {
        // An inactive Result payload can be any signed Int. Only the tag
        // can authorize access to the payload as a resource handle.
        let active = b.create_block();
        let done = b.create_block();
        b.ins().brif(values[0], active, &[], done, &[]);
        b.seal_block(active);
        b.switch_to_block(active);
        access(b, values[1]);
        b.ins().jump(done, &[]);
        b.seal_block(done);
        b.switch_to_block(done);
    } else {
        access(b, values[0]);
    }
}
fn scalar_word(b: &mut FunctionBuilder, value: Value) -> Value {
    if b.func.dfg.value_type(value) == types::I8 {
        b.ins().uextend(types::I64, value)
    } else {
        value
    }
}
fn array_kind(b: &mut FunctionBuilder, element: Element) -> Value {
    let kind = match element {
        Element::Int => 1,
        Element::Bool => 2,
    };
    b.ins().iconst(types::I32, kind)
}
fn call_checked(
    b: &mut FunctionBuilder,
    callee: cranelift_codegen::ir::FuncRef,
    args: &[Value],
    failure: Block,
) {
    let call = b.ins().call(callee, args);
    let status = b.inst_results(call)[0];
    let next = b.create_block();
    b.ins().brif(status, failure, &[status.into()], next, &[]);
    b.seal_block(next);
    b.switch_to_block(next);
}

fn guard(b: &mut FunctionBuilder, failed: Value, fault: Block) {
    let next = b.create_block();
    b.ins().brif(failed, fault, &[], next, &[]);
    b.seal_block(next);
    b.switch_to_block(next);
}
