use crate::source::{Diagnostic, Result, Span};
use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    ops::Range,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Profile {
    P32,
    P64,
}
impl Profile {
    pub fn fits(self, n: i64) -> bool {
        self == Self::P64 || i32::try_from(n).is_ok()
    }
    pub fn bounds(self) -> (i64, i64) {
        match self {
            Self::P32 => (i32::MIN.into(), i32::MAX.into()),
            Self::P64 => (i64::MIN, i64::MAX),
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ty {
    Int,
    Bool,
    Text,
    Array(Element),
    Record(usize),
    Tagged(TagKind, Element),
    OwnedTagged(TagKind),
}
impl Ty {
    pub fn owned(self) -> bool {
        matches!(self, Self::Text | Self::Array(_) | Self::OwnedTagged(_))
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TagKind {
    Option,
    Result,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Element {
    Int,
    Bool,
}
impl Element {
    pub fn ty(self) -> Ty {
        match self {
            Self::Int => Ty::Int,
            Self::Bool => Ty::Bool,
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContextRef {
    Result,
    Element,
    Index,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReadKind {
    Int,
    Bool,
    Text,
}
impl ReadKind {
    fn payload(self) -> Ty {
        match self {
            Self::Int => Ty::Int,
            Self::Bool => Ty::Bool,
            Self::Text => Ty::Text,
        }
    }

    fn result(self) -> Ty {
        match self {
            Self::Int => Ty::Tagged(TagKind::Result, Element::Int),
            Self::Bool => Ty::Tagged(TagKind::Result, Element::Bool),
            Self::Text => Ty::OwnedTagged(TagKind::Result),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConsoleEffect {
    Stdin,
    Stdout,
}

/// Postorder expression instructions. Branch/Else/Join delimit exactly two lazy arms.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Op<N, I, C = N> {
    Int(I),
    Bool(bool),
    Read(N),
    ReadElement(N),
    /// Parsed only. Resolution replaces this with a read of an exact binding identity.
    ContextRead(ContextRef),
    NewText(usize),
    Move(N),
    Inspect(N),
    Loan(N),
    TraversalLoan(N),
    MutableTraversalLoan(N),
    ExclusiveLoan(N),
    ReserveArray(N),
    ArrayStart(usize, Option<Element>),
    ArrayElement(usize),
    ArrayEnd,
    Index,
    IndexCheck,
    IndexWrite,
    NewRecord(N, usize),
    ReadField(N, I),
    WriteField(N, I),
    TagSome(TagKind),
    TagNone(Element),
    TagError(Element),
    TagNoneText,
    TagErrorText,
    Bind(N),
    BindScalar(N),
    Update(N),
    WriteElement(N),
    Input(N),
    InputElement(N),
    /// Read one record and yield the typed Result.
    ReadLine(ReadKind),
    /// Read one record or fail. The next operation binds the payload.
    ReadRequired(ReadKind),
    /// Consume offset and length and produce an owned array of file bytes.
    ReadBytes(N),
    /// Consume a shared loan of an Int array for a file write.
    WriteBytes(N),
    Assert,
    Display,
    DisplayText(usize),
    /// Write a value or static literal without the final statement newline.
    DisplayPart,
    DisplayTextPart(usize),
    Sub,
    Mul,
    Rem,
    Neg,
    Lt,
    Le,
    Ge,
    Ne,
    Not,
    Add,
    Div,
    Gt,
    Eq,
    IfStart,
    Otherwise,
    EndIf,
    LoopHead,
    LoopTest,
    EndLoop,
    RepeatStart,
    RepeatEnd,
    EachStart(N, Option<N>),
    EachMutableStart(N, Option<N>),
    EachEnd,
    /// Statement transfers name the nearest loop's body-local opener ordinal.
    ExitLoop(usize),
    ContinueLoop(usize),
    SumStart(N, Option<N>),
    SumFilter,
    SumEnd,
    CollectStart(N, Option<N>, Option<Element>),
    CollectFilter,
    CollectEnd,
    CountStart(N, Option<N>),
    CountEnd,
    Branch,
    Else,
    Join,
    MatchStart(TagKind, N),
    MatchElse(Option<N>),
    MatchEnd,
    Call(C, usize),
    Intrinsic(Intrinsic, usize),
    Return,
    Yield,
}
impl<N, I, C> Op<N, I, C> {
    pub fn displays_value(&self) -> bool {
        matches!(self, Self::Display | Self::DisplayPart)
    }

    /// The direct stream effect of this operation. Callers can follow call targets.
    pub fn console_effect(&self) -> Option<ConsoleEffect> {
        match self {
            Self::Input(_) | Self::InputElement(_) | Self::ReadLine(_) | Self::ReadRequired(_) => {
                Some(ConsoleEffect::Stdin)
            }
            Self::Display
            | Self::DisplayText(_)
            | Self::DisplayPart
            | Self::DisplayTextPart(_)
            | Self::Yield => Some(ConsoleEffect::Stdout),
            _ => None,
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Origin {
    pub span: Span,
    pub related: Option<Span>,
}
#[derive(Debug, Clone, Copy)]
pub struct Located<N, I, C = N> {
    pub op: Op<N, I, C>,
    pub origin: Origin,
}
#[derive(Debug, Clone, Copy)]
pub struct Callee {
    pub alias: Option<Span>,
    pub name: Span,
}
pub type Parsed = Vec<Located<Span, Span, Callee>>;
pub type Resolved = Vec<Located<usize, Span>>;
pub type Code = Op<usize, i64>;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Instruction {
    pub op: Code,
    pub ty: Option<Ty>,
}
pub const MAX_PARAMETERS: usize = 64;
pub const MAX_FOREIGN_FUNCTIONS: usize = 32;
pub const MAX_FOREIGN_PARAMETERS: usize = 8;
pub const MAX_FILE_CAPABILITIES: usize = 16;
pub const MAX_CALL_DEPTH: usize = 128;
pub const MAX_ARRAY_ELEMENTS: usize = 4096;
pub const MAX_RECORD_FIELDS: usize = 8;
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Intrinsic {
    ByteLength,
    TextEquals,
    ScalarLength,
    CodePointAt,
    ReverseText,
    TextIndexOf,
    IsPalindrome,
    Concat,
    CloneText,
    ArrayLength,
    NewIntArray,
    NewBoolArray,
}
impl Intrinsic {
    pub(crate) fn named(name: &[u8]) -> Option<Self> {
        Some(match name {
            b"byteLength" => Self::ByteLength,
            b"textEquals" => Self::TextEquals,
            b"scalarLength" => Self::ScalarLength,
            b"codePointAt" => Self::CodePointAt,
            b"reverseText" => Self::ReverseText,
            b"textIndexOf" => Self::TextIndexOf,
            b"isPalindrome" => Self::IsPalindrome,
            b"concat" => Self::Concat,
            b"clone" => Self::CloneText,
            b"length" => Self::ArrayLength,
            b"newIntArray" => Self::NewIntArray,
            b"newBoolArray" => Self::NewBoolArray,
            _ => return None,
        })
    }
    fn signature(self) -> (&'static [Parameter], Ty) {
        use Parameter::{BorrowText, Value};
        match self {
            Self::ByteLength => (&[BorrowText], Ty::Int),
            Self::TextEquals => (&[BorrowText, BorrowText], Ty::Bool),
            Self::ScalarLength => (&[BorrowText], Ty::Int),
            Self::CodePointAt => (
                &[BorrowText, Value(Ty::Int)],
                Ty::Tagged(TagKind::Option, Element::Int),
            ),
            Self::ReverseText => (&[BorrowText], Ty::Text),
            Self::TextIndexOf => (
                &[BorrowText, BorrowText],
                Ty::Tagged(TagKind::Option, Element::Int),
            ),
            Self::IsPalindrome => (&[BorrowText], Ty::Bool),
            Self::Concat => (&[BorrowText, BorrowText], Ty::Text),
            Self::CloneText => (&[BorrowText], Ty::Text),
            Self::NewIntArray => (&[Value(Ty::Int), Value(Ty::Int)], Ty::Array(Element::Int)),
            Self::NewBoolArray => (&[Value(Ty::Int), Value(Ty::Bool)], Ty::Array(Element::Bool)),
            Self::ArrayLength => unreachable!("length checks one borrowed scalar array"),
        }
    }
    pub(crate) fn arity(self) -> usize {
        if self == Self::ArrayLength {
            1
        } else {
            self.signature().0.len()
        }
    }

    pub fn borrowed_arguments(self) -> usize {
        if self == Self::ArrayLength {
            1
        } else {
            self.signature().0.iter().filter(|p| p.borrowed()).count()
        }
    }
}
/// Passing mode is part of a signature. A loan is never a storable type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Parameter {
    Value(Ty),
    BorrowText,
    BorrowArray(Element),
    BorrowMutableArray(Element),
}
impl Parameter {
    pub fn ty(self) -> Ty {
        match self {
            Self::Value(t) => t,
            Self::BorrowText => Ty::Text,
            Self::BorrowArray(element) | Self::BorrowMutableArray(element) => Ty::Array(element),
        }
    }
    pub fn owned(self) -> bool {
        matches!(self, Self::Value(ty) if ty.owned())
    }
    pub fn borrowed(self) -> bool {
        !matches!(self, Self::Value(_))
    }
    pub fn exclusive(self) -> bool {
        matches!(self, Self::BorrowMutableArray(_))
    }
}
#[derive(Debug, PartialEq, Eq)]
pub struct Signature {
    pub parameters: Vec<Parameter>,
    pub result: Ty,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Specialization {
    pub argument: Element,
    pub binder: Span,
    pub parameters: u64,
    pub result: bool,
}

impl Specialization {
    pub(crate) fn specializes(self, index: usize) -> bool {
        self.parameters & (1u64 << index) != 0
    }
}

/// The only foreign calling convention admitted by SYL-INTEROP-001.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ForeignAbi {
    WindowsX64C1,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ForeignFunction {
    pub abi: ForeignAbi,
    pub adapter: String,
    pub symbol: String,
}

pub fn adapter_name(name: &str) -> bool {
    let mut bytes = name.bytes();
    name.len() <= 48
        && bytes.next().is_some_and(|byte| byte.is_ascii_lowercase())
        && bytes.all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_')
}

pub fn foreign_symbol(symbol: &str) -> bool {
    symbol.strip_prefix("syle_ext_").is_some_and(adapter_name)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileMode {
    Input,
    Output,
}

/// A module-local authority declaration. Its span identifies the name token.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileCapability {
    pub module: usize,
    pub name: String,
    pub declaration: Span,
    pub mode: FileMode,
}

#[derive(Debug)]
pub struct Function {
    pub name: Span,
    pub module: usize,
    pub exported: bool,
    pub specialization: Option<Specialization>,
    pub external: Option<ForeignFunction>,
    pub parameters: Vec<Span>,
    pub code: Vec<Instruction>,
    pub origins: Vec<Origin>,
}
#[derive(Debug, Clone)]
pub struct Record {
    pub name: Span,
    pub fields: Vec<(Span, Element)>,
}
/// A resolved edge in the importing unit. Locations use that unit's byte offsets.
#[derive(Debug)]
pub struct Import {
    pub alias: String,
    pub target: usize,
    pub path: Span,
    pub alias_span: Span,
}
/// The table index is the module and source-file identity for this compilation.
#[derive(Debug)]
pub struct Module {
    pub source: String,
    pub source_len: usize,
    pub imports: Vec<Import>,
    pub functions: Range<usize>,
    pub records: Range<usize>,
    pub literals: Range<usize>,
    pub file_capabilities: Range<usize>,
}
impl Module {
    fn contains(&self, span: Span) -> bool {
        span.start <= span.end && span.end <= self.source_len
    }

    fn contains_type(&self, ty: Ty) -> bool {
        match ty {
            Ty::Record(id) => self.records.contains(&id),
            _ => true,
        }
    }
}

#[derive(Clone, Copy)]
enum Visit {
    New,
    Active,
    Complete(usize),
}

/// Compiler-owned package provenance. Only a verified selection and its
/// discovered graph can construct this context; historical decoders omit it.
#[derive(Debug)]
pub(crate) struct PackageContext {
    policy: crate::package::Policy,
    sources: Vec<String>,
    targets: Vec<Vec<usize>>,
}

impl PackageContext {
    pub(crate) fn new(policy: crate::package::Policy, modules: &[Module]) -> Self {
        Self {
            policy,
            sources: modules.iter().map(|m| m.source.clone()).collect(),
            targets: modules
                .iter()
                .map(|m| m.imports.iter().map(|edge| edge.target).collect())
                .collect(),
        }
    }
}

pub(crate) struct AuthorityDenial {
    pub module: usize,
    pub span: Span,
    pub message: String,
}

#[derive(Debug)]
pub struct Program {
    pub(crate) modules: Vec<Module>,
    pub(crate) records: Vec<Record>,
    pub(crate) signatures: Vec<Signature>,
    pub(crate) functions: Vec<Function>,
    pub(crate) literals: Vec<String>,
    pub(crate) file_capabilities: Vec<FileCapability>,
    pub(crate) profile: Profile,
    pub(crate) code: Vec<Instruction>,
    pub(crate) origins: Vec<Origin>,
    pub(crate) package: Option<PackageContext>,
}
impl Program {
    pub fn modules(&self) -> &[Module] {
        &self.modules
    }
    pub fn records(&self) -> &[Record] {
        &self.records
    }
    pub fn signatures(&self) -> &[Signature] {
        &self.signatures
    }
    pub fn functions(&self) -> &[Function] {
        &self.functions
    }
    pub fn literals(&self) -> &[String] {
        &self.literals
    }
    pub fn file_capabilities(&self) -> &[FileCapability] {
        &self.file_capabilities
    }
    pub fn capability_key(&self, index: usize) -> String {
        let capability = &self.file_capabilities[index];
        let module = if capability.module == 0 {
            "entry"
        } else {
            &self.modules[capability.module].source
        };
        format!("{module}::{}", capability.name)
    }
    pub fn profile(&self) -> Profile {
        self.profile
    }
    pub fn instructions(&self) -> &[Instruction] {
        &self.code
    }
    pub fn origins(&self) -> &[Origin] {
        &self.origins
    }
    pub fn validate(&self) -> std::result::Result<(), String> {
        self.validate_structure()?;
        self.validate_package_authority()
            .map_err(|denial| denial.message)
    }

    pub(crate) fn validate_structure(&self) -> std::result::Result<(), String> {
        self.validate_modules()?;
        if self.literals.iter().any(|s| {
            s.len() > crate::lexer::MAX_LITERAL_BYTES
                || s.chars()
                    .any(|c| c.is_control() && !matches!(c, '\n' | '\t'))
        }) {
            return Err("invalid literal data".into());
        }
        if self.functions.len() != self.signatures.len() {
            return Err("signature count mismatch".into());
        }
        self.validate_specializations()?;
        let mut foreign_symbols = BTreeSet::new();
        for (f, s) in self.functions.iter().zip(&self.signatures) {
            let module = &self.modules[f.module];
            let valid =
                |ty| module.contains_type(ty) && (!f.exported || !matches!(ty, Ty::Record(_)));
            if f.parameters.len() != s.parameters.len()
                || s.parameters.len() > MAX_PARAMETERS
                || !module.contains(f.name)
                || f.parameters.iter().any(|&span| !module.contains(span))
                || !valid(s.result)
                || s.parameters.iter().any(|p| !valid(p.ty()))
            {
                return Err("invalid function metadata".into());
            }
            if let Some(external) = &f.external {
                if !adapter_name(&external.adapter)
                    || !foreign_symbol(&external.symbol)
                    || f.specialization.is_some()
                    || !f.code.is_empty()
                    || !f.origins.is_empty()
                {
                    return Err("invalid external function metadata or body".into());
                }
                match external.abi {
                    ForeignAbi::WindowsX64C1 if self.profile == Profile::P64 => {}
                    ForeignAbi::WindowsX64C1 => return Err("external functions require P64".into()),
                }
                if s.result != Ty::Int
                    || s.parameters.len() > MAX_FOREIGN_PARAMETERS
                    || s.parameters.iter().any(|p| *p != Parameter::Value(Ty::Int))
                {
                    return Err("invalid external function signature".into());
                }
                if !foreign_symbols.insert(external.symbol.as_str()) {
                    return Err("duplicate external symbol".into());
                }
                if foreign_symbols.len() > MAX_FOREIGN_FUNCTIONS {
                    return Err("too many external functions".into());
                }
            } else {
                self.validate_body(f.module, &f.code, &f.origins, Some(s))?;
            }
        }
        self.validate_body(0, &self.code, &self.origins, None)
    }

    // This follows successful structural and typed-body validation. Every
    // operation counts, even in unused functions or dormant control-flow arms.
    pub(crate) fn validate_package_authority(&self) -> std::result::Result<(), AuthorityDenial> {
        let Some(context) = &self.package else {
            return Ok(());
        };
        let policy = &context.policy;
        let owner = |module: usize| policy.owner(&self.modules[module].source);
        if let Some(capability) = self.file_capabilities.first() {
            return Err(AuthorityDenial {
                module: capability.module,
                span: capability.declaration,
                message: format!(
                    "{} cannot declare file capabilities in package mode",
                    owner(capability.module).unwrap_or("project")
                ),
            });
        }
        if let Some(function) = self.functions.iter().find(|f| f.external.is_some()) {
            return Err(AuthorityDenial {
                module: function.module,
                span: function.name,
                message: format!(
                    "{} cannot declare foreign functions in package mode",
                    owner(function.module).unwrap_or("project")
                ),
            });
        }

        let direct = |op: Code| match op.console_effect() {
            Some(ConsoleEffect::Stdin) => 1,
            Some(ConsoleEffect::Stdout) => 2,
            None => 0,
        };
        let mut effects = vec![0u8; self.functions.len()];
        let mut callers = vec![Vec::new(); self.functions.len()];
        let mut pending = VecDeque::new();
        for (id, function) in self.functions.iter().enumerate() {
            for instruction in &function.code {
                effects[id] |= direct(instruction.op);
                if let Op::Call(target, _) = instruction.op {
                    callers[target].push(id);
                }
            }
            if effects[id] != 0 {
                pending.push_back(id);
            }
        }
        // Each bit can enter a function only once. Propagate it along reverse
        // call edges, including cycles, without recursive traversal.
        while let Some(target) = pending.pop_front() {
            for &caller in &callers[target] {
                let inherited = effects[caller] | effects[target];
                if inherited != effects[caller] {
                    effects[caller] = inherited;
                    pending.push_back(caller);
                }
            }
        }

        for (id, function) in self.functions.iter().enumerate() {
            let Some(owner) = owner(function.module) else {
                continue;
            };
            let denied = effects[id] & !policy.grant(owner);
            if denied == 0 {
                continue;
            }
            for (instruction, origin) in function.code.iter().zip(&function.origins) {
                let mask = match instruction.op {
                    Op::Call(target, _) => effects[target],
                    op => direct(op),
                } & denied;
                let channels = match mask {
                    1 => "stdin",
                    2 => "stdout",
                    3 => "stdin+stdout",
                    _ => continue,
                };
                return Err(AuthorityDenial {
                    module: function.module,
                    span: origin.span,
                    message: format!("package {owner} requires a root grant for {channels}"),
                });
            }
            unreachable!("computed effects have an originating operation or call");
        }
        Ok(())
    }

    fn validate_specializations(&self) -> std::result::Result<(), String> {
        let mut index = 0;
        while index < self.functions.len() {
            let function = &self.functions[index];
            let Some(int) = function.specialization else {
                index += 1;
                continue;
            };
            let bool_variant = Specialization {
                argument: Element::Bool,
                ..int
            };
            let pair = self
                .functions
                .get(index + 1)
                .ok_or("missing generic specialization")?;
            if int.argument != Element::Int
                || int.parameters == 0
                || int.binder.start == int.binder.end
                || !self.modules[function.module].contains(int.binder)
                || pair.specialization != Some(bool_variant)
                || pair.module != function.module
                || pair.name != function.name
                || pair.exported != function.exported
                || pair.parameters != function.parameters
                || pair.origins != function.origins
                || pair.code.len() != function.code.len()
                || pair.code.iter().zip(&function.code).any(|(left, right)| {
                    self.declaration_operation(left.op) != self.declaration_operation(right.op)
                })
            {
                return Err("invalid generic specialization identity".into());
            }
            let left = &self.signatures[index];
            let right = &self.signatures[index + 1];
            let arity = left.parameters.len();
            if arity > MAX_PARAMETERS
                || arity != right.parameters.len()
                || (arity < MAX_PARAMETERS && int.parameters >> arity != 0)
                || if int.result {
                    left.result != Ty::Int || right.result != Ty::Bool
                } else {
                    left.result != right.result
                }
            {
                return Err("invalid generic specialization signature".into());
            }
            for (i, (&a, &b)) in left.parameters.iter().zip(&right.parameters).enumerate() {
                let valid = if int.specializes(i) {
                    a == Parameter::Value(Ty::Int) && b == Parameter::Value(Ty::Bool)
                } else {
                    a == b
                };
                if !valid {
                    return Err("invalid generic specialization parameter".into());
                }
            }
            index += 2;
        }
        Ok(())
    }

    fn declaration_operation(&self, op: Code) -> Code {
        match op {
            // These fields are selected by typing after the source operation
            // is resolved. The other operands must agree across instances.
            Op::ArrayStart(size, _) => Op::ArrayStart(size, None),
            Op::CollectStart(id, index, _) => Op::CollectStart(id, index, None),
            Op::Call(id, count)
                if id > 0
                    && self
                        .functions
                        .get(id)
                        .and_then(|function| function.specialization)
                        .is_some_and(|variant| variant.argument == Element::Bool) =>
            {
                Op::Call(id - 1, count)
            }
            _ => op,
        }
    }

    fn validate_modules(&self) -> std::result::Result<(), String> {
        use crate::modules::{MAX_DEPTH, MAX_IMPORTS, MAX_PROJECT_BYTES, portable_path};

        if self.modules.is_empty() || self.modules.len() > MAX_IMPORTS + 1 {
            return Err("invalid module count".into());
        }
        if let Some(context) = &self.package
            && (context.sources.len() != self.modules.len()
                || context.targets.len() != self.modules.len()
                || self.modules[0].source != context.policy.entry())
        {
            return Err("invalid package graph identity".into());
        }
        if self.file_capabilities.len() > MAX_FILE_CAPABILITIES {
            return Err("too many file capability declarations".into());
        }
        let mut sources = BTreeSet::new();
        let mut bytes = 0;
        let (mut functions, mut records, mut literals, mut capabilities) = (0, 0, 0, 0);
        for (id, module) in self.modules.iter().enumerate() {
            let valid_source = if let Some(context) = &self.package {
                context.sources[id] == module.source
                    && context.policy.valid_source(&module.source)
                    && context.targets[id]
                        .iter()
                        .copied()
                        .eq(module.imports.iter().map(|edge| edge.target))
            } else {
                id == 0 || portable_path(&module.source)
            };
            if module.source.is_empty()
                || !valid_source
                || !sources.insert(module.source.as_str())
                || module.source_len > crate::source::MAX_BYTES
            {
                return Err("invalid module source identity".into());
            }
            bytes += module.source_len;
            if module.functions.start != functions
                || module.records.start != records
                || module.literals.start != literals
                || module.file_capabilities.start != capabilities
                || self.literals.get(module.literals.clone()).is_none()
            {
                return Err("invalid module table ranges".into());
            }
            let local_functions = self
                .functions
                .get(module.functions.clone())
                .ok_or("invalid module function range")?;
            if local_functions.iter().any(|f| f.module != id) {
                return Err("invalid function module identity".into());
            }
            let local_records = self
                .records
                .get(module.records.clone())
                .ok_or("invalid module record range")?;
            if local_records.iter().any(|r| {
                !module.contains(r.name)
                    || !(1..=MAX_RECORD_FIELDS).contains(&r.fields.len())
                    || r.fields.iter().any(|&(span, _)| !module.contains(span))
            }) {
                return Err("invalid record layout".into());
            }
            let local_capabilities = self
                .file_capabilities
                .get(module.file_capabilities.clone())
                .ok_or("invalid module file capability range")?;
            let mut names = BTreeSet::new();
            let mut declaration_end = 0;
            for capability in local_capabilities {
                let span = capability.declaration;
                if capability.module != id
                    || !adapter_name(&capability.name)
                    || !names.insert(capability.name.as_str())
                    || !module.contains(span)
                    || span.start < declaration_end
                    || span.end - span.start != capability.name.len()
                {
                    return Err("invalid file capability declaration".into());
                }
                declaration_end = span.end;
            }
            functions = module.functions.end;
            records = module.records.end;
            literals = module.literals.end;
            capabilities = module.file_capabilities.end;

            let mut aliases = BTreeSet::new();
            let mut targets = BTreeSet::new();
            for edge in &module.imports {
                let Some(target) = self.modules.get(edge.target) else {
                    return Err("unknown imported module identity".into());
                };
                let allowed = if let Some(context) = &self.package {
                    context.policy.allows_edge(&module.source, &target.source)
                } else {
                    module.source.rsplit_once('/').is_none_or(|(parent, _)| {
                        target
                            .source
                            .strip_prefix(parent)
                            .is_some_and(|rest| rest.starts_with('/'))
                    })
                };
                if !allowed
                    || !aliases.insert(edge.alias.as_str())
                    || !targets.insert(edge.target)
                    || !identifier(&edge.alias)
                    || !module.contains(edge.path)
                    || !module.contains(edge.alias_span)
                    || edge.path.end - edge.path.start < 7
                    || edge.alias_span.end - edge.alias_span.start != edge.alias.len()
                {
                    return Err("invalid resolved import".into());
                }
            }
        }
        if functions != self.functions.len()
            || records != self.records.len()
            || literals != self.literals.len()
            || capabilities != self.file_capabilities.len()
            || bytes > MAX_PROJECT_BYTES
        {
            return Err("invalid module table coverage".into());
        }
        let mut visited = vec![Visit::New; self.modules.len()];
        let mut next = 0;
        self.module_height(0, 0, MAX_DEPTH, &mut visited, &mut next)?;
        if next != self.modules.len() {
            return Err("unreachable module identity".into());
        }
        Ok(())
    }

    fn module_height(
        &self,
        id: usize,
        depth: usize,
        max_depth: usize,
        visited: &mut [Visit],
        next: &mut usize,
    ) -> std::result::Result<usize, String> {
        if depth > max_depth {
            return Err("module graph too deep".into());
        }
        match visited[id] {
            Visit::Active => return Err("cyclic module graph".into()),
            Visit::Complete(height) if depth + height <= max_depth => return Ok(height),
            Visit::Complete(_) => return Err("module graph too deep".into()),
            Visit::New if id != *next => return Err("invalid module discovery order".into()),
            Visit::New => {}
        }
        *next += 1;
        visited[id] = Visit::Active;
        let mut height = 0;
        for edge in &self.modules[id].imports {
            let child = self.module_height(edge.target, depth + 1, max_depth, visited, next)?;
            height = height.max(child + 1);
        }
        visited[id] = Visit::Complete(height);
        Ok(height)
    }

    fn validate_body(
        &self,
        owner: usize,
        code: &[Instruction],
        origins: &[Origin],
        signature: Option<&Signature>,
    ) -> std::result::Result<(), String> {
        let module = &self.modules[owner];
        if code.len() != origins.len()
            || origins.iter().any(|o| {
                !module.contains(o.span) || o.related.is_some_and(|span| !module.contains(span))
            })
        {
            return Err("invalid source origins".into());
        }
        let mut state = Types::new(signature);
        for (at, i) in code.iter().enumerate() {
            if let Op::DisplayText(id) | Op::DisplayTextPart(id) | Op::NewText(id) = i.op
                && !module.literals.contains(&id)
            {
                return Err("invalid literal identity".into());
            }
            if let Op::Call(target, _) = i.op {
                let function = self.functions.get(target).ok_or("unresolved call target")?;
                if function.module != owner
                    && (!function.exported
                        || !module
                            .imports
                            .iter()
                            .any(|edge| edge.target == function.module))
                {
                    return Err("inaccessible call target".into());
                }
            }
            if let Some((id, mode)) = match i.op {
                Op::ReadBytes(id) => Some((id, FileMode::Input)),
                Op::WriteBytes(id) => Some((id, FileMode::Output)),
                _ => None,
            } && (!module.file_capabilities.contains(&id)
                || self.file_capabilities[id].mode != mode)
            {
                return Err("inaccessible file capability or incorrect mode".into());
            }
            if matches!(i.op, Op::NewRecord(id, _) if !module.records.contains(&id))
                || i.ty.is_some_and(|ty| !module.contains_type(ty))
            {
                return Err("record type belongs to a different module".into());
            }
            if let Op::Int(n) = i.op
                && !self.profile.fits(n)
            {
                return Err("literal outside target".into());
            }
            if state.apply(at, i.op, &self.signatures, &self.records)? != i.ty {
                return Err("incorrect instruction type".into());
            }
        }
        state.finish()?;
        for (start, element) in state.array_types {
            if !matches!(
                code[start].op,
                Op::ArrayStart(_, Some(t)) | Op::CollectStart(_, _, Some(t)) if t == element
            ) {
                return Err("incorrect array allocation element type".into());
            }
        }
        crate::ownership::check(code, origins, signature, &state.loans, None).map_err(|e| e.message)
    }
}

fn identifier(name: &str) -> bool {
    let mut bytes = name.bytes();
    bytes
        .next()
        .is_some_and(|b| b.is_ascii_alphabetic() || b == b'_')
        && bytes.all(|b| b.is_ascii_alphanumeric() || b == b'_')
        && crate::lexer::word_kind(name.as_bytes(), true).identifier()
}

#[cfg(test)]
mod file_capability_tests {
    use super::*;
    use crate::{Edition, Timings, compile_edition, compile_project};
    use std::path::Path;

    fn compile(source: &str) -> Result<Program> {
        compile_edition(
            source.as_bytes(),
            Profile::P64,
            Edition::Evolution,
            &mut Timings::default(),
        )
    }

    #[test]
    fn file_forms_lower_to_two_ordered_operands_an_owner_and_a_shared_loan() {
        let program = compile(
            "Require input file source. Require output file to
             Function offset() returns Int Return 2 End function
             Function length() returns Int Return 3 End function
             Assert=1 Write=2 Require=3
             bytes=Read bytes from source at offset offset() up to length() End read
             Write bytes from bytes to to End write.
             Assert bytes[0] equals 128.
             Yield bytes[0] + Assert + Write + Require",
        )
        .unwrap();
        program.validate().unwrap();
        assert_eq!(program.capability_key(0), "entry::source");
        assert_eq!(program.capability_key(1), "entry::to");
        let code = program.instructions();
        let read = code.iter().position(|i| i.op == Op::ReadBytes(0)).unwrap();
        assert_eq!(code[read - 2].op, Op::Call(0, 0));
        assert_eq!(code[read - 1].op, Op::Call(1, 0));
        assert_eq!(code[read].ty, Some(Ty::Array(Element::Int)));
        assert_eq!(code[read + 1].op, Op::Bind(3));
        let write = code.iter().position(|i| i.op == Op::WriteBytes(1)).unwrap();
        assert_eq!(code[write - 1].op, Op::Loan(3));
        assert_eq!(code[write].ty, None);
        assert!(code.iter().any(|i| i.op == Op::Assert && i.ty.is_none()));
    }

    #[test]
    fn file_scope_is_the_generic_declarations_module() {
        let project = |entry: &[u8], dependency: &[u8]| {
            compile_project(
                Path::new("main.syl"),
                entry,
                Profile::P32,
                Edition::Evolution,
                &mut Timings::default(),
                |path| {
                    assert_eq!(path, "dir/worker.syl");
                    Ok(dependency.to_vec())
                },
            )
        };
        let entry = br#"Import "dir/worker.syl" as worker
            Require input file source
            Assert worker::copy(true)
            Yield worker::copy(1)"#;
        let body = b"Export Function copy<T>(value:T) returns T
             bytes=Read bytes from source at offset 0 up to 0 End read
             Return value End function";
        let error = project(entry, body).unwrap_err();
        assert_eq!(error.diagnostic.code, "H002");
        let dependency = [b"Require input file source ".as_slice(), body].concat();
        let mut program = project(entry, &dependency).unwrap();
        assert_eq!(program.capability_key(0), "entry::source");
        assert_eq!(program.capability_key(1), "dir/worker.syl::source");
        assert_eq!(program.functions.len(), 2);
        for f in program.functions() {
            assert!(f.code.iter().any(|i| i.op == Op::ReadBytes(1)));
        }
        for f in &mut program.functions {
            let read = f
                .code
                .iter_mut()
                .find(|i| i.op == Op::ReadBytes(1))
                .unwrap();
            read.op = Op::ReadBytes(0);
        }
        assert!(
            program
                .validate()
                .unwrap_err()
                .contains("inaccessible file capability")
        );
    }

    #[test]
    fn file_forms_reject_malformed_syntax_undirected_authority_and_types() {
        for (source, code) in [
            ("Require output file Target Yield 0", "H001"),
            ("Export Require input file source Yield 0", "H001"),
            ("x=0 Require input file source Yield x", "H001"),
            ("Yield 0 Require input file source", "H001"),
            ("Require input file source::other Yield 0", "H001"),
            (
                "Require input file source Require output file source Yield 0",
                "G009",
            ),
            (
                "x=Read bytes from source at 0 up to 1 End read Yield 0",
                "H001",
            ),
            (
                "x=Read bytes from source at offset 0 up to 1 End read Yield 0",
                "H002",
            ),
            (
                "Require output file source x=Read bytes from source at offset 0 up to 1 End read Yield 0",
                "H002",
            ),
            (
                "Require input file source x=Read bytes from source at offset true up to 1 End read Yield 0",
                "G005",
            ),
            (
                "Require output file target x=[true] Write bytes from x to target End write Yield 0",
                "G005",
            ),
            (
                "Require input file target x=[0] Write bytes from x to target End write Yield 0",
                "H002",
            ),
            (
                "Require output file target Write bytes from [0] to target End write Yield 0",
                "H001",
            ),
            ("Assert 1 Yield 0", "G005"),
        ] {
            assert_eq!(compile(source).unwrap_err().code, code, "{source}");
        }
    }

    #[test]
    fn file_capability_limit_counts_claims_across_the_project() {
        let mut entry = String::from("Import \"worker.syl\" as worker ");
        for i in 0..MAX_FILE_CAPABILITIES - 1 {
            entry.push_str(&format!("Require input file source{i} "));
        }
        entry.push_str("Yield 0");
        let project = |dependency: &[u8]| {
            compile_project(
                Path::new("main.syl"),
                entry.as_bytes(),
                Profile::P64,
                Edition::Evolution,
                &mut Timings::default(),
                |_| Ok(dependency.to_vec()),
            )
        };
        assert_eq!(
            project(b"Require output file dest")
                .unwrap()
                .file_capabilities()
                .len(),
            MAX_FILE_CAPABILITIES
        );
        assert_eq!(
            project(b"Require output file dest Require input file extra")
                .unwrap_err()
                .diagnostic
                .code,
            "C001"
        );
    }

    #[test]
    fn forged_file_capabilities_and_loan_operands_fail_validation() {
        let source = "Require input file source Require output file target
            bytes=Read bytes from source at offset 0 up to 1 End read
            Write bytes from bytes to target End write Yield 0";
        let forgeries: [fn(&mut Program); 6] = [
            |p| p.file_capabilities[0].module = 1,
            |p| p.file_capabilities[0].name.make_ascii_uppercase(),
            |p| p.file_capabilities[0].declaration = Span::new(0, 1),
            |p| p.file_capabilities[0].mode = FileMode::Output,
            |p| {
                p.code
                    .iter_mut()
                    .find(|i| i.op == Op::ReadBytes(0))
                    .unwrap()
                    .op = Op::ReadBytes(16)
            },
            |p| p.code.iter_mut().find(|i| i.op == Op::Loan(0)).unwrap().op = Op::Move(0),
        ];
        for (index, forge) in forgeries.into_iter().enumerate() {
            let mut program = compile(source).unwrap();
            forge(&mut program);
            assert!(program.validate().is_err(), "accepted forgery {index}");
        }
    }
}

#[cfg(test)]
mod control_flow_validation {
    use super::*;
    use crate::{Edition, Timings, compile_edition};

    fn compile(source: &str) -> Result<Program> {
        compile_edition(
            source.as_bytes(),
            Profile::P64,
            Edition::Evolution,
            &mut Timings::default(),
        )
    }

    #[test]
    fn typed_reads_bind_a_payload_or_produce_a_result_with_whole_form_origins() {
        let source = "Function text() returns Result<Text> Return Read line as Text End read End function \
                      Compute 9 End compute Read count as Int. Read flag as Bool Read word as Text \
                      Set count to 12 Set flag to false Set word to \"updated\" \
                      number=Read line as Int End read flagResult=Read line as Bool End read \
                      Display \"count=\", count, word, flag Yield the result";
        let program = compile(source).unwrap();
        program.validate().unwrap();

        let code = program.instructions();
        let required: Vec<_> = code
            .iter()
            .enumerate()
            .filter_map(|(at, i)| {
                let Op::ReadRequired(kind) = i.op else {
                    return None;
                };
                assert!(matches!(code[at + 1].op, Op::Bind(_)));
                let span = program.origins()[at].span;
                Some((kind, i.ty, &source[span.start..span.end]))
            })
            .collect();
        assert_eq!(
            required,
            [
                (ReadKind::Int, Some(Ty::Int), "Read count as Int"),
                (ReadKind::Bool, Some(Ty::Bool), "Read flag as Bool"),
                (ReadKind::Text, Some(Ty::Text), "Read word as Text"),
            ],
        );
        let function = &program.functions()[0];
        for (instructions, origins) in [
            (code, program.origins()),
            (function.code.as_slice(), function.origins.as_slice()),
        ] {
            for (instruction, origin) in instructions.iter().zip(origins) {
                if let Op::ReadLine(kind) = instruction.op {
                    assert_eq!(instruction.ty, Some(kind.result()));
                    assert_eq!(
                        &source[origin.span.start..origin.span.end],
                        format!("Read line as {kind:?} End read")
                    );
                }
            }
        }
        assert_eq!(code[code.len() - 2].op, Op::Read(0));
    }

    #[test]
    fn console_forms_preserve_contextual_uses_and_report_malformed_reads() {
        let source = "Function Read(input:Int) returns Int Return input End function \
                      input=0 Read input as=7 Let Read be 2 Display Read line=3 \
                      Display Read(line), as Yield line";
        let program = compile(source).unwrap();
        let code = program.instructions();
        assert!(code.iter().any(|i| i.op == Op::Input(0)));
        assert!(code.iter().any(|i| i.op == Op::Call(0, 1)));
        assert!(
            code.iter()
                .all(|i| !matches!(i.op, Op::ReadLine(_) | Op::ReadRequired(_)))
        );

        for (source, bad_token) in [
            ("Read name as Array Yield 0", "Array"),
            ("value=Read line as int End read Yield 0", "int"),
            ("value=Read line as Int End Read Yield 0", "Read"),
            ("value=Read line as Int Yield 0", "Yield"),
        ] {
            let error = compile(source).unwrap_err();
            assert_eq!(error.code, "G006", "{source}");
            assert_eq!(&source[error.span.start..error.span.end], bad_token);
        }
        for (source, reason) in [
            ("value=1 Read value as Int Yield 0", "G009"),
            (
                "value=1 If true then Read value as Int End if Yield 0",
                "G009",
            ),
            (
                "If true then Read value as Text End if Display value Yield 0",
                "G001",
            ),
            ("Read value as Int Yield the result", "G006"),
        ] {
            assert_eq!(compile(source).unwrap_err().code, reason, "{source}");
        }
    }

    #[test]
    fn display_parts_preserve_literal_pooling_ownership_and_tape_order() {
        let source = "Function borrowIt(value: borrow Text) returns Int \
                        Display value, (value), \"end\" Return 0 End function \
                      word=\"owned\" numbers=[2] Display \"begin\", (word), \
                        if true then 1 else 0, Sum of item for item in numbers End sum, \
                        Match result Read line as Int End read with Ok value then value \
                          Error reason then reason End match, borrowIt(word), \"end\" \
                      Display word Yield 0";
        let program = compile(source).unwrap();
        program.validate().unwrap();
        let code = program.instructions();
        let console_ops: Vec<_> = code
            .iter()
            .filter_map(|i| i.op.console_effect().map(|effect| (i.op, effect)))
            .collect();
        assert!(matches!(
            console_ops.as_slice(),
            [
                (Op::DisplayTextPart(_), ConsoleEffect::Stdout),
                (Op::DisplayPart, ConsoleEffect::Stdout),
                (Op::DisplayPart, ConsoleEffect::Stdout),
                (Op::DisplayPart, ConsoleEffect::Stdout),
                (Op::ReadLine(ReadKind::Int), ConsoleEffect::Stdin),
                (Op::DisplayPart, ConsoleEffect::Stdout),
                (Op::DisplayPart, ConsoleEffect::Stdout),
                (Op::DisplayText(_), ConsoleEffect::Stdout),
                (Op::Display, ConsoleEffect::Stdout),
                (Op::Yield, ConsoleEffect::Stdout),
            ]
        ));
        assert!(
            code.windows(2)
                .any(|w| { matches!(w[0].op, Op::Inspect(0)) && w[1].op == Op::DisplayPart })
        );
        let body = &program.functions()[0].code;
        assert_eq!(body[0].op, Op::Inspect(0));
        assert_eq!(body[1].op, Op::DisplayPart);
        assert_eq!(body[2].op, Op::Inspect(0));
        assert_eq!(body[3].op, Op::DisplayPart);
    }

    #[test]
    fn validator_checks_required_read_placement_and_display_termination() {
        for (source, from, to, ty, reason) in [
            (
                "Read value as Int Yield 0",
                Op::Bind(0),
                Op::BindScalar(0),
                None,
                "required Read must be followed by a binding",
            ),
            (
                "Yield 1+2",
                Op::Int(2),
                Op::ReadRequired(ReadKind::Int),
                Some(Ty::Int),
                "required Read needs a complete statement boundary",
            ),
            (
                "Yield if true then 1 else 0",
                Op::Int(1),
                Op::ReadRequired(ReadKind::Int),
                Some(Ty::Int),
                "required Read needs a complete statement boundary",
            ),
            (
                "While true do End while Yield 0",
                Op::Bool(true),
                Op::ReadRequired(ReadKind::Bool),
                Some(Ty::Bool),
                "loop header permits only its guard expression",
            ),
            (
                "values=[2] Yield 0",
                Op::Int(2),
                Op::ReadRequired(ReadKind::Int),
                Some(Ty::Int),
                "statement interrupts array initialization or indexed update",
            ),
            (
                "values=[1] Set values[0] to 2 Yield 0",
                Op::Int(2),
                Op::ReadRequired(ReadKind::Int),
                Some(Ty::Int),
                "statement interrupts array initialization or indexed update",
            ),
            (
                "values=[1] Yield Sum of 2 for item in values End sum",
                Op::Int(2),
                Op::ReadRequired(ReadKind::Int),
                Some(Ty::Int),
                "operation crosses an aggregation boundary",
            ),
            (
                "Display 1, 2 Yield 0",
                Op::Int(2),
                Op::ReadRequired(ReadKind::Int),
                Some(Ty::Int),
                "multi-operand Display requires a final operand in the same statement",
            ),
            (
                "If true then Display 1 End if Yield 0",
                Op::Display,
                Op::DisplayPart,
                None,
                "multi-operand Display requires a final operand in the same statement",
            ),
            (
                "While true do End while Yield 0",
                Op::LoopTest,
                Op::DisplayPart,
                None,
                "loop header permits only its guard expression",
            ),
            (
                "Display \"prefix\", 0 Yield 0",
                Op::DisplayTextPart(0),
                Op::DisplayTextPart(1),
                None,
                "invalid literal identity",
            ),
        ] {
            let mut program = compile(source).unwrap();
            let instruction = program.code.iter_mut().find(|i| i.op == from).unwrap();
            *instruction = Instruction { op: to, ty };
            assert_eq!(program.validate().unwrap_err(), reason, "{source}");
        }
    }

    #[test]
    fn nested_return_does_not_satisfy_the_final_result_requirement() {
        let mut program = compile(
            "Function f() returns Int If true then Return 1 End if Return 2 End function Yield 0",
        )
        .unwrap();
        let body = &mut program.functions[0];
        let end = body.code.len() - 2;
        body.code.truncate(end);
        body.origins.truncate(end);
        assert_eq!(program.validate().unwrap_err(), "missing final result");
    }

    #[test]
    fn rejects_returns_from_root_and_incorrect_nested_operands() {
        let mut root = compile("Yield 0").unwrap();
        root.code[1].op = Op::Return;
        assert_eq!(root.validate().unwrap_err(), "misplaced final result");

        let mut program = compile(
            "Function f() returns Int If true then Return 1 End if Return 2 End function Yield 0",
        )
        .unwrap();
        let body = &mut program.functions[0];
        let operand = body.code.iter().position(|i| i.op == Op::Int(1)).unwrap();
        let literal = body.code[operand];
        body.code[operand] = Instruction {
            op: Op::Bool(false),
            ty: Some(Ty::Bool),
        };
        assert_eq!(
            program.validate().unwrap_err(),
            "Return does not match declared result type"
        );

        let body = &mut program.functions[0];
        body.code[operand] = literal;
        body.code.insert(operand, literal);
        body.origins.insert(operand, body.origins[operand]);
        assert_eq!(program.validate().unwrap_err(), "incomplete statement");
    }

    #[test]
    fn rejects_return_inside_unfinished_typed_regions() {
        for (body, replace, error) in [
            (
                "While true do End while Return 0",
                Op::LoopTest,
                "loop header permits only its guard expression",
            ),
            (
                "Return if true then 1 else 2",
                Op::Else,
                "incomplete statement",
            ),
            (
                "values=[1] Return Sum of item for item in values End sum",
                Op::SumEnd,
                "operation crosses an aggregation boundary",
            ),
            (
                "values=[1] Return 0",
                Op::ArrayElement(0),
                "statement interrupts array initialization or indexed update",
            ),
            (
                "values=[1] Set values[0] to 2 Return 0",
                Op::IndexWrite,
                "statement interrupts array initialization or indexed update",
            ),
        ] {
            let source = format!("Function f() returns Int {body} End function Yield 0");
            let mut program = compile(&source).unwrap();
            let instruction = program.functions[0]
                .code
                .iter_mut()
                .find(|i| i.op == replace)
                .unwrap();
            *instruction = Instruction {
                op: Op::Return,
                ty: None,
            };
            assert_eq!(program.validate().unwrap_err(), error, "{replace:?}");
        }
    }

    #[test]
    fn owner_states_follow_continuing_arms_and_loop_exits() {
        for body in [
            "If ready then Return value else Display value End if Return value",
            "Repeat 1 do If ready then Return value End if End repeat Return value",
            "While ready do Return value End while Return value",
        ] {
            let source = format!(
                "Function f(value:Text,ready:Bool) returns Text {body} End function Yield 0"
            );
            compile(&source).unwrap();
        }
    }

    #[test]
    fn ownership_diagnostics_still_check_suffixes_and_back_edges() {
        for (result, body, code) in [
            (
                "Int",
                "While consume(value) do Return 1 End while Display value Return 0",
                "G015",
            ),
            (
                "Int",
                "Repeat 1 do If ready then Return 1 else Display consume(value) End if End repeat Return 0",
                "G016",
            ),
            (
                "Text",
                "If ready then Return value Display value End if Return value",
                "G015",
            ),
            (
                "Text",
                "If ready then Return value else Return value End if Return value",
                "G015",
            ),
        ] {
            let source = format!(
                "Function consume(value:Text) returns Bool Return false End function \
                 Function f(value:Text,ready:Bool) returns {result} {body} End function Yield 0"
            );
            assert_eq!(compile(&source).unwrap_err().code, code, "{body}");
        }
    }

    #[test]
    fn loop_transfer_uses_the_nearest_body_local_opener() {
        let mut program = compile(
            "values=[1] While true do Repeat 1 do For each item in values do \
             If true then Continue loop else Exit loop End if End for End repeat End while Yield 0",
        )
        .unwrap();
        let opener = |matches_op: fn(Code) -> bool| {
            program.code.iter().position(|i| matches_op(i.op)).unwrap()
        };
        let each = opener(|op| matches!(op, Op::EachStart(..)));
        let transfer = opener(|op| matches!(op, Op::ContinueLoop(_)));
        assert_eq!(program.code[transfer].op, Op::ContinueLoop(each));
        assert!(program.code.iter().any(|i| i.op == Op::ExitLoop(each)));
        program.validate().unwrap();

        for wrong in [
            opener(|op| op == Op::LoopHead),
            opener(|op| op == Op::RepeatStart),
            each - 1,
            transfer,
            usize::MAX,
        ] {
            // Replace the same operand for each independent validation.
            program.code[transfer].op = Op::ExitLoop(wrong);
            assert_eq!(
                program.validate().unwrap_err(),
                "loop transfer must target its nearest enclosing loop body"
            );
        }

        let mut function = compile(
            "Function f() returns Int Repeat 1 do Exit loop End repeat Return 1 End function \
             While false do Continue loop End while Yield f()",
        )
        .unwrap();
        let Op::ContinueLoop(root_opener) = function.code[3].op else {
            panic!("expected a root transfer");
        };
        let exit = function.functions[0]
            .code
            .iter_mut()
            .find(|i| matches!(i.op, Op::ExitLoop(_)))
            .unwrap();
        assert_ne!(exit.op, Op::ExitLoop(root_opener));
        *exit = Instruction {
            op: Op::ExitLoop(root_opener),
            ty: None,
        };
        assert_eq!(
            function.validate().unwrap_err(),
            "loop transfer must target its nearest enclosing loop body"
        );
    }

    #[test]
    fn mutable_traversal_rejects_forged_element_operations_and_grants() {
        let mut program = compile(
            "value=0 values=[1] For each mutable item at index in values do \
             Set item to item + index Read item End for Yield value",
        )
        .unwrap();
        program.validate().unwrap();

        // IDs: ordinary scalar 0, source 1, element place 2 and visible index 3.
        for (original, forged) in [
            (Op::ReadElement(2), Op::Read(2)),
            (Op::WriteElement(2), Op::Update(2)),
            (Op::InputElement(2), Op::Input(2)),
            (Op::ReadElement(2), Op::ReadElement(3)),
            (Op::WriteElement(2), Op::WriteElement(3)),
            (Op::InputElement(2), Op::InputElement(3)),
            (Op::Read(0), Op::ReadElement(2)),
            (Op::MutableTraversalLoan(1), Op::TraversalLoan(1)),
            (Op::MutableTraversalLoan(1), Op::ExclusiveLoan(1)),
        ] {
            let at = program.code.iter().position(|i| i.op == original).unwrap();
            program.code[at].op = forged;
            assert!(program.validate().is_err(), "accepted {forged:?} at {at}");
            program.code[at].op = original;
        }
    }

    #[test]
    fn mutable_traversal_rejects_incorrect_element_types() {
        let mut program = compile(
            "values=[true] For each mutable item in values do Set item to false End for Yield 0",
        )
        .unwrap();
        let literal = program
            .code
            .iter()
            .position(|i| i.op == Op::Bool(false))
            .unwrap();
        program.code[literal] = Instruction {
            op: Op::Int(1),
            ty: Some(Ty::Int),
        };
        assert_eq!(
            program.validate().unwrap_err(),
            "Set requires a replacement of the element's original type"
        );

        let write = literal + 1;
        program.code.remove(literal);
        program.origins.remove(literal);
        assert_eq!(program.code[write - 1].op, Op::WriteElement(1));
        program.code[write - 1].op = Op::InputElement(1);
        assert_eq!(
            program.validate().unwrap_err(),
            "Read requires a visible integer binding"
        );
    }

    #[test]
    fn rejects_forged_transfers_at_unfinished_typed_boundaries() {
        for (source, before, error) in [
            (
                "While true do End while Yield 0",
                Op::LoopTest,
                "loop header permits only its guard expression",
            ),
            (
                "While true do Display 1 End while Yield 0",
                Op::Display,
                "loop transfer requires a complete statement boundary",
            ),
            (
                "While true do Display if true then 1 else 2 End while Yield 0",
                Op::Int(1),
                "loop transfer requires a complete statement boundary",
            ),
            (
                "values=[1] While true do total=Sum of item for item in values End sum End while Yield 0",
                Op::SumEnd,
                "operation crosses an aggregation boundary",
            ),
            (
                "While true do values=[1] End while Yield 0",
                Op::Int(1),
                "statement interrupts array initialization or indexed update",
            ),
            (
                "values=[1] While true do Set values[0] to 2 End while Yield 0",
                Op::Int(2),
                "statement interrupts array initialization or indexed update",
            ),
            (
                "Function inspect(value:borrow Text) returns Int Return 1 End function \
                 text=\"x\" While true do Display inspect(text) End while Yield 0",
                Op::Call(0, 1),
                "loop transfer requires a complete statement boundary",
            ),
        ] {
            let mut program = compile(source).unwrap();
            let at = program.code.iter().position(|i| i.op == before).unwrap();
            let target = program.code.iter().position(|i| i.op == Op::LoopHead);
            program.code.insert(
                at,
                Instruction {
                    op: Op::ContinueLoop(target.unwrap()),
                    ty: None,
                },
            );
            program.origins.insert(at, program.origins[at]);
            assert_eq!(program.validate().unwrap_err(), error, "{source}");
        }
    }

    #[test]
    fn loop_edges_join_ordinary_exits_and_check_the_pre_guard_back_edge() {
        for (body, diagnostic) in [
            (
                "Repeat 1 do Display consume(value) Exit loop End repeat Display value Return 0",
                Some("G015"),
            ),
            (
                "Repeat 1 do Display consume(value) Exit loop End repeat Set value to \"new\" Display value Return 0",
                None,
            ),
            (
                "While consume(value) do Set value to \"restored\" Exit loop End while Display value Return 0",
                Some("G015"),
            ),
            (
                "While consume(value) do Continue loop End while Return 0",
                Some("G016"),
            ),
            (
                "While consume(value) do Set value to \"restored\" Continue loop End while Return 0",
                None,
            ),
            (
                "Repeat 1 do local=\"temp\" If ready then Exit loop else Continue loop End if End repeat Display value Return 0",
                None,
            ),
        ] {
            check_loop_ownership(body, diagnostic);
        }
    }

    #[test]
    fn loops_in_a_dormant_suffix_check_transfers_from_their_own_entry() {
        check_loop_ownership(
            "If true then Return 0 Repeat 2 do Display consume(value) Continue loop End repeat End if Return 0",
            Some("G016"),
        );
        check_loop_ownership(
            "Repeat 1 do Exit loop Repeat 2 do Display consume(value) Exit loop End repeat Display value End repeat Return 0",
            Some("G015"),
        );
    }

    #[test]
    fn dormant_transfers_neither_pollute_live_joins_nor_bypass_diagnostics() {
        for (body, diagnostic) in [
            (
                "Repeat 1 do Continue loop If ready then Display consume(value) Exit loop End if End repeat Display value Return 0",
                None,
            ),
            (
                "Repeat 1 do Exit loop If ready then Display consume(value) Continue loop End if End repeat Display value Return 0",
                None,
            ),
            (
                "Repeat 1 do If ready then Exit loop else Continue loop End if Display consume(value) Exit loop End repeat Display value Return 0",
                None,
            ),
            (
                "Repeat 1 do If ready then Return 7 Display consume(value) Exit loop End if End repeat Display value Return 0",
                None,
            ),
            (
                "Repeat 1 do Exit loop Display consume(value) Display value End repeat Return 0",
                Some("G015"),
            ),
        ] {
            check_loop_ownership(body, diagnostic);
        }

        let invalid = "values=[1] For each item in values do Continue loop Set values[0] to 2 End for Yield 0";
        assert_eq!(compile(invalid).unwrap_err().code, "G017");
        compile("values=[1] For each item in values do Exit loop End for Set values[0] to 2 Yield values[0]")
            .unwrap()
            .validate()
            .unwrap();
    }

    fn check_loop_ownership(body: &str, diagnostic: Option<&str>) {
        let source = format!(
            "Function consume(value:Text) returns Bool Return false End function \
             Function f(value:Text,ready:Bool) returns Int {body} End function Yield 0"
        );
        let program = compile(&source);
        if let Some(code) = diagnostic {
            assert_eq!(program.unwrap_err().code, code, "{body}");
        } else {
            program.unwrap().validate().unwrap();
        }
    }
}

#[cfg(test)]
mod generic_validation {
    use super::*;
    use crate::{Edition, Timings, backend, compile_edition};

    fn compile(source: &str) -> Result<Program> {
        compile_edition(
            source.as_bytes(),
            Profile::P64,
            Edition::Evolution,
            &mut Timings::default(),
        )
    }

    #[test]
    fn generic_calls_select_and_reuse_concrete_ids() {
        let program = compile(
            "Function id<T>(value:T) returns T Return value End function a=id(1) b=id(true) Yield id(a)",
        )
        .unwrap();
        assert_eq!(program.functions.len(), 2);
        let calls: Vec<_> = program
            .code
            .iter()
            .filter_map(|i| match i.op {
                Op::Call(id, _) => Some(id),
                _ => None,
            })
            .collect();
        assert_eq!(calls, [0, 1, 0]);
        assert_eq!(program.signatures[0].result, Ty::Int);
        assert_eq!(program.signatures[1].result, Ty::Bool);
    }

    #[test]
    fn generic_definitions_validate_unused_variants() {
        let err = compile("Function bad<T>(value:T) returns T Return value+1 End function Yield 0")
            .unwrap_err();
        assert_eq!(err.code, "G005");
    }

    #[test]
    fn forged_generic_metadata_cannot_lower() {
        let mut program =
            compile("Function id<T>(value:T) returns T Return value End function Yield id(1)")
                .unwrap();
        program.functions[1]
            .specialization
            .as_mut()
            .unwrap()
            .argument = Element::Int;
        assert!(program.validate().is_err());
        assert!(backend::object(&program, &mut Timings::default()).is_err());
    }

    #[test]
    fn generic_specializations_share_source_operations() {
        let mut program = compile(
            "Function other<T>(value:T) returns T Return value End function Function wrap<T>(value:T) returns Int values=[value] Display other(value) Return length(values) End function Yield wrap(true)",
        ).unwrap();
        assert!(program.validate().is_ok());
        // An origin-preserving, correctly typed substitution of another
        // operation still cannot claim provenance from the same declaration.
        let call = program.functions[3]
            .code
            .iter_mut()
            .find(|ins| ins.op == Op::Call(1, 1))
            .unwrap();
        call.op = Op::Not;
        assert!(
            program
                .validate()
                .unwrap_err()
                .contains("invalid generic specialization identity")
        );
    }
}

#[cfg(test)]
mod declarative_validation {
    use super::*;
    use crate::{Edition, Timings, backend, compile_edition};

    fn compile(source: &str) -> Program {
        compile_edition(
            source.as_bytes(),
            Profile::P64,
            Edition::Evolution,
            &mut Timings::default(),
        )
        .unwrap()
    }

    #[test]
    fn rejects_forged_declarative_storage_and_loan_boundaries() {
        let collect = "values=[1,2] out=Collect of item for item at index in values where index>0 End collect Yield length(out)";
        let program = compile(collect);
        let start = program
            .code
            .iter()
            .position(|ins| matches!(ins.op, Op::CollectStart(..)))
            .unwrap();
        let filter = program
            .code
            .iter()
            .position(|ins| ins.op == Op::CollectFilter)
            .unwrap();
        let end = program
            .code
            .iter()
            .position(|ins| ins.op == Op::CollectEnd)
            .unwrap();

        for (at, op) in [
            (start - 1, Op::Move(0)),
            (start, Op::CollectStart(1, Some(2), None)),
            (start, Op::CollectStart(1, Some(2), Some(Element::Bool))),
            (start, Op::CollectStart(2, Some(1), Some(Element::Int))),
            (filter, Op::SumFilter),
            (end, Op::CountEnd),
            (end + 2, Op::Read(1)),
        ] {
            let mut p = compile(collect);
            p.code[at].op = op;
            assert!(p.validate().is_err(), "{op:?}");
            assert!(backend::object(&p, &mut Timings::default()).is_err());
        }
    }

    #[test]
    fn rejects_forged_count_predicate_type() {
        let mut p =
            compile("values=[1] Yield Count elements for item in values where true End count");
        let at = p
            .code
            .iter()
            .position(|ins| ins.op == Op::Bool(true))
            .unwrap();
        p.code[at] = Instruction {
            op: Op::Int(1),
            ty: Some(Ty::Int),
        };
        assert_eq!(p.validate().unwrap_err(), "Count predicate requires Bool");
        assert!(backend::object(&p, &mut Timings::default()).is_err());
    }
}

#[cfg(test)]
mod repeat_validation {
    use super::*;
    use crate::{Edition, Timings, backend, compile_edition};

    fn compile(source: &str) -> Program {
        compile_edition(
            source.as_bytes(),
            Profile::P64,
            Edition::Evolution,
            &mut Timings::default(),
        )
        .unwrap()
    }

    fn position(program: &Program, op: Code) -> usize {
        program.code.iter().position(|ins| ins.op == op).unwrap()
    }

    #[test]
    fn rejects_forged_repeat_types_markers_and_binding_escape() {
        let source = "outer=9 Repeat 2 do local=3 Repeat local do Display local End repeat End repeat Yield outer";
        let program = compile(source);
        let start = position(&program, Op::RepeatStart);
        let inner_end = position(&program, Op::RepeatEnd);
        let outer_read = position(&program, Op::Read(0));

        for (at, op, ty, error) in [
            (
                start - 1,
                Op::Bool(true),
                Some(Ty::Bool),
                "Repeat count requires Int",
            ),
            (
                start,
                Op::RepeatStart,
                Some(Ty::Int),
                "incorrect instruction type",
            ),
            (
                inner_end,
                Op::EndLoop,
                None,
                "mismatched structured control-flow delimiter",
            ),
            (
                inner_end + 1,
                Op::RepeatStart,
                None,
                "expression requires an operand",
            ),
            (outer_read, Op::Read(1), Some(Ty::Int), "binding"),
        ] {
            let mut p = compile(source);
            p.code[at] = Instruction { op, ty };
            assert!(p.validate().unwrap_err().contains(error), "{op:?}");
            assert!(backend::object(&p, &mut Timings::default()).is_err());
        }
    }

    #[test]
    fn rejects_forged_repeat_crossing_an_active_region() {
        for (source, at_op, repeat, error) in [
            (
                "Yield if true then 1 else 2",
                Op::Else,
                Op::RepeatStart,
                "block delimiter interrupts an expression",
            ),
            (
                "While true do End while Yield 0",
                Op::LoopTest,
                Op::RepeatStart,
                "loop header permits only its guard expression",
            ),
            (
                "values=[1] Yield 0",
                Op::ArrayElement(0),
                Op::RepeatStart,
                "statement interrupts array initialization or indexed update",
            ),
            (
                "values=[1] Set values[0] to 1 Yield 0",
                Op::IndexWrite,
                Op::RepeatEnd,
                "statement interrupts array initialization or indexed update",
            ),
            (
                "values=[1] Yield Sum of item for item in values End sum",
                Op::SumEnd,
                Op::RepeatEnd,
                "operation crosses an aggregation boundary",
            ),
        ] {
            let mut p = compile(source);
            let at = position(&p, at_op);
            p.code[at] = Instruction {
                op: repeat,
                ty: None,
            };
            assert_eq!(p.validate().unwrap_err(), error);
            assert!(backend::object(&p, &mut Timings::default()).is_err());
        }
    }

    #[test]
    fn rejects_forged_repeat_without_owner_restoration() {
        let mut p = compile(
            "Function take(value:Text) returns Int Return 0 End function outer=\"x\" Repeat 0 do Display take(outer) Set outer to \"next\" End repeat Yield 0",
        );
        let at = position(&p, Op::Update(0));
        p.code[at].op = Op::Bind(1);
        assert!(p.validate().unwrap_err().contains("next iteration"));
        assert!(backend::object(&p, &mut Timings::default()).is_err());
    }

    #[test]
    fn rejects_forged_access_to_an_owner_consumed_by_repeat_count() {
        let mut p = compile(
            "Function take(value:Text) returns Int Return 0 End function outer=\"x\" Repeat take(outer) do End repeat Display 9 Yield 0",
        );
        let at = position(&p, Op::Int(9));
        p.code[at] = Instruction {
            op: Op::Inspect(0),
            ty: Some(Ty::Text),
        };
        assert!(p.validate().unwrap_err().contains("moved"));
        assert!(backend::object(&p, &mut Timings::default()).is_err());
    }
}

#[cfg(test)]
mod contextual_validation {
    use super::*;
    use crate::{Edition, Timings, backend, compile_edition};

    fn reject_replacement(source: &str, from: Code, to: Code, ty: Option<Ty>, reason: &str) {
        let mut program = compile_edition(
            source.as_bytes(),
            Profile::P64,
            Edition::Evolution,
            &mut Timings::default(),
        )
        .unwrap();
        let instruction = program.code.iter_mut().find(|i| i.op == from).unwrap();
        *instruction = Instruction { op: to, ty };
        assert_eq!(program.validate().unwrap_err(), reason, "{to:?}");
        assert!(backend::object(&program, &mut Timings::default()).is_err());
    }

    #[test]
    fn rejects_non_scalar_immutable_writes_and_unresolved_references() {
        let valid = "Compute 5 End compute value=0 Set value to 1 Read value Yield the result";
        for (from, to, ty, reason) in [
            (
                Op::Update(1),
                Op::Update(0),
                None,
                "Set cannot update an immutable scalar binding",
            ),
            (
                Op::Input(1),
                Op::Input(0),
                None,
                "Read cannot update an immutable scalar binding",
            ),
            (
                Op::BindScalar(0),
                Op::BindScalar(1),
                None,
                "binding identity out of order",
            ),
            (
                Op::BindScalar(0),
                Op::BindScalar(0),
                Some(Ty::Int),
                "incorrect instruction type",
            ),
            (
                Op::Read(0),
                Op::ContextRead(ContextRef::Result),
                Some(Ty::Int),
                "unresolved contextual reference",
            ),
        ] {
            reject_replacement(valid, from, to, ty, reason);
        }
        for source in [
            "value=\"owned\" Yield 0",
            "value=[1] Yield 0",
            "value=Some of(1) Yield 0",
        ] {
            reject_replacement(
                source,
                Op::Bind(0),
                Op::BindScalar(0),
                None,
                "Compute requires an Int or Bool expression",
            );
        }
    }

    #[test]
    fn rejects_reads_before_initialization_and_after_scope_exit() {
        let branched = "If true then Compute 1 End compute else Display 9 End if Yield 0";
        for (source, from, ty) in [
            (branched, Op::Int(9), Ty::Int),
            (branched, Op::Int(0), Ty::Int),
            (
                "While true do Compute 1 End compute End while Yield 0",
                Op::Bool(true),
                Ty::Bool,
            ),
            (
                "Repeat 2 do Compute 1 End compute End repeat Yield 0",
                Op::Int(0),
                Ty::Int,
            ),
        ] {
            reject_replacement(
                source,
                from,
                Op::Read(0),
                Some(ty),
                "binding is unavailable in this scope",
            );
        }
    }

    #[test]
    fn rejects_scalar_binds_interrupting_incomplete_regions() {
        for (source, from, reason) in [
            (
                "Yield if true then 1 else 2",
                Op::Else,
                "incomplete statement",
            ),
            (
                "While true do End while Yield 0",
                Op::LoopTest,
                "loop header permits only its guard expression",
            ),
            (
                "values=[1] Yield 0",
                Op::ArrayElement(0),
                "statement interrupts array initialization or indexed update",
            ),
            (
                "values=[1] Set values[0] to 1 Yield 0",
                Op::IndexWrite,
                "statement interrupts array initialization or indexed update",
            ),
            (
                "values=[1] Yield Sum of item for item in values End sum",
                Op::SumEnd,
                "operation crosses an aggregation boundary",
            ),
        ] {
            reject_replacement(source, from, Op::BindScalar(0), None, reason);
        }
    }
}

#[cfg(test)]
mod advanced_text_validation {
    use super::*;
    use crate::{Edition, Timings, backend, compile_edition};

    #[test]
    fn rejects_forged_text_intrinsic_contracts() {
        use Intrinsic::{CodePointAt, TextIndexOf};

        let source = b"input=\"abc\" position=codePointAt(input,1) Yield Match option position with Some scalar then scalar None then 0 End match";
        let compile = || {
            compile_edition(
                source,
                Profile::P64,
                Edition::Evolution,
                &mut Timings::default(),
            )
            .unwrap()
        };
        let call = compile()
            .code
            .iter()
            .position(|ins| ins.op == Op::Intrinsic(CodePointAt, 2))
            .unwrap();

        for (offset, op, ty) in [
            (
                call,
                Op::Intrinsic(CodePointAt, 1),
                Some(Ty::Tagged(TagKind::Option, Element::Int)),
            ),
            (
                call,
                Op::Intrinsic(TextIndexOf, 2),
                Some(Ty::Tagged(TagKind::Option, Element::Int)),
            ),
            (call, Op::Intrinsic(CodePointAt, 2), Some(Ty::Int)),
            (call - 2, Op::Move(0), Some(Ty::Text)),
        ] {
            let mut program = compile();
            program.code[offset] = Instruction { op, ty };
            assert!(program.validate().is_err(), "{op:?} {ty:?}");
            assert!(backend::object(&program, &mut Timings::default()).is_err());
        }
    }
}

#[cfg(test)]
mod tagged_validation {
    use super::*;
    use crate::{Edition, Timings, backend, compile_edition};

    fn compile(source: &str) -> Program {
        compile_edition(
            source.as_bytes(),
            Profile::P64,
            Edition::Evolution,
            &mut Timings::default(),
        )
        .unwrap()
    }

    #[test]
    fn rejects_forged_tag_and_match_operations() {
        let source = "choice=Failure of Bool(-2147483648) Yield Match result choice with Ok flag then if flag then 1 else 0 Error reason then reason End match";
        for (old, new) in [
            (Op::TagError(Element::Bool), Op::TagNone(Element::Bool)),
            (Op::TagError(Element::Bool), Op::TagSome(TagKind::Option)),
            (
                Op::MatchStart(TagKind::Result, 1),
                Op::MatchStart(TagKind::Option, 1),
            ),
            (
                Op::MatchStart(TagKind::Result, 1),
                Op::MatchStart(TagKind::Result, 0),
            ),
            (Op::MatchElse(Some(2)), Op::MatchElse(None)),
            (Op::MatchElse(Some(2)), Op::MatchElse(Some(1))),
            (Op::MatchElse(Some(2)), Op::Else),
            (Op::Read(2), Op::Read(1)),
            (Op::MatchEnd, Op::Join),
        ] {
            let mut bad = compile(source);
            bad.code.iter_mut().find(|ins| ins.op == old).unwrap().op = new;
            assert!(bad.validate().is_err(), "{old:?} -> {new:?}");
            assert!(backend::object(&bad, &mut Timings::default()).is_err());
        }
        let mut bad = compile(source);
        bad.code
            .iter_mut()
            .find(|ins| matches!(ins.op, Op::MatchStart(..)))
            .unwrap()
            .ty = Some(Ty::Int);
        assert!(bad.validate().is_err());

        let mut bad = compile(
            "x=Some of (1) y=Match option x with Some value then value None then 0 End match Yield y",
        );
        bad.code
            .iter_mut()
            .find(|ins| ins.op == Op::Read(2))
            .unwrap()
            .op = Op::Read(1);
        assert!(bad.validate().is_err());
    }

    #[test]
    fn rejects_forged_tagged_call_and_match_result() {
        let mut bad = compile(
            "Function id(value:Option<Int>) returns Option<Int> Return value End function x=id(Some of (3)) Yield Match option x with Some value then value None then 0 End match",
        );
        bad.signatures[0].parameters[0] =
            Parameter::Value(Ty::Tagged(TagKind::Result, Element::Int));
        assert!(bad.validate().is_err());
        assert!(backend::object(&bad, &mut Timings::default()).is_err());

        let mut bad = compile(
            "Yield Match option Some of (1) with Some value then value None then 0 End match",
        );
        bad.code
            .iter_mut()
            .find(|ins| ins.op == Op::Int(0))
            .unwrap()
            .op = Op::TagNone(Element::Int);
        assert!(bad.validate().is_err());
        assert!(backend::object(&bad, &mut Timings::default()).is_err());
    }

    #[test]
    fn rejects_forged_owned_tagged_transfers() {
        let source = "Function chooseText(first:Text,second:Text) returns Text Return first End function \
                      other=\"other\" x=Some of (\"value\") \
                      Display Match option x with Some payload then chooseText(payload,other) \
                      None then \"fallback\" End match Yield 0";
        for (old, new, reason) in [
            (Op::Move(1), Op::Read(1), "owned values cannot be copied"),
            (Op::Move(2), Op::Read(2), "owned values cannot be copied"),
            (Op::Move(0), Op::Move(2), "has already moved"),
            (
                Op::NewText(2),
                Op::Move(2),
                "binding is unavailable in this scope",
            ),
        ] {
            let mut bad = compile(source);
            bad.code.iter_mut().find(|ins| ins.op == old).unwrap().op = new;
            let message = bad.validate().unwrap_err();
            assert!(message.contains(reason), "{old:?} -> {new:?}: {message}");
            assert!(backend::object(&bad, &mut Timings::default()).is_err());
        }

        let mut bad = compile(
            "x=Some of (\"value\") y=None of Text \
             n=Match option x with Some payload then 1 None then 2 End match \
             Yield Match option y with Some payload then 3 None then n End match",
        );
        bad.code
            .iter_mut()
            .find(|ins| ins.op == Op::Move(1))
            .unwrap()
            .op = Op::Move(0);
        assert!(bad.validate().unwrap_err().contains("has already moved"));
        assert!(backend::object(&bad, &mut Timings::default()).is_err());
    }

    #[test]
    fn tagged_calls_preserve_the_generated_frame_limit() {
        let params = (0..MAX_PARAMETERS)
            .map(|i| format!("p{i}:Option<Int>"))
            .collect::<Vec<_>>()
            .join(",");
        let values = ["Some of (1)"; MAX_PARAMETERS].join(",");
        let live = ["effect(1)"; MAX_PARAMETERS - 1].join(",");
        let mut call = format!("wide({values})");
        for _ in 0..4 {
            call = format!("wide({live},{call})");
        }
        let source = format!(
            "Function wide({params}) returns Option<Int> Return p63 End function \
             Function effect(value:Int) returns Option<Int> Display value Return Some of (value) End function \
             outcome={call} Yield Match option outcome with Some value then value None then 0 End match"
        );
        let program = compile(&source);
        let error = backend::object(&program, &mut Timings::default())
            .unwrap_err()
            .to_string();
        assert!(error.contains("native frame exceeds 3072 bytes"), "{error}");
    }
}

#[cfg(test)]
mod module_validation {
    use super::*;
    use crate::{Edition, Timings, backend, compile_project};
    use std::{io, path::Path};

    fn project() -> Program {
        compile_project(
            Path::new("main.syl"),
            b"Import \"lib.syl\" as lib Yield lib::published(2)",
            Profile::P64,
            Edition::Evolution,
            &mut Timings::default(),
            |path| {
                Ok(match path {
                    "lib.syl" => b"Import \"dep.syl\" as dep Record Point(x:Int) Function hidden(x:Int) returns Int Return x End function Export Function published(x:Int) returns Int Return dep::through(hidden(x)) End function".to_vec(),
                    "dep.syl" => b"Record Point(x:Int) Export Function through(x:Int) returns Int Display \"dep\" Return x End function".to_vec(),
                    _ => return Err(io::ErrorKind::NotFound.into()),
                })
            },
        )
        .unwrap()
    }

    #[test]
    fn validator_rejects_unresolved_private_and_transitive_calls() {
        for (target, message) in [
            (0, "inaccessible call target"),
            (2, "inaccessible call target"),
            (3, "unresolved call target"),
        ] {
            let mut program = project();
            let call = program
                .code
                .iter_mut()
                .find(|instruction| matches!(instruction.op, Op::Call(..)))
                .unwrap();
            call.op = Op::Call(target, 1);
            assert_eq!(program.validate().unwrap_err(), message);
            assert!(backend::object(&program, &mut Timings::default()).is_err());
        }
    }

    #[test]
    fn validator_rejects_invalid_module_metadata() {
        let mut program = project();
        program.modules[1].imports[0].target = 0;
        assert_eq!(program.validate().unwrap_err(), "cyclic module graph");

        let mut program = project();
        program.modules[1].imports.clear();
        assert_eq!(
            program.validate().unwrap_err(),
            "unreachable module identity"
        );

        let mut program = project();
        program.functions[0].module = 2;
        assert_eq!(
            program.validate().unwrap_err(),
            "invalid function module identity"
        );

        let mut program = project();
        program.modules[0].imports[0].alias = "Let".to_owned();
        assert_eq!(program.validate().unwrap_err(), "invalid resolved import");

        let mut program = project();
        program.signatures[1].result = Ty::Record(0);
        assert_eq!(program.validate().unwrap_err(), "invalid function metadata");

        let mut program = project();
        program.signatures[0].parameters[0] = Parameter::Value(Ty::Record(1));
        assert_eq!(program.validate().unwrap_err(), "invalid function metadata");

        let mut program = project();
        program.functions[1].origins[0].span.end = usize::MAX;
        assert_eq!(program.validate().unwrap_err(), "invalid source origins");
    }
}

struct Arm {
    base: usize,
    first: Option<Ty>,
    tag: Option<TagKind>,
    locals: usize,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Region {
    Then,
    Alternative,
    LoopGuard(usize),
    LoopBody(usize),
    RepeatBody(usize),
    Each {
        opener: usize,
        producer: usize,
        access: Access,
    },
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Access {
    Shared,
    Traversal,
    MutableTraversal,
    Exclusive,
    IndexedWrite,
}
impl Access {
    pub fn shared(self) -> bool {
        matches!(self, Self::Shared | Self::Traversal)
    }
}
#[derive(Clone, Copy)]
pub(crate) struct LoanEnd {
    pub end: usize,
    pub access: Access,
}
struct ArrayBuilder {
    start: usize,
    count: usize,
    initialized: usize,
    element: Option<Element>,
    base: usize,
    arm_depth: usize,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum AggregationKind {
    Sum,
    Collect,
    Count,
}
struct Aggregation {
    kind: AggregationKind,
    producer: usize,
    binder: usize,
    index: Option<usize>,
    base: usize,
    arm_depth: usize,
    array_depth: usize,
    filtered: bool,
}
#[derive(Default)]
struct Types {
    // Map each access producer to the operation that completes that access.
    loans: BTreeMap<usize, LoanEnd>,
    arrays: Vec<ArrayBuilder>,
    array_types: Vec<(usize, Element)>,
    write: Option<(Element, usize)>,
    result: Option<Ty>,
    values: Vec<(Ty, usize)>,
    binders: Vec<Option<Ty>>,
    element_places: BTreeSet<usize>,
    immutable: BTreeSet<usize>,
    locals: Vec<usize>,
    regions: Vec<(Region, usize)>,
    arms: Vec<Arm>,
    aggregations: Vec<Aggregation>,
    required_bind: bool,
    display_open: bool,
    ended: bool,
}
impl Types {
    fn new(signature: Option<&Signature>) -> Self {
        let mut state = Self::default();
        if let Some(s) = signature {
            state.result = Some(s.result);
            state
                .binders
                .extend(s.parameters.iter().map(|p| Some(p.ty())));
        }
        state
    }
    fn take(&mut self) -> std::result::Result<(Ty, usize), &'static str> {
        let base = self
            .arms
            .last()
            .map_or(0, |f| f.base)
            .max(self.arrays.last().map_or(0, |f| f.base))
            .max(self.aggregations.last().map_or(0, |f| f.base));
        if self.values.len() <= base {
            return Err("expression requires an operand");
        }
        self.values.pop().ok_or("missing operand")
    }
    fn close_scope(&mut self, start: usize) {
        for id in self.locals.drain(start..) {
            self.binders[id] = None;
            self.immutable.remove(&id);
            self.element_places.remove(&id);
        }
    }
    fn element_type(&self, id: usize) -> std::result::Result<Ty, &'static str> {
        if !self.element_places.contains(&id) {
            return Err("element access requires a visible mutable traversal binding");
        }
        self.binders[id].ok_or("element binding is unavailable in this scope")
    }
    fn match_binding(&mut self, id: usize, ty: Ty) -> std::result::Result<Ty, &'static str> {
        if id != self.binders.len() {
            return Err("match binder identity out of order");
        }
        self.binders.push(Some(ty));
        self.locals.push(id);
        Ok(ty)
    }
    fn loan(&mut self, producer: usize, end: usize, access: Access) {
        self.loans.insert(producer, LoanEnd { end, access });
    }
    fn index(&mut self) -> std::result::Result<(Element, usize), &'static str> {
        if self.take()?.0 != Ty::Int {
            return Err("an array index requires Int");
        }
        match self.take()? {
            (Ty::Array(element), producer) => Ok((element, producer)),
            _ => Err("indexing requires a scalar array binding"),
        }
    }
    fn arguments(
        &mut self,
        at: usize,
        count: usize,
        parameters: &[Parameter],
    ) -> std::result::Result<(), &'static str> {
        if count != parameters.len() {
            return Err("incorrect function argument count");
        }
        for &parameter in parameters.iter().rev() {
            let (ty, producer) = self.take()?;
            if ty != parameter.ty() {
                return Err("argument type does not match the declared parameter type");
            }
            if parameter.exclusive() {
                self.loan(producer, at, Access::Exclusive);
            } else if parameter.borrowed() {
                self.loan(producer, at, Access::Shared);
            }
        }
        Ok(())
    }
    fn specialize_call(
        &self,
        id: usize,
        count: usize,
        signatures: &[Signature],
        variants: &[Option<Specialization>],
    ) -> std::result::Result<usize, &'static str> {
        let Some(generic) = variants.get(id).copied().flatten() else {
            return Ok(id);
        };
        if count != signatures[id].parameters.len() {
            return Err("incorrect function argument count");
        }
        let start = self
            .values
            .len()
            .checked_sub(count)
            .ok_or("missing generic arguments")?;
        let mut inferred = None;
        for (i, &(ty, _)) in self.values[start..].iter().enumerate() {
            if generic.specializes(i) {
                if !matches!(ty, Ty::Int | Ty::Bool) {
                    return Err("generic type parameter requires Int or Bool");
                }
                if inferred.replace(ty).is_some_and(|previous| previous != ty) {
                    return Err("conflicting generic argument types");
                }
            }
        }
        match inferred {
            Some(Ty::Int) => Ok(id),
            Some(Ty::Bool) => Ok(id + 1),
            _ => Err("generic type parameter cannot be inferred"),
        }
    }
    fn record(&self, id: usize, records: &[Record]) -> Option<usize> {
        match self.binders.get(id)? {
            Some(Ty::Record(layout)) if *layout < records.len() => Some(*layout),
            _ => None,
        }
    }
    fn field_type(&self, id: usize, field: i64, records: &[Record]) -> Option<Ty> {
        let layout = self.record(id, records)?;
        let index = usize::try_from(field).ok()?;
        records[layout].fields.get(index).map(|(_, ty)| ty.ty())
    }
    fn apply(
        &mut self,
        at: usize,
        op: Code,
        signatures: &[Signature],
        records: &[Record],
    ) -> std::result::Result<Option<Ty>, &'static str> {
        if self.ended {
            return Err("operation after final result");
        }
        if std::mem::take(&mut self.required_bind) && !matches!(op, Op::Bind(_)) {
            return Err("required Read must be followed by a binding");
        }
        let display = matches!(
            op,
            Op::Display | Op::DisplayText(_) | Op::DisplayPart | Op::DisplayTextPart(_)
        );
        let effect_statement = display
            || matches!(
                op,
                Op::Input(_)
                    | Op::InputElement(_)
                    | Op::ReadRequired(_)
                    | Op::WriteBytes(_)
                    | Op::Assert
            );
        let boundary = effect_statement
            || matches!(
                op,
                Op::Bind(_)
                    | Op::BindScalar(_)
                    | Op::Update(_)
                    | Op::WriteElement(_)
                    | Op::WriteField(..)
                    | Op::Yield
                    | Op::Return
                    | Op::IfStart
                    | Op::Otherwise
                    | Op::EndIf
                    | Op::LoopHead
                    | Op::LoopTest
                    | Op::EndLoop
                    | Op::RepeatStart
                    | Op::RepeatEnd
                    | Op::EachStart(..)
                    | Op::EachMutableStart(..)
                    | Op::EachEnd
                    | Op::ExitLoop(_)
                    | Op::ContinueLoop(_)
            );
        if self.display_open
            && !display
            && (boundary || matches!(op, Op::IndexCheck | Op::IndexWrite))
        {
            return Err("multi-operand Display requires a final operand in the same statement");
        }
        if boundary && (!self.arrays.is_empty() || self.write.is_some()) {
            return Err("statement interrupts array initialization or indexed update");
        }
        if let Some(aggregation) = self.aggregations.last()
            && (boundary
                || matches!(op, Op::IndexCheck | Op::IndexWrite)
                || matches!(op, Op::Else | Op::Join | Op::MatchElse(_) | Op::MatchEnd)
                    && self.arms.len() <= aggregation.arm_depth
                || matches!(op, Op::ArrayElement(_) | Op::ArrayEnd)
                    && self.arrays.len() <= aggregation.array_depth)
        {
            return Err("operation crosses an aggregation boundary");
        }
        let region = self.regions.last().map(|r| r.0);
        if matches!(region, Some(Region::LoopGuard(_)))
            && (effect_statement
                || matches!(
                    op,
                    Op::Bind(_)
                        | Op::BindScalar(_)
                        | Op::Update(_)
                        | Op::WriteElement(_)
                        | Op::WriteField(..)
                        | Op::Yield
                        | Op::Return
                        | Op::IfStart
                        | Op::LoopHead
                        | Op::RepeatStart
                        | Op::EachStart(..)
                        | Op::EachMutableStart(..)
                        | Op::ExitLoop(_)
                        | Op::ContinueLoop(_)
                        | Op::IndexCheck
                        | Op::IndexWrite
                ))
        {
            return Err("loop header permits only its guard expression");
        }
        if !self.arms.is_empty()
            && matches!(op, Op::IndexCheck | Op::IndexWrite | Op::WriteField(..))
        {
            return Err("an expression arm cannot contain a write statement");
        }
        let result = match op {
            Op::TagSome(kind) => match self.take()?.0 {
                Ty::Int => Ty::Tagged(kind, Element::Int),
                Ty::Bool => Ty::Tagged(kind, Element::Bool),
                Ty::Text => Ty::OwnedTagged(kind),
                _ => return Err("tagged success requires an Int, Bool or Text payload"),
            },
            Op::TagNone(payload) => Ty::Tagged(TagKind::Option, payload),
            Op::TagNoneText => Ty::OwnedTagged(TagKind::Option),
            Op::TagError(_) | Op::TagErrorText => {
                if self.take()?.0 != Ty::Int {
                    return Err("a failure code requires Int");
                }
                if let Op::TagError(payload) = op {
                    Ty::Tagged(TagKind::Result, payload)
                } else {
                    Ty::OwnedTagged(TagKind::Result)
                }
            }
            Op::NewRecord(id, arity) => {
                let record = records.get(id).ok_or("unknown record identity")?;
                if arity != record.fields.len() {
                    return Err("incorrect number of record constructor arguments");
                }
                for &(_, field) in record.fields.iter().rev() {
                    if self.take()?.0 != field.ty() {
                        return Err("constructor argument must match the declared field type");
                    }
                }
                Ty::Record(id)
            }
            Op::ReadField(id, field) => self
                .field_type(id, field, records)
                .ok_or("invalid record field or inaccessible record")?,
            Op::WriteField(id, field) => {
                if !self.arms.is_empty() || self.values.len() != 1 {
                    return Err("field update requires one complete replacement expression");
                }
                let expected = self
                    .field_type(id, field, records)
                    .ok_or("invalid record field or inaccessible record")?;
                if self.take()?.0 != expected {
                    return Err("replacement must match the declared field type");
                }
                return Ok(None);
            }
            Op::Call(id, n) => {
                let sig = signatures.get(id).ok_or("unknown function identity")?;
                self.arguments(at, n, &sig.parameters)?;
                sig.result
            }
            Op::Intrinsic(Intrinsic::ArrayLength, n) => {
                if n != 1 {
                    return Err("incorrect function argument count");
                }
                let (ty, producer) = self.take()?;
                if !matches!(ty, Ty::Array(_)) {
                    return Err("length requires a scalar array");
                }
                self.loan(producer, at, Access::Shared);
                Ty::Int
            }
            Op::Intrinsic(intrinsic, n) => {
                let (parameters, result) = intrinsic.signature();
                self.arguments(at, n, parameters)?;
                result
            }
            Op::Int(_) => Ty::Int,
            Op::Bool(_) => Ty::Bool,
            Op::NewText(_) => Ty::Text,
            Op::ContextRead(_) => return Err("unresolved contextual reference"),
            Op::ReadElement(id) => self.element_type(id)?,
            Op::Read(id)
            | Op::Move(id)
            | Op::Inspect(id)
            | Op::Loan(id)
            | Op::TraversalLoan(id)
            | Op::MutableTraversalLoan(id)
            | Op::ExclusiveLoan(id)
            | Op::ReserveArray(id) => {
                if self.element_places.contains(&id) {
                    return Err("mutable elements require an explicit element access");
                }
                self.binders
                    .get(id)
                    .copied()
                    .flatten()
                    .ok_or("binding is unavailable in this scope")?
            }
            Op::ArrayStart(count, _) => {
                if !(1..=MAX_ARRAY_ELEMENTS).contains(&count) {
                    return Err("invalid scalar array literal length");
                }
                self.arrays.push(ArrayBuilder {
                    start: at,
                    count,
                    initialized: 0,
                    element: None,
                    base: self.values.len(),
                    arm_depth: self.arms.len(),
                });
                return Ok(None);
            }
            Op::ArrayElement(index) => {
                let (value, _) = self.take()?;
                let element = match value {
                    Ty::Int => Element::Int,
                    Ty::Bool => Element::Bool,
                    _ => return Err("array literal elements must be Int or Bool"),
                };
                let frame = self
                    .arrays
                    .last_mut()
                    .ok_or("element outside array literal")?;
                if frame.arm_depth != self.arms.len()
                    || self.values.len() != frame.base
                    || index != frame.initialized
                    || index >= frame.count
                {
                    return Err("invalid array initialization order");
                }
                if frame.element.is_some_and(|first| first != element) {
                    return Err("array literal elements must have the same type");
                }
                frame.element = Some(element);
                frame.initialized += 1;
                return Ok(None);
            }
            Op::ArrayEnd => {
                let frame = self.arrays.pop().ok_or("end outside array literal")?;
                if frame.arm_depth != self.arms.len()
                    || self.values.len() != frame.base
                    || frame.initialized != frame.count
                {
                    return Err("incomplete array literal");
                }
                let element = frame.element.ok_or("array element type is missing")?;
                self.array_types.push((frame.start, element));
                Ty::Array(element)
            }
            Op::Index => {
                let (element, producer) = self.index()?;
                self.loan(producer, at, Access::Shared);
                element.ty()
            }
            Op::IndexCheck => {
                if !self.arms.is_empty()
                    || !self.arrays.is_empty()
                    || self.write.is_some()
                    || self.values.len() != 2
                {
                    return Err("indexed update requires a complete target");
                }
                self.write = Some(self.index()?);
                return Ok(None);
            }
            Op::IndexWrite => {
                if !self.arms.is_empty() || !self.arrays.is_empty() || self.values.len() != 1 {
                    return Err("indexed update requires a complete right-hand expression");
                }
                let (element, producer) = self
                    .write
                    .take()
                    .ok_or("indexed update lacks a checked target")?;
                if self.take()?.0 != element.ty() {
                    return Err("indexed update value must match the array element type");
                }
                self.loan(producer, at, Access::IndexedWrite);
                return Ok(None);
            }
            Op::Neg | Op::Not => {
                let expected = if op == Op::Neg { Ty::Int } else { Ty::Bool };
                if self.take()?.0 != expected {
                    return Err("incorrect unary operand type");
                }
                expected
            }
            Op::Add
            | Op::Sub
            | Op::Mul
            | Op::Rem
            | Op::Div
            | Op::Gt
            | Op::Lt
            | Op::Le
            | Op::Ge
            | Op::Ne
            | Op::Eq => {
                let (rhs, _) = self.take()?;
                let (lhs, _) = self.take()?;
                if lhs == Ty::Text {
                    return Err("Text does not support arithmetic or comparisons");
                }
                if matches!(lhs, Ty::Array(_)) {
                    return Err("arrays do not support arithmetic or comparisons");
                }
                if matches!(lhs, Ty::Record(_)) {
                    return Err("records do not support arithmetic or comparisons");
                }
                if matches!(lhs, Ty::Tagged(..) | Ty::OwnedTagged(_)) {
                    return Err("tagged values require matching before arithmetic or comparison");
                }
                if lhs != rhs || (!matches!(op, Op::Eq | Op::Ne) && lhs != Ty::Int) {
                    return Err("incompatible operands for this operator");
                }
                if matches!(op, Op::Eq | Op::Ne | Op::Gt | Op::Lt | Op::Le | Op::Ge) {
                    Ty::Bool
                } else {
                    Ty::Int
                }
            }
            Op::ReadLine(kind) => kind.result(),
            Op::ReadBytes(_) => {
                let (length, _) = self.take()?;
                let (offset, _) = self.take()?;
                if offset != Ty::Int || length != Ty::Int {
                    return Err("Read bytes requires an Int offset and length");
                }
                Ty::Array(Element::Int)
            }
            Op::WriteBytes(_) => {
                if !self.arms.is_empty() || self.values.len() != 1 {
                    return Err("Write bytes requires a complete statement");
                }
                let (value, producer) = self.take()?;
                if value != Ty::Array(Element::Int) || producer + 1 != at {
                    return Err("Write bytes requires a named Array<Int>");
                }
                self.loan(producer, at, Access::Shared);
                return Ok(None);
            }
            Op::Assert => {
                if !self.arms.is_empty() || self.values.len() != 1 {
                    return Err("Assert requires a complete statement");
                }
                if self.take()?.0 != Ty::Bool {
                    return Err("Assert requires Bool");
                }
                return Ok(None);
            }
            Op::ReadRequired(kind) => {
                if !self.arms.is_empty() || !self.values.is_empty() {
                    return Err("required Read needs a complete statement boundary");
                }
                self.required_bind = true;
                kind.payload()
            }
            Op::Input(_)
            | Op::InputElement(_)
            | Op::Display
            | Op::DisplayText(_)
            | Op::DisplayPart
            | Op::DisplayTextPart(_) => {
                if !self.arms.is_empty() || self.values.len() != usize::from(op.displays_value()) {
                    return Err("I/O requires a complete statement");
                }
                if op.displays_value() && !matches!(self.take()?.0, Ty::Int | Ty::Bool | Ty::Text) {
                    return Err("Display requires Int, Bool or Text");
                }
                if let Op::Input(id) = op {
                    if self.element_places.contains(&id) {
                        return Err("mutable elements require an explicit element access");
                    }
                    if self.immutable.contains(&id) {
                        return Err("Read cannot update an immutable scalar binding");
                    }
                    if self.binders.get(id) != Some(&Some(Ty::Int)) {
                        return Err("Read requires a visible integer binding");
                    }
                }
                if let Op::InputElement(id) = op
                    && self.element_type(id)? != Ty::Int
                {
                    return Err("Read requires a visible integer binding");
                }
                self.display_open = matches!(op, Op::DisplayPart | Op::DisplayTextPart(_));
                return Ok(None);
            }
            Op::EachStart(id, index)
            | Op::EachMutableStart(id, index)
            | Op::SumStart(id, index)
            | Op::CollectStart(id, index, _)
            | Op::CountStart(id, index) => {
                let each = matches!(op, Op::EachStart(..) | Op::EachMutableStart(..));
                let (collection, producer) = self.take()?;
                let Ty::Array(element) = collection else {
                    return Err("traversal requires a named scalar array");
                };
                if producer + 1 != at || each && (!self.arms.is_empty() || !self.values.is_empty())
                {
                    return Err("invalid traversal entry");
                }
                if id != self.binders.len() || index.is_some_and(|index| index != id + 1) {
                    return Err("iteration binding identity out of order");
                }
                if each {
                    let access = if matches!(op, Op::EachMutableStart(..)) {
                        self.element_places.insert(id);
                        Access::MutableTraversal
                    } else {
                        Access::Traversal
                    };
                    self.regions.push((
                        Region::Each {
                            opener: at,
                            producer,
                            access,
                        },
                        self.locals.len(),
                    ));
                    self.locals.push(id);
                    self.locals.extend(index);
                } else {
                    let kind = match op {
                        Op::SumStart(..) => AggregationKind::Sum,
                        Op::CollectStart(..) => AggregationKind::Collect,
                        Op::CountStart(..) => AggregationKind::Count,
                        _ => unreachable!(),
                    };
                    self.aggregations.push(Aggregation {
                        kind,
                        producer,
                        binder: id,
                        index,
                        base: self.values.len(),
                        arm_depth: self.arms.len(),
                        array_depth: self.arrays.len(),
                        filtered: false,
                    });
                }
                self.binders.push(Some(element.ty()));
                if index.is_some() {
                    self.binders.push(Some(Ty::Int));
                }
                // The annotation is the binder's scalar type. There is no stack result.
                return Ok(Some(element.ty()));
            }
            Op::EachEnd => {
                if !self.arms.is_empty() || !self.values.is_empty() {
                    return Err("traversal end interrupts an expression");
                }
                let Some((
                    Region::Each {
                        producer, access, ..
                    },
                    start,
                )) = self.regions.pop()
                else {
                    return Err("mismatched traversal terminator");
                };
                self.close_scope(start);
                self.loan(producer, at, access);
                return Ok(None);
            }
            Op::SumFilter | Op::SumEnd | Op::CollectFilter | Op::CollectEnd | Op::CountEnd => {
                let (ty, _) = self.take()?;
                let aggregation = self
                    .aggregations
                    .last_mut()
                    .ok_or("unmatched aggregation delimiter")?;
                let kind = match op {
                    Op::SumFilter | Op::SumEnd => AggregationKind::Sum,
                    Op::CollectFilter | Op::CollectEnd => AggregationKind::Collect,
                    Op::CountEnd => AggregationKind::Count,
                    _ => unreachable!(),
                };
                if kind != aggregation.kind {
                    return Err("mismatched aggregation delimiter");
                }
                if self.values.len() != aggregation.base
                    || self.arms.len() != aggregation.arm_depth
                    || self.arrays.len() != aggregation.array_depth
                {
                    return Err("aggregation operand requires one complete expression");
                }
                if matches!(op, Op::SumFilter | Op::CollectFilter) {
                    if ty != Ty::Bool || aggregation.filtered {
                        return Err(if op == Op::SumFilter {
                            "Sum filter requires one Bool expression"
                        } else {
                            "Collect filter requires one Bool expression"
                        });
                    }
                    aggregation.filtered = true;
                    return Ok(None);
                }
                let result = match (kind, ty) {
                    (AggregationKind::Sum, Ty::Int) | (AggregationKind::Count, Ty::Bool) => Ty::Int,
                    (AggregationKind::Sum, _) => return Err("Sum projection requires Int"),
                    (AggregationKind::Count, _) => return Err("Count predicate requires Bool"),
                    (AggregationKind::Collect, Ty::Int) => Ty::Array(Element::Int),
                    (AggregationKind::Collect, Ty::Bool) => Ty::Array(Element::Bool),
                    (AggregationKind::Collect, _) => {
                        return Err("Collect projection requires Int or Bool");
                    }
                };
                let aggregation = self.aggregations.pop().unwrap();
                self.binders[aggregation.binder] = None;
                if let Some(index) = aggregation.index {
                    self.binders[index] = None;
                }
                self.loan(aggregation.producer, at, Access::Traversal);
                if let Ty::Array(element) = result {
                    // The start immediately follows the named source producer.
                    self.array_types.push((aggregation.producer + 1, element));
                }
                result
            }
            Op::Bind(_)
            | Op::BindScalar(_)
            | Op::Update(_)
            | Op::WriteElement(_)
            | Op::Yield
            | Op::Return => {
                if !self.arms.is_empty() || self.values.len() != 1 {
                    return Err("incomplete statement");
                }
                let (value, _) = self.take()?;
                if let Op::Bind(id) | Op::BindScalar(id) = op {
                    if id != self.binders.len() {
                        return Err("binding identity out of order");
                    }
                    if matches!(op, Op::BindScalar(_)) {
                        if !matches!(value, Ty::Int | Ty::Bool) {
                            return Err("Compute requires an Int or Bool expression");
                        }
                        self.immutable.insert(id);
                    }
                    self.binders.push(Some(value));
                    if region.is_some() {
                        self.locals.push(id);
                    }
                } else if let Op::Update(id) = op {
                    if self.element_places.contains(&id) {
                        return Err("mutable elements require an explicit element access");
                    }
                    if self.immutable.contains(&id) {
                        return Err("Set cannot update an immutable scalar binding");
                    }
                    if self.binders.get(id) != Some(&Some(value)) {
                        return Err(
                            "Set requires a visible binding and a replacement of its original type",
                        );
                    }
                } else if let Op::WriteElement(id) = op {
                    if self.element_type(id)? != value {
                        return Err("Set requires a replacement of the element's original type");
                    }
                } else {
                    if (op == Op::Return) != self.result.is_some()
                        || op == Op::Yield && region.is_some()
                    {
                        return Err("misplaced final result");
                    }
                    if let Some(expected) = self.result {
                        if expected != value {
                            return Err("Return does not match declared result type");
                        }
                    } else if value != Ty::Int {
                        return Err("Yield requires an integer");
                    }
                    // Nested returns terminate execution but leave the lexical regions open.
                    self.ended = region.is_none();
                }
                return Ok(None);
            }
            Op::IfStart
            | Op::LoopTest
            | Op::LoopHead
            | Op::Otherwise
            | Op::EndIf
            | Op::EndLoop
            | Op::RepeatStart
            | Op::RepeatEnd => {
                if matches!(op, Op::IfStart | Op::LoopTest) && self.take()?.0 != Ty::Bool {
                    return Err("statement guard requires Bool");
                }
                if op == Op::RepeatStart && self.take()?.0 != Ty::Int {
                    return Err("Repeat count requires Int");
                }
                if !self.arms.is_empty() || !self.values.is_empty() {
                    return Err("block delimiter interrupts an expression");
                }
                match (op, region) {
                    (Op::IfStart, _) => self.regions.push((Region::Then, self.locals.len())),
                    (Op::LoopHead, _) => self
                        .regions
                        .push((Region::LoopGuard(at), self.locals.len())),
                    (Op::RepeatStart, _) => self
                        .regions
                        .push((Region::RepeatBody(at), self.locals.len())),
                    (Op::LoopTest, Some(Region::LoopGuard(opener))) => {
                        self.regions.last_mut().unwrap().0 = Region::LoopBody(opener)
                    }
                    (Op::Otherwise, Some(Region::Then)) => {
                        let (_, start) = self.regions.pop().unwrap();
                        self.close_scope(start);
                        self.regions.push((Region::Alternative, start));
                    }
                    (Op::EndIf, Some(Region::Alternative))
                    | (Op::EndLoop, Some(Region::LoopBody(_)))
                    | (Op::RepeatEnd, Some(Region::RepeatBody(_))) => {
                        let (_, start) = self.regions.pop().unwrap();
                        self.close_scope(start);
                    }
                    _ => return Err("mismatched structured control-flow delimiter"),
                }
                return Ok(None);
            }
            Op::ExitLoop(target) | Op::ContinueLoop(target) => {
                if !self.arms.is_empty() || !self.values.is_empty() {
                    return Err("loop transfer requires a complete statement boundary");
                }
                let nearest = self
                    .regions
                    .iter()
                    .rev()
                    .map(|(region, _)| *region)
                    .find(|region| !matches!(region, Region::Then | Region::Alternative));
                match nearest {
                    Some(
                        Region::LoopBody(opener)
                        | Region::RepeatBody(opener)
                        | Region::Each { opener, .. },
                    ) if opener == target => return Ok(None),
                    _ => return Err("loop transfer must target its nearest enclosing loop body"),
                }
            }
            Op::Branch => {
                if self.take()?.0 != Ty::Bool {
                    return Err("the condition requires Bool");
                }
                self.arms.push(Arm {
                    base: self.values.len(),
                    first: None,
                    tag: None,
                    locals: self.locals.len(),
                });
                return Ok(None);
            }
            Op::MatchStart(kind, binder) => {
                let (actual, payload) = match self.take()?.0 {
                    Ty::Tagged(kind, payload) => (kind, payload.ty()),
                    Ty::OwnedTagged(kind) => (kind, Ty::Text),
                    _ => return Err("match requires a tagged value"),
                };
                if kind != actual {
                    return Err("match expects its declared Option or Result family");
                }
                self.arms.push(Arm {
                    base: self.values.len(),
                    first: None,
                    tag: Some(kind),
                    locals: self.locals.len(),
                });
                return self.match_binding(binder, payload).map(Some);
            }
            Op::Else | Op::Join | Op::MatchElse(_) | Op::MatchEnd => {
                if self
                    .arrays
                    .last()
                    .is_some_and(|frame| frame.arm_depth == self.arms.len())
                {
                    return Err("array initialization cannot cross a conditional arm");
                }
                let (arm, _) = self.take()?;
                let frame = self
                    .arms
                    .last_mut()
                    .ok_or("unmatched conditional delimiter")?;
                let matched = frame.tag.is_some();
                if matched != matches!(op, Op::MatchElse(_) | Op::MatchEnd) {
                    return Err("mismatched expression delimiter");
                }
                if self.values.len() != frame.base {
                    return Err("branch must produce exactly one value");
                }
                if matched && !matches!(arm, Ty::Int | Ty::Bool | Ty::Text) {
                    return Err("match arms must produce Int, Bool or Text");
                }
                if matches!(op, Op::Else | Op::MatchElse(_)) {
                    if frame.first.replace(arm).is_some() {
                        return Err("duplicate else");
                    }
                    if let Op::MatchElse(binder) = op {
                        let start = frame.locals;
                        let error = frame.tag == Some(TagKind::Result);
                        if error != binder.is_some() {
                            return Err("only the error arm needs an Int binder");
                        }
                        self.close_scope(start);
                        return binder.map(|id| self.match_binding(id, Ty::Int)).transpose();
                    }
                    return Ok(None);
                }
                if !matched && arm == Ty::Text {
                    return Err("Text conditional results are unsupported. Use If and Set instead");
                }
                if matches!(arm, Ty::OwnedTagged(_)) {
                    return Err(
                        "owned tagged conditional results are unsupported. Use If and Set instead",
                    );
                }
                if matches!(arm, Ty::Array(_)) {
                    return Err(
                        "array conditional results are unsupported. Use If and Set instead",
                    );
                }
                if matches!(arm, Ty::Record(_)) {
                    return Err(
                        "record conditional results are unsupported. Use If and Set instead",
                    );
                }
                if frame.first != Some(arm) {
                    return Err(if matched {
                        "match arms must have the same type"
                    } else {
                        "conditional branches must have the same type"
                    });
                }
                let start = frame.locals;
                if matched {
                    self.close_scope(start);
                }
                self.arms.pop();
                arm
            }
        };
        self.values.push((result, at));
        Ok(Some(result))
    }
    fn finish(&self) -> std::result::Result<(), String> {
        if self.ended
            && self.regions.is_empty()
            && self.arms.is_empty()
            && self.values.is_empty()
            && self.arrays.is_empty()
            && self.aggregations.is_empty()
            && self.write.is_none()
            && !self.required_bind
            && !self.display_open
        {
            Ok(())
        } else {
            Err("missing final result".into())
        }
    }
}
pub(crate) fn typecheck(
    bytes: &[u8],
    ops: Resolved,
    profile: Profile,
    call_types: (&[Signature], &[Option<Specialization>]),
    signature: Option<&Signature>,
    parameters: &[Span],
    records: &[Record],
) -> Result<(Vec<Instruction>, Vec<Origin>)> {
    let (signatures, variants) = call_types;
    let mut state = Types::new(signature);
    let mut code = Vec::with_capacity(ops.len());
    let mut origins = Vec::with_capacity(ops.len());
    for e in ops {
        let op = match e.op {
            Op::Int(s) => {
                let n = std::str::from_utf8(&bytes[s.start..s.end])
                    .ok()
                    .and_then(|v| v.parse::<i64>().ok())
                    .filter(|&v| profile.fits(v))
                    .ok_or_else(|| {
                        let (lo, hi) = profile.bounds();
                        Diagnostic::new(
                            "G008",
                            "typing",
                            s,
                            format!("literal outside {profile:?} range [{lo}, {hi}]"),
                        )
                    })?;
                Op::Int(n)
            }
            Op::Sub => Op::Sub,
            Op::Mul => Op::Mul,
            Op::Rem => Op::Rem,
            Op::Neg => Op::Neg,
            Op::Lt => Op::Lt,
            Op::Le => Op::Le,
            Op::Ge => Op::Ge,
            Op::Ne => Op::Ne,
            Op::Not => Op::Not,
            Op::Update(n) if state.element_places.contains(&n) => Op::WriteElement(n),
            Op::Update(n) => Op::Update(n),
            Op::Input(n) if state.element_places.contains(&n) => Op::InputElement(n),
            Op::Input(n) => Op::Input(n),
            Op::ReadLine(kind) => Op::ReadLine(kind),
            Op::ReadRequired(kind) => Op::ReadRequired(kind),
            Op::ReadBytes(id) => Op::ReadBytes(id),
            Op::WriteBytes(id) => Op::WriteBytes(id),
            Op::Assert => Op::Assert,
            Op::NewText(id) => Op::NewText(id),
            Op::ArrayStart(n, ty) => Op::ArrayStart(n, ty),
            Op::ArrayElement(i) => Op::ArrayElement(i),
            Op::ArrayEnd => Op::ArrayEnd,
            Op::Index => Op::Index,
            Op::IndexCheck => Op::IndexCheck,
            Op::IndexWrite => Op::IndexWrite,
            Op::NewRecord(id, n) => Op::NewRecord(id, n),
            Op::TagSome(kind) => Op::TagSome(kind),
            Op::TagNone(payload) => Op::TagNone(payload),
            Op::TagError(payload) => Op::TagError(payload),
            Op::TagNoneText => Op::TagNoneText,
            Op::TagErrorText => Op::TagErrorText,
            Op::ReadField(id, name) | Op::WriteField(id, name) => {
                let layout = state.record(id, records).ok_or_else(|| {
                    Diagnostic::new(
                        "G005",
                        "typing",
                        name,
                        "field access requires a record binding",
                    )
                })?;
                let field = records[layout]
                    .fields
                    .iter()
                    .position(|(span, _)| {
                        bytes[span.start..span.end] == bytes[name.start..name.end]
                    })
                    .ok_or_else(|| {
                        Diagnostic::new(
                            "G001",
                            "resolution",
                            name,
                            "unknown field of this record type",
                        )
                    })?;
                if matches!(e.op, Op::ReadField(..)) {
                    Op::ReadField(id, field as i64)
                } else {
                    Op::WriteField(id, field as i64)
                }
            }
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
                unreachable!("access kind follows typing")
            }
            Op::Display => Op::Display,
            Op::DisplayText(id) => Op::DisplayText(id),
            Op::DisplayPart => Op::DisplayPart,
            Op::DisplayTextPart(id) => Op::DisplayTextPart(id),
            Op::Read(n) if state.element_places.contains(&n) => Op::ReadElement(n),
            Op::Read(n) => Op::Read(n),
            Op::ContextRead(_) => unreachable!("contextual references resolve to binding reads"),
            Op::Bind(n) => Op::Bind(n),
            Op::BindScalar(n) => Op::BindScalar(n),
            Op::Bool(b) => Op::Bool(b),
            Op::Add => Op::Add,
            Op::Div => Op::Div,
            Op::Gt => Op::Gt,
            Op::Eq => Op::Eq,
            Op::Branch => Op::Branch,
            Op::Else => Op::Else,
            Op::Join => Op::Join,
            Op::MatchStart(kind, binder) => Op::MatchStart(kind, binder),
            Op::MatchElse(binder) => Op::MatchElse(binder),
            Op::MatchEnd => Op::MatchEnd,
            Op::IfStart => Op::IfStart,
            Op::Otherwise => Op::Otherwise,
            Op::EndIf => Op::EndIf,
            Op::LoopHead => Op::LoopHead,
            Op::LoopTest => Op::LoopTest,
            Op::EndLoop => Op::EndLoop,
            Op::RepeatStart => Op::RepeatStart,
            Op::RepeatEnd => Op::RepeatEnd,
            Op::EachStart(id, index) => Op::EachStart(id, index),
            Op::EachMutableStart(id, index) => Op::EachMutableStart(id, index),
            Op::EachEnd => Op::EachEnd,
            Op::ExitLoop(target) => Op::ExitLoop(target),
            Op::ContinueLoop(target) => Op::ContinueLoop(target),
            Op::SumStart(id, index) => Op::SumStart(id, index),
            Op::SumFilter => Op::SumFilter,
            Op::SumEnd => Op::SumEnd,
            Op::CollectStart(id, index, element) => Op::CollectStart(id, index, element),
            Op::CollectFilter => Op::CollectFilter,
            Op::CollectEnd => Op::CollectEnd,
            Op::CountStart(id, index) => Op::CountStart(id, index),
            Op::CountEnd => Op::CountEnd,
            Op::Call(id, n) => Op::Call(
                state
                    .specialize_call(id, n, signatures, variants)
                    .map_err(|message| Diagnostic::new("G005", "typing", e.origin.span, message))?,
                n,
            ),
            Op::Intrinsic(intrinsic, n) => Op::Intrinsic(intrinsic, n),
            Op::Return => Op::Return,
            Op::Yield => Op::Yield,
        };
        let ty = state
            .apply(code.len(), op, signatures, records)
            .map_err(|msg| {
                // A normalized logical join retains the original operator and RHS spans.
                if op == Op::Join
                    && let Some(operator) = e.origin.related
                {
                    return Diagnostic::new(
                        "G005",
                        "typing",
                        e.origin.span,
                        "logical operand requires Bool",
                    )
                    .related(operator, "logical operator");
                }
                let e0 = Diagnostic::new("G005", "typing", e.origin.span, msg);
                if let Some(s) = e.origin.related {
                    e0.related(s, "conditional expression")
                } else {
                    e0
                }
            })?;
        code.push(Instruction { op, ty });
        origins.push(e.origin);
    }
    for (start, element) in state.array_types {
        code[start].op = match code[start].op {
            Op::ArrayStart(len, _) => Op::ArrayStart(len, Some(element)),
            Op::CollectStart(id, index, _) => Op::CollectStart(id, index, Some(element)),
            _ => unreachable!("typed array start must follow parsing"),
        };
    }
    for at in 0..code.len() {
        if let Op::Read(id) = code[at].op
            && code[at].ty.is_some_and(Ty::owned)
        {
            code[at].op = if let Some(loan) = state.loans.get(&at) {
                match loan.access {
                    Access::Shared => Op::Loan(id),
                    Access::Traversal => Op::TraversalLoan(id),
                    Access::MutableTraversal => Op::MutableTraversalLoan(id),
                    Access::Exclusive => Op::ExclusiveLoan(id),
                    Access::IndexedWrite => Op::ReserveArray(id),
                }
            } else if code.get(at + 1).is_some_and(|i| i.op.displays_value()) {
                Op::Inspect(id)
            } else {
                Op::Move(id)
            };
        }
    }
    crate::ownership::check(
        &code,
        &origins,
        signature,
        &state.loans,
        Some((bytes, parameters)),
    )?;
    Ok((code, origins))
}
