//! Browser admission and execution for a validated, single-source canonical program.
use crate::ir::{Code, Instruction, Intrinsic, Op, Origin, Profile, Program, Ty};
use crate::source::{Diagnostic, Span};
use crate::{Edition, Timings, compile_edition};

pub use crate::browser_runtime::Execution;
pub const MAX_SOURCE_BYTES: usize = 32 * 1024;
pub const MAX_INPUT_BYTES: usize = 64 * 1024;
const MAX_INSTRUCTIONS: usize = 4096;
const MAX_FUNCTIONS: usize = 64;

pub enum CompileError {
    Diagnostic(Diagnostic),
    Unsupported(Diagnostic),
    Limit(&'static str),
}

pub struct BrowserProgram(Program);

pub fn compile(source: &str, edition: Edition) -> Result<BrowserProgram, CompileError> {
    if source.len() > MAX_SOURCE_BYTES {
        return Err(CompileError::Limit(
            "Source exceeds the 32 KiB browser limit.",
        ));
    }
    let program = compile_edition(
        source.as_bytes(),
        Profile::P64,
        edition,
        &mut Timings::default(),
    )
    .map_err(CompileError::Diagnostic)?;
    admit(&program)?;
    Ok(BrowserProgram(program))
}

impl BrowserProgram {
    pub fn run(&self, input: &[u8]) -> Result<Execution, &'static str> {
        if input.len() > MAX_INPUT_BYTES {
            return Err("Console input exceeds the 64 KiB browser limit.");
        }
        Ok(crate::browser_runtime::execute(&self.0, input))
    }
}

fn unsupported(span: Span, message: &'static str) -> CompileError {
    CompileError::Unsupported(Diagnostic::new("WEB001", "browser profile", span, message))
}

fn admits_type(ty: Ty) -> bool {
    matches!(ty, Ty::Int | Ty::Bool | Ty::Text | Ty::Array(_))
}

fn admit(program: &Program) -> Result<(), CompileError> {
    if program.modules().len() != 1 || !program.modules()[0].imports.is_empty() {
        return Err(unsupported(
            Span::default(),
            "Browser programs use one source file.",
        ));
    }
    if let Some(capability) = program.file_capabilities().first() {
        return Err(unsupported(
            capability.declaration,
            "File capabilities are unavailable in the browser.",
        ));
    }
    if let Some(record) = program.records().first() {
        return Err(unsupported(
            record.name,
            "Records are outside this browser profile.",
        ));
    }

    let functions = program.functions();
    let tape_len =
        program.instructions().len() + functions.iter().map(|f| f.code.len()).sum::<usize>();
    if functions.len() > MAX_FUNCTIONS || tape_len > MAX_INSTRUCTIONS {
        return Err(CompileError::Limit(
            "Program exceeds the browser instruction or function limit.",
        ));
    }

    let check = |code: &[Instruction], origins: &[Origin]| {
        for (instruction, origin) in code.iter().zip(origins) {
            if instruction.ty.is_some_and(|ty| !admits_type(ty)) || !admits_op(instruction.op) {
                return Err(unsupported(
                    origin.span,
                    "This operation or type is outside the supported browser profile.",
                ));
            }
        }
        Ok(())
    };
    check(program.instructions(), program.origins())?;
    for (function, signature) in functions.iter().zip(program.signatures()) {
        if function.external.is_some() {
            return Err(unsupported(
                function.name,
                "Native functions are unavailable in the browser.",
            ));
        }
        if function.specialization.is_some()
            || !admits_type(signature.result)
            || signature
                .parameters
                .iter()
                .any(|p| p.exclusive() || !admits_type(p.ty()))
        {
            return Err(unsupported(
                function.name,
                "This function signature is outside the supported browser profile.",
            ));
        }
        check(&function.code, &function.origins)?;
    }
    Ok(())
}

fn admits_op(op: Code) -> bool {
    matches!(
        op,
        Op::Int(_)
            | Op::Bool(_)
            | Op::Read(_)
            | Op::NewText(_)
            | Op::Move(_)
            | Op::Inspect(_)
            | Op::Loan(_)
            | Op::TraversalLoan(_)
            | Op::ArrayStart(..)
            | Op::ArrayElement(_)
            | Op::ArrayEnd
            | Op::Index
            | Op::Bind(_)
            | Op::BindScalar(_)
            | Op::Update(_)
            | Op::Input(_)
            | Op::ReadRequired(_)
            | Op::Assert
            | Op::Display
            | Op::DisplayText(_)
            | Op::DisplayPart
            | Op::DisplayTextPart(_)
            | Op::Sub
            | Op::Mul
            | Op::Rem
            | Op::Neg
            | Op::Lt
            | Op::Le
            | Op::Ge
            | Op::Ne
            | Op::Not
            | Op::Add
            | Op::Div
            | Op::Gt
            | Op::Eq
            | Op::IfStart
            | Op::Otherwise
            | Op::EndIf
            | Op::LoopHead
            | Op::LoopTest
            | Op::EndLoop
            | Op::RepeatStart
            | Op::RepeatEnd
            | Op::EachStart(..)
            | Op::EachEnd
            | Op::ExitLoop(_)
            | Op::ContinueLoop(_)
            | Op::SumStart(..)
            | Op::SumFilter
            | Op::SumEnd
            | Op::CountStart(..)
            | Op::CountEnd
            | Op::Branch
            | Op::Else
            | Op::Join
            | Op::Call(..)
            | Op::Intrinsic(
                Intrinsic::ByteLength
                    | Intrinsic::TextEquals
                    | Intrinsic::ScalarLength
                    | Intrinsic::ArrayLength,
                _,
            )
            | Op::Return
            | Op::Yield
    )
}
