use crate::grammar::{Part, Registry, Rule, word_matches};
use crate::ir::{
    Callee, ContextRef, Element, FileMode, ForeignAbi, ForeignFunction, Intrinsic, Located,
    MAX_ARRAY_ELEMENTS, MAX_FOREIGN_PARAMETERS, MAX_RECORD_FIELDS, Op, Origin, Parameter, Parsed,
    ReadKind, Record, TagKind, Ty, adapter_name, foreign_symbol,
};
use crate::lexer::{Kind as K, Token};
use crate::resolve::{Names, declare};
use crate::source::{Diagnostic, Result, Span};

const TAGGED_PAYLOAD_TYPE: &str = "tagged value payloads must be Int, Bool or Text";

#[derive(Clone, Copy)]
pub struct Import {
    pub path: Span,
    pub alias: Span,
}
#[derive(Clone)]
pub struct Unit {
    pub imports: Vec<Import>,
    pub extension_targets: Vec<(Callee, usize)>,
    pub metadata_literals: usize,
    pub file_claims: Vec<FileClaim>,
    pub records: Vec<Record>,
    pub functions: Vec<Declaration>,
    pub root: Parsed,
}
impl Unit {
    pub(crate) fn cache_bytes(&self) -> usize {
        fn vector<T>(items: &Vec<T>) -> usize {
            items.capacity() * size_of::<T>()
        }
        vector(&self.imports)
            + vector(&self.extension_targets)
            + vector(&self.file_claims)
            + vector(&self.records)
            + self
                .records
                .iter()
                .map(|r| vector(&r.fields))
                .sum::<usize>()
            + vector(&self.functions)
            + self
                .functions
                .iter()
                .map(|f| {
                    vector(&f.params)
                        + vector(&f.body)
                        + f.external.as_ref().map_or(0, |external| {
                            external.binding.adapter.capacity() + external.binding.symbol.capacity()
                        })
                })
                .sum::<usize>()
            + vector(&self.root)
    }
}

#[derive(Clone)]
pub struct FileClaim {
    pub name: Span,
    pub mode: FileMode,
}
#[derive(Clone)]
pub struct Declaration {
    pub exported: bool,
    pub name: Span,
    pub params: Vec<(Span, Parameter)>,
    pub result: Ty,
    pub generic: Option<Generic>,
    pub external: Option<External>,
    pub body: Parsed,
}
#[derive(Clone)]
pub struct External {
    pub binding: ForeignFunction,
    pub symbol_span: Span,
}
#[derive(Clone, Copy)]
pub struct Generic {
    pub parameters: u64,
    pub result: bool,
    pub binder: Span,
}
pub fn parse(bytes: &[u8], tokens: &[Token], edition: crate::Edition, entry: bool) -> Result<Unit> {
    parse_with_observations(bytes, tokens, edition, entry, None, None)
}

/// Optional source-layout observations made by the ordinary grammar parser.
pub(crate) struct Layout {
    pub lines: Vec<Option<usize>>,
    pub joins: Vec<bool>,
}

pub(crate) fn layout(
    bytes: &[u8],
    tokens: &[Token],
    edition: crate::Edition,
    entry: bool,
) -> Result<Layout> {
    let mut layout = Layout {
        lines: vec![None; tokens.len()],
        joins: vec![false; tokens.len()],
    };
    parse_with_observations(bytes, tokens, edition, entry, Some(&mut layout), None)?;
    Ok(layout)
}

pub(crate) fn parse_with_observations(
    bytes: &[u8],
    tokens: &[Token],
    edition: crate::Edition,
    entry: bool,
    layout: Option<&mut Layout>,
    navigation: Option<&mut crate::editor::SourceIndex>,
) -> Result<Unit> {
    Parser {
        bytes,
        tokens,
        edition,
        at: 0,
        ops: Vec::new(),
        record_types: Names::new(),
        extensions: Registry::default(),
        layout,
        navigation,
    }
    .unit(entry)
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Block {
    Then,
    Alternative,
    Loop(usize),
    Each(usize),
    Repeat(usize),
}
impl Block {
    fn loop_opener(self) -> Option<usize> {
        match self {
            Self::Loop(opener) | Self::Each(opener) | Self::Repeat(opener) => Some(opener),
            Self::Then | Self::Alternative => None,
        }
    }
}
enum LoopTransfer {
    Exit,
    Continue,
}
struct Parser<'a, 'layout> {
    bytes: &'a [u8],
    tokens: &'a [Token],
    edition: crate::Edition,
    at: usize,
    ops: Parsed,
    record_types: Names<'a>,
    extensions: Registry<'a>,
    layout: Option<&'layout mut Layout>,
    navigation: Option<&'layout mut crate::editor::SourceIndex>,
}
impl<'a> Parser<'a, '_> {
    fn line(&mut self, depth: usize) {
        if let Some(layout) = &mut self.layout {
            layout.lines[self.at] = Some(depth);
        }
    }
    fn join(&mut self) {
        if let Some(layout) = &mut self.layout {
            layout.joins[self.at] = true;
            if self.tokens[self.at].kind == K::Lt {
                layout.joins[self.at + 1] = true;
            }
        }
    }
    fn need_joined(&mut self, k: K, msg: &str) -> Result<()> {
        self.join();
        self.need(k, msg)
    }
    fn next(&self) -> Token {
        self.tokens[self.at]
    }
    fn kind(&self) -> K {
        self.next().kind
    }
    fn following(&self) -> K {
        self.tokens[self.at + 1].kind
    }
    fn bump(&mut self) -> Token {
        let t = self.next();
        self.at += 1;
        t
    }
    fn eat(&mut self, k: K) -> bool {
        if self.kind() == k {
            self.bump();
            true
        } else {
            false
        }
    }
    fn err(&self, code: &'static str, msg: &str) -> Diagnostic {
        Diagnostic::new(code, "parser", self.next().span, msg)
    }
    fn need(&mut self, k: K, msg: &str) -> Result<()> {
        if self.eat(k) {
            Ok(())
        } else {
            Err(self.err("G006", msg))
        }
    }
    fn emit(&mut self, op: Op<Span, Span, Callee>, span: Span) {
        self.emit_related(op, span, None);
    }
    fn emit_related(&mut self, op: Op<Span, Span, Callee>, span: Span, related: Option<Span>) {
        self.ops.push(Located {
            op,
            origin: Origin { span, related },
        });
    }
    fn identifier(&mut self) -> Result<Span> {
        if !self.kind().identifier() {
            return Err(self.err("G006", "expected an identifier"));
        }
        Ok(self.bump().span)
    }
    fn array_type(&mut self) -> Result<Element> {
        self.need_joined(K::Lt, "expected < after Array")?;
        let element = self.scalar_element("array elements must be Int or Bool")?;
        self.need_joined(K::Gt, "expected > after the array element type")?;
        Ok(element)
    }
    fn scalar_element(&mut self, message: &str) -> Result<Element> {
        if self.eat(K::IntType) {
            Ok(Element::Int)
        } else if self.eat(K::BoolType) {
            Ok(Element::Bool)
        } else {
            Err(self.err("G006", message))
        }
    }
    fn value_type(&mut self) -> Result<Ty> {
        if self.eat(K::IntType) {
            Ok(Ty::Int)
        } else if self.eat(K::TextType) {
            Ok(Ty::Text)
        } else if self.eat(K::BoolType) {
            Ok(Ty::Bool)
        } else if self.eat(K::ArrayType) {
            Ok(Ty::Array(self.array_type()?))
        } else if matches!(self.kind(), K::OptionType | K::ResultType) && self.following() == K::Lt
        {
            let kind = if self.bump().kind == K::OptionType {
                TagKind::Option
            } else {
                TagKind::Result
            };
            self.join();
            self.bump();
            let ty = if self.eat(K::TextType) {
                Ty::OwnedTagged(kind)
            } else {
                Ty::Tagged(kind, self.scalar_element(TAGGED_PAYLOAD_TYPE)?)
            };
            self.need_joined(K::Gt, "expected > after the tagged value payload type")?;
            Ok(ty)
        } else if self.kind().identifier() {
            let name = self.next().span;
            if let Some(&(id, declaration)) =
                self.record_types.get(&self.bytes[name.start..name.end])
            {
                self.bump();
                if let Some(navigation) = self.navigation.as_deref_mut() {
                    navigation.local(name, declaration, crate::editor::TokenKind::Type);
                }
                Ok(Ty::Record(id))
            } else {
                Err(self.err(
                    "G006",
                    "expected a built-in value type or a declared record type",
                ))
            }
        } else {
            Err(self.err("G006", "expected Int, Bool, Text or a scalar array type"))
        }
    }
    fn record_name(&mut self) -> Result<Span> {
        if matches!(
            self.kind(),
            K::IntType | K::BoolType | K::TextType | K::ArrayType | K::Borrow
        ) {
            return Err(self.err(
                "G006",
                "record name conflicts with a built-in type or parameter mode",
            ));
        }
        self.identifier()
    }
    fn record(&mut self) -> Result<Record> {
        let name = self.record_name()?;
        self.need_joined(K::Open, "expected ( after record name")?;
        let mut fields = Vec::new();
        loop {
            let field = self.identifier()?;
            if fields.len() == MAX_RECORD_FIELDS {
                return Err(self.edition.limit(field));
            }
            self.need(K::Colon, "expected : before field type")?;
            let ty = self.scalar_element("record fields must be Int or Bool")?;
            fields.push((field, ty));
            if !self.eat(K::Comma) {
                break;
            }
        }
        self.need(K::Close, "expected ) after record fields")?;
        self.period()?;
        declare(self.bytes, fields.iter().map(|(span, _)| *span))?;
        Ok(Record { name, fields })
    }
    fn generic(&mut self) -> Result<Generic> {
        let kind = self.kind();
        let binder = self.identifier()?;
        self.need_joined(K::Gt, "expected > after the type parameter")?;
        let name = &self.bytes[binder.start..binder.end];
        if matches!(
            kind,
            K::IntType | K::BoolType | K::TextType | K::ArrayType | K::OptionType | K::ResultType
        ) {
            return Err(Diagnostic::new(
                "G005",
                "parser",
                binder,
                "type parameter conflicts with a built-in type",
            ));
        }
        if let Some(&(_, record)) = self.record_types.get(name) {
            return Err(Diagnostic::new(
                "G005",
                "parser",
                binder,
                "type parameter conflicts with a declared record type",
            )
            .related(record, "record declaration"));
        }
        Ok(Generic {
            parameters: 0,
            result: false,
            binder,
        })
    }
    fn at_generic_binder(&self, binder: Span) -> bool {
        let span = self.next().span;
        self.bytes[span.start..span.end] == self.bytes[binder.start..binder.end]
    }
    fn at_external(&self) -> bool {
        let offset = usize::from(self.kind() == K::Export);
        self.edition == crate::Edition::Evolution
            && self.at_text_word(offset, b"External")
            && self
                .tokens
                .get(self.at + offset + 1)
                .is_some_and(|t| t.kind == K::Function)
    }

    fn file_claim_mode(&self, offset: usize) -> Option<FileMode> {
        if self.edition != crate::Edition::Evolution
            || !self.at_text_word(offset, b"Require")
            || !self.at_text_word(offset + 2, b"file")
        {
            return None;
        }
        if self.at_text_word(offset + 1, b"input") {
            Some(FileMode::Input)
        } else if self.at_text_word(offset + 1, b"output") {
            Some(FileMode::Output)
        } else {
            None
        }
    }

    fn misplaced_file_claim(&self) -> Result<()> {
        if self.file_claim_mode(0).is_some() {
            return Err(self.err("H001", "declare file capabilities in the module prelude"));
        }
        if self.kind() == K::Export && self.file_claim_mode(1).is_some() {
            return Err(self.err("H001", "file capabilities cannot be exported"));
        }
        Ok(())
    }

    fn file_name(&mut self) -> Result<Span> {
        let span = self.next().span;
        // The capability namespace has its own name grammar.
        if !std::str::from_utf8(&self.bytes[span.start..span.end]).is_ok_and(adapter_name) {
            return Err(self.err("H001", "expected a lowercase ASCII file capability name"));
        }
        self.bump();
        if self.kind() == K::Qualify {
            return Err(self.err("H001", "file capabilities cannot be qualified"));
        }
        Ok(span)
    }

    fn file_word(&mut self, word: &[u8], message: &str) -> Result<()> {
        if !self.at_text_word(0, word) {
            return Err(self.err("H001", message));
        }
        self.bump();
        Ok(())
    }

    fn file_claims(&mut self) -> Result<Vec<FileClaim>> {
        let mut claims = Vec::new();
        while let Some(mode) = self.file_claim_mode(0) {
            self.line(0);
            self.at += 3;
            let name = self.file_name()?;
            if matches!(self.kind(), K::Assign | K::Open | K::BracketOpen) {
                return Err(self.err("H001", "expected a bare file capability declaration"));
            }
            self.period()?;
            claims.push(FileClaim { name, mode });
        }
        declare(self.bytes, claims.iter().map(|claim| claim.name))?;
        Ok(claims)
    }

    fn foreign_need(&mut self, kind: K, message: &str) -> Result<()> {
        if !self.eat(kind) {
            return Err(self.err("F001", message));
        }
        Ok(())
    }

    fn foreign_word(&mut self, word: &[u8], message: &str) -> Result<()> {
        if !self.at_text_word(0, word) {
            return Err(self.err("F001", message));
        }
        self.bump();
        Ok(())
    }

    fn foreign_literal(
        &mut self,
        validate: impl FnOnce(&str) -> bool,
        message: &str,
    ) -> Result<(&'a str, Span)> {
        if !matches!(self.kind(), K::Text(_)) {
            return Err(self.err("F001", message));
        }
        let span = self.next().span;
        // Validate the original spelling, including any escape bytes the lexer decoded.
        let raw = std::str::from_utf8(&self.bytes[span.start + 1..span.end - 1])
            .expect("lexer validated text");
        if !validate(raw) {
            return Err(self.err("F001", message));
        }
        self.bump();
        Ok((raw, span))
    }

    fn foreign_declaration(&mut self) -> Result<Declaration> {
        self.line(0);
        let exported = self.eat(K::Export);
        self.bump(); // External
        self.bump(); // Function, confirmed by at_external.
        let name = self
            .identifier()
            .map_err(|_| self.err("F001", "expected external function name"))?;
        if self.kind() == K::Lt {
            return Err(self.err("F002", "external functions cannot have type parameters"));
        }
        self.join();
        self.foreign_need(K::Open, "expected ( after external function name")?;
        let mut params = Vec::new();
        if self.kind() != K::Close {
            loop {
                if params.len() == MAX_FOREIGN_PARAMETERS {
                    return Err(self.err(
                        "F002",
                        "an external function supports at most eight parameters",
                    ));
                }
                let parameter = self
                    .identifier()
                    .map_err(|_| self.err("F001", "expected external parameter name"))?;
                self.foreign_need(K::Colon, "expected : before external parameter type")?;
                if !self.eat(K::IntType) || matches!(self.kind(), K::Lt | K::BracketOpen) {
                    return Err(self.err("F002", "external parameters must be by-value Int"));
                }
                params.push((parameter, Parameter::Value(Ty::Int)));
                if !self.eat(K::Comma) {
                    break;
                }
            }
        }
        self.foreign_need(K::Close, "expected ) after external parameters")?;
        self.foreign_need(K::Returns, "expected returns after external parameters")?;
        if !self.eat(K::IntType) || matches!(self.kind(), K::Lt | K::BracketOpen | K::Comma) {
            return Err(self.err("F002", "external functions must return exactly one Int"));
        }
        self.foreign_word(b"From", "expected From before the adapter ID")?;
        let (adapter, _) = self.foreign_literal(adapter_name, "expected a quoted adapter ID")?;
        self.foreign_word(b"symbol", "expected symbol before the native symbol")?;
        let (symbol, symbol_span) =
            self.foreign_literal(foreign_symbol, "expected a quoted syle_ext_ native symbol")?;
        self.foreign_word(b"ABI", "expected ABI before the calling convention")?;
        self.foreign_literal(
            |abi| abi == "windows-x64-c-v1",
            "expected the quoted ABI windows-x64-c-v1",
        )?;
        self.foreign_need(K::End, "expected End external")?;
        self.foreign_word(b"external", "expected external after End")?;
        self.period()?;
        Ok(Declaration {
            exported,
            name,
            params,
            result: Ty::Int,
            generic: None,
            external: Some(External {
                binding: ForeignFunction {
                    abi: ForeignAbi::WindowsX64C1,
                    adapter: adapter.to_owned(),
                    symbol: symbol.to_owned(),
                },
                symbol_span,
            }),
            body: Vec::new(),
        })
    }

    fn unit(mut self, entry: bool) -> Result<Unit> {
        let mut imports = Vec::new();
        while self.kind() == K::Import {
            self.line(0);
            self.bump();
            if !matches!(self.kind(), K::Text(_)) {
                return Err(self.err("G006", "expected a quoted local source path"));
            }
            let path = self.bump().span;
            self.need(K::As, "expected as before the import alias")?;
            let alias = self.identifier()?;
            self.period()?;
            imports.push(Import { path, alias });
        }
        if self.edition == crate::Edition::Evolution {
            self.extension_header()?;
        }
        let extension_targets = self.extensions.targets();
        let file_claims = self.file_claims()?;
        let mut functions = Vec::new();
        while self.at_external() {
            functions.push(self.foreign_declaration()?);
        }
        let metadata_literals = imports.len() + extension_targets.len() + 3 * functions.len();
        let mut records = Vec::new();
        while self.kind() == K::Record {
            self.line(0);
            self.bump();
            records.push(self.record()?);
        }
        self.record_types = declare(self.bytes, records.iter().map(|r| r.name))?;
        while matches!(self.kind(), K::Function | K::Export) && !self.at_external() {
            self.line(0);
            self.misplaced_file_claim()?;
            let exported = self.eat(K::Export);
            self.need(K::Function, "expected Function after Export")?;
            let name = self.identifier()?;
            let mut generic = if self.edition == crate::Edition::Evolution && self.kind() == K::Lt {
                self.join();
                self.bump();
                Some(self.generic()?)
            } else {
                None
            };
            self.need_joined(K::Open, "expected ( after function name")?;
            let mut params = Vec::new();
            if self.kind() != K::Close {
                loop {
                    let param = self.identifier()?;
                    if params.len() >= crate::ir::MAX_PARAMETERS {
                        return Err(Diagnostic::new(
                            "C001",
                            "resources",
                            param,
                            format!(
                                "a function supports at most {} parameters",
                                crate::ir::MAX_PARAMETERS
                            ),
                        ));
                    }
                    self.need(K::Colon, "expected : before parameter type")?;
                    let mode = if let Some(generic) = &mut generic
                        && self.at_generic_binder(generic.binder)
                        && matches!(self.following(), K::Comma | K::Close)
                    {
                        self.bump();
                        generic.parameters |= 1 << params.len();
                        Parameter::Value(Ty::Int)
                    } else if self.eat(K::Borrow) {
                        if self.eat(K::Mutable) {
                            self.need(K::ArrayType, "mutable borrowing requires a scalar array")?;
                            Parameter::BorrowMutableArray(self.array_type()?)
                        } else if self.eat(K::TextType) {
                            Parameter::BorrowText
                        } else if self.eat(K::ArrayType) {
                            Parameter::BorrowArray(self.array_type()?)
                        } else {
                            return Err(
                                self.err("G006", "borrow requires Text or a scalar array type")
                            );
                        }
                    } else {
                        Parameter::Value(self.value_type()?)
                    };
                    params.push((param, mode));
                    if !self.eat(K::Comma) {
                        break;
                    }
                }
            }
            self.need(K::Close, "expected ) after parameters")?;
            self.need(K::Returns, "expected returns")?;
            let result = if let Some(generic) = &mut generic
                && self.at_generic_binder(generic.binder)
            {
                self.bump();
                generic.result = true;
                Ty::Int
            } else {
                self.value_type()?
            };
            if let Some(generic) = generic
                && generic.parameters == 0
            {
                return Err(Diagnostic::new(
                    "G005",
                    "parser",
                    generic.binder,
                    "type parameter requires a by-value function parameter",
                ));
            }
            let body = self.body(true)?;
            functions.push(Declaration {
                exported,
                name,
                params,
                result,
                generic,
                external: None,
                body,
            });
        }
        if self.at_external() {
            return Err(self.err(
                "F001",
                "external declarations must precede records and functions",
            ));
        }
        self.misplaced_file_claim()?;
        Ok(Unit {
            imports,
            extension_targets,
            metadata_literals,
            file_claims,
            records,
            functions,
            root: if entry {
                self.body(false)?
            } else {
                self.need(
                    K::Eof,
                    "imported sources require imports, expression extensions, file capability declarations, external declarations, records and functions in that order",
                )?;
                Vec::new()
            },
        })
    }

    fn extension_header(&mut self) -> Result<()> {
        while self.at_text_word(0, b"Define") && self.at_text_word(1, b"expression") {
            self.line(0);
            self.extension_keyword();
            self.extension_keyword();
            let name = self.identifier()?;
            let (version, _) = self.extension_version()?;
            if !matches!(self.kind(), K::Text(_)) {
                return Err(self.err("G018", "expected a quoted expression template"));
            }
            let pattern = self.bump().span;
            self.extension_word(b"using", "expected using before the target call")?;
            let first = self.identifier()?;
            let alias = self.eat(K::Qualify).then_some(first);
            let name_span = if alias.is_some() {
                self.identifier()?
            } else {
                first
            };
            self.need_joined(K::Open, "expected ( before the template slot mapping")?;
            let mut mapping = Vec::new();
            if self.kind() != K::Close {
                loop {
                    if mapping.len() == 4 {
                        return Err(self.err("G018", "a template maps at most four slots"));
                    }
                    mapping.push(self.identifier()?);
                    if !self.eat(K::Comma) {
                        break;
                    }
                }
            }
            self.need(K::Close, "expected ) after the template slot mapping")?;
            self.need(K::End, "expected End expression")?;
            self.extension_word(b"expression", "expected expression after End")?;
            self.period()?;
            self.extensions.define(
                self.bytes,
                name,
                version,
                pattern,
                Callee {
                    alias,
                    name: name_span,
                },
                &mapping,
            )?;
            if let Some(navigation) = self.navigation.as_deref_mut() {
                navigation.symbol(name, crate::editor::SymbolKind::Vocabulary);
            }
        }
        while self.at_text_word(0, b"Use") && self.at_text_word(1, b"expression") {
            self.line(0);
            let start = self.extension_keyword().start;
            self.extension_keyword();
            let name = self.identifier()?;
            let (version, end) = self.extension_version()?;
            self.period()?;
            let definition =
                self.extensions
                    .activate(self.bytes, name, version, Span::new(start, end))?;
            if let Some(navigation) = self.navigation.as_deref_mut() {
                navigation.local(name, definition, crate::editor::TokenKind::Macro);
            }
        }
        Ok(())
    }

    fn extension_word(&mut self, word: &[u8], message: &str) -> Result<()> {
        if !self.at_text_word(0, word) {
            return Err(self.err("G018", message));
        }
        self.extension_keyword();
        Ok(())
    }

    fn extension_keyword(&mut self) -> Span {
        let span = self.bump().span;
        if let Some(navigation) = self.navigation.as_deref_mut() {
            navigation.token(span, crate::editor::TokenKind::Keyword);
        }
        span
    }

    fn extension_version(&mut self) -> Result<(u16, usize)> {
        self.extension_word(b"version", "expected an explicit version")?;
        if self.kind() != K::Int {
            return Err(self.err("G018", "expression version must be between 1 and 65535"));
        }
        let span = self.bump().span;
        let parsed = std::str::from_utf8(&self.bytes[span.start..span.end])
            .ok()
            .and_then(|text| text.parse::<u16>().ok())
            .filter(|version| *version != 0);
        parsed.map(|version| (version, span.end)).ok_or_else(|| {
            Diagnostic::new(
                "G018",
                "grammar extension",
                span,
                "expression version must be between 1 and 65535",
            )
        })
    }

    fn extension_atom(&mut self, rule: Rule<'a>, depth: usize) -> Result<Span> {
        let start = self.next().span.start;
        let mut end = start;
        for part in rule.parts {
            match part {
                Part::Word(word) => {
                    if !word_matches(self.bytes, &self.tokens[self.at..], word) {
                        return Err(Diagnostic::new(
                            "G018",
                            "grammar extension",
                            self.next().span,
                            format!(
                                "expected fixed phrase word {}",
                                String::from_utf8_lossy(word)
                            ),
                        )
                        .related(rule.pattern, "expression template"));
                    }
                    let word = self.bump().span;
                    if let Some(navigation) = self.navigation.as_deref_mut() {
                        navigation.local(word, rule.name_span, crate::editor::TokenKind::Macro);
                    }
                }
                Part::Hole(_) => {
                    self.check_expression_depth(depth + 1)?;
                    end = self.unary(depth + 1)?.end;
                }
            }
        }
        let span = Span::new(start, end);
        self.emit(Op::Call(rule.target, rule.arity), span);
        Ok(span)
    }
    fn body(&mut self, function: bool) -> Result<Parsed> {
        let mut blocks = Vec::<Block>::new();
        loop {
            let depth = usize::from(function) + blocks.len();
            if matches!(self.kind(), K::Else | K::End) {
                self.line(depth.saturating_sub(1));
            } else {
                self.line(depth);
            }
            self.misplaced_file_claim()?;
            if self.kind().reserved()
                && self
                    .tokens
                    .get(self.at + 1)
                    .is_some_and(|t| t.kind == K::Assign)
            {
                return Err(self.err("G013", "reserved word in binding position"));
            }
            match self.kind() {
                K::Display => {
                    self.display()?;
                    continue;
                }
                K::Input => {
                    self.input()?;
                    continue;
                }
                K::Name
                    if self.edition == crate::Edition::Evolution
                        && self.following() != K::Assign =>
                {
                    if self.at_text_word(0, b"Compute") {
                        self.compute()?;
                        continue;
                    }
                    if self.at_text_word(0, b"Assert") {
                        self.assertion()?;
                        continue;
                    }
                    if self.at_text_word(0, b"Write")
                        && self.at_text_word(1, b"bytes")
                        && self.at_text_word(2, b"from")
                    {
                        self.write_bytes()?;
                        continue;
                    }
                    if let Some((transfer, span)) = self.loop_transfer() {
                        let target = blocks
                            .iter()
                            .rev()
                            .find_map(|block| block.loop_opener())
                            .ok_or_else(|| {
                                Diagnostic::new(
                                    "G011",
                                    "parser",
                                    span,
                                    "loop transfer requires an enclosing While, Repeat or For each statement",
                                )
                            })?;
                        self.bump();
                        self.bump();
                        self.emit(
                            match transfer {
                                LoopTransfer::Exit => Op::ExitLoop(target),
                                LoopTransfer::Continue => Op::ContinueLoop(target),
                            },
                            span,
                        );
                        self.period()?;
                        continue;
                    }
                    if self.at_text_word(0, b"Repeat") {
                        if blocks.len() == 48 {
                            return Err(self.edition.limit(self.next().span));
                        }
                        self.bump();
                        let count = self.expr(0)?;
                        self.need(K::Do, "expected do after Repeat count")?;
                        blocks.push(Block::Repeat(self.ops.len()));
                        self.emit(Op::RepeatStart, count);
                        continue;
                    }
                    let increase = self.at_text_word(0, b"Increase");
                    if (increase || self.at_text_word(0, b"Decrease"))
                        && self
                            .tokens
                            .get(self.at + 2)
                            .is_some_and(|t| t.kind == K::By)
                    {
                        self.arithmetic_update(increase)?;
                        continue;
                    }
                }
                K::IfStmt | K::WhileStmt | K::For => {
                    if blocks.len() == 48 {
                        return Err(self.edition.limit(self.next().span));
                    }
                    let opener = self.bump();
                    if opener.kind == K::For {
                        self.need(K::Each, "expected each after For")?;
                        let mutable = self.kind() == K::Mutable && {
                            let next = self.tokens[self.at + 1];
                            next.kind.identifier()
                                && !matches!(
                                    &self.bytes[next.span.start..next.span.end],
                                    b"in" | b"at"
                                )
                        };
                        if mutable {
                            self.bump();
                        }
                        let (element, index) = self.traversal_binding()?;
                        self.need(K::In, "expected in after iteration binding")?;
                        let source = self.identifier()?;
                        self.need(K::Do, "expected do after collection name")?;
                        self.emit(Op::Read(source), source);
                        blocks.push(Block::Each(self.ops.len()));
                        let start = if mutable {
                            Op::EachMutableStart(element, index)
                        } else {
                            Op::EachStart(element, index)
                        };
                        self.emit(start, source);
                    } else if opener.kind == K::WhileStmt {
                        blocks.push(Block::Loop(self.ops.len()));
                        self.emit(Op::LoopHead, opener.span);
                        let guard = self.expr(0)?;
                        self.need(K::Do, "expected do after While guard")?;
                        self.emit(Op::LoopTest, guard);
                    } else {
                        let guard = self.expr(0)?;
                        self.need(K::Then, "expected then after If guard")?;
                        self.emit(Op::IfStart, guard);
                        blocks.push(Block::Then);
                    }
                    continue;
                }
                K::Else if self.edition == crate::Edition::Evolution => {
                    if blocks.last() != Some(&Block::Then) {
                        return Err(self.err("G006", "else requires an open If statement"));
                    }
                    *blocks.last_mut().unwrap() = Block::Alternative;
                    let span = self.bump().span;
                    self.emit(Op::Otherwise, span);
                    continue;
                }
                K::End => {
                    let block = blocks
                        .pop()
                        .ok_or_else(|| self.err("G006", "unexpected End outside a block"))?;
                    let start = self.bump().span.start;
                    let span = Span::new(start, self.next().span.end);
                    match block {
                        Block::Loop(_) => {
                            self.need(K::WhileEnd, "expected End while for the open While")?;
                            self.emit(Op::EndLoop, span);
                        }
                        Block::Each(_) => {
                            self.need(K::ForEnd, "expected End for to close For each")?;
                            self.emit(Op::EachEnd, span);
                        }
                        Block::Repeat(_) => {
                            if !self.at_text_word(0, b"repeat") {
                                return Err(
                                    self.err("G006", "expected End repeat for the open Repeat")
                                );
                            }
                            self.bump();
                            self.emit(Op::RepeatEnd, span);
                        }
                        Block::Then | Block::Alternative => {
                            self.need(K::If, "expected End if for the open If")?;
                            if block == Block::Then {
                                self.emit(Op::Otherwise, span);
                            }
                            self.emit(Op::EndIf, span);
                        }
                    }
                    self.period()?;
                    continue;
                }
                K::Eof if !blocks.is_empty() => {
                    return Err(self.err(
                        "G006",
                        match blocks.last().unwrap() {
                            Block::Loop(_) => "expected End while",
                            Block::Each(_) => "expected End for",
                            Block::Repeat(_) => "expected End repeat",
                            _ => "expected End if",
                        },
                    ));
                }
                K::Import => {
                    return Err(self.err(
                        "G006",
                        "place imports before all declarations and statements",
                    ));
                }
                K::Function | K::Export => {
                    return Err(self.err("G006", "declare functions before root statements"));
                }
                K::Record => {
                    return Err(self.err(
                        "G006",
                        "declare records before functions and root statements",
                    ));
                }
                K::Return => {
                    if !function {
                        return Err(self.err("G011", "Return must finish a function body"));
                    }
                    self.bump();
                    let span = self.expr(0)?;
                    self.emit(Op::Return, span);
                    self.period()?;
                    if !blocks.is_empty() {
                        continue;
                    }
                    self.misplaced_file_claim()?;
                    self.line(0);
                    self.need(K::End, "expected End function after Return")?;
                    self.need(K::FunctionEnd, "expected End function")?;
                    self.period()?;
                    return Ok(std::mem::take(&mut self.ops));
                }
                K::Yield if function || !blocks.is_empty() => {
                    return Err(self.err("G011", "Yield must occur at the end of the root scope"));
                }
                _ => {}
            }
            if self.eat(K::Yield) {
                let span = self.expr(0)?;
                self.emit(Op::Yield, span);
                self.period()?;
                self.misplaced_file_claim()?;
                return match self.kind() {
                    K::Eof => Ok(std::mem::take(&mut self.ops)),
                    kind if self.edition == crate::Edition::Evolution
                        && (kind == K::Name || kind.tagged_contextual())
                        && self.tokens[self.at + 1].kind != K::Assign =>
                    {
                        Err(self.err("G006", "unexpected word after result expression"))
                    }
                    K::Yield | K::Let | K::Name | K::Set => {
                        Err(self.err("G011", "Yield must be the last statement"))
                    }
                    _ => Err(self.err("G006", "unexpected token after result")),
                };
            }
            if self.kind() == K::Eof {
                return Err(self.err("G011", "expected one final integer Yield"));
            }
            if self.eat(K::Set) {
                if self.kind() == K::Field && self.tokens[self.at + 1].kind == K::Named {
                    let (binding, field) = self.field()?;
                    self.need(K::To, "expected to after record field")?;
                    let value = self.expr(0)?;
                    self.emit(Op::WriteField(binding, field), value);
                    self.period()?;
                    continue;
                }
                if self.kind().reserved() {
                    return Err(self.err("G013", "reserved word in update position"));
                }
                if !self.kind().identifier() {
                    return Err(self.err("G006", "expected update target"));
                }
                let target = self.bump().span;
                if self.kind() == K::BracketOpen {
                    let (index, _) = self.subscript(target, 0)?;
                    self.emit(Op::IndexCheck, index);
                    self.need(K::To, "expected to after indexed update target")?;
                    let value = self.expr(0)?;
                    self.emit(Op::IndexWrite, value);
                    self.period()?;
                    continue;
                }
                self.need(K::To, "expected to after update target")?;
                self.expr(0)?;
                self.emit(Op::Update(target), target);
                self.period()?;
                continue;
            }
            let explicit = self.eat(K::Let);
            if explicit && self.kind().reserved() {
                return Err(self.err("G013", "reserved word in binding position"));
            }
            if !self.kind().identifier() {
                return Err(self.err("G006", "expected a fresh binding or Yield"));
            }
            let name = self.bump().span;
            if !(self.eat(K::Assign) || explicit && self.eat(K::Be)) {
                if !explicit && self.kind() != K::Eq {
                    return Err(Diagnostic::new(
                        "G002",
                        "parser",
                        name,
                        if blocks.is_empty() {
                            "unsupported instruction; a bare binding requires ="
                        } else {
                            "unsupported block instruction; expected a binding, Set, If or While"
                        },
                    ));
                }
                return Err(self.err("G006", "expected binding introducer"));
            }
            self.expr(0)?;
            self.emit(Op::Bind(name), name);
            self.period()?;
        }
    }
    fn loop_transfer(&self) -> Option<(LoopTransfer, Span)> {
        if self.edition != crate::Edition::Evolution
            || !self.at_text_word(1, b"loop")
            || self.tokens[self.at + 2].kind == K::Assign
        {
            return None;
        }
        let transfer = if self.at_text_word(0, b"Exit") {
            LoopTransfer::Exit
        } else if self.at_text_word(0, b"Continue") {
            LoopTransfer::Continue
        } else {
            return None;
        };
        Some((
            transfer,
            Span::new(self.next().span.start, self.tokens[self.at + 1].span.end),
        ))
    }
    fn compute(&mut self) -> Result<()> {
        let opener = self.bump().span;
        let initializer = self.expr(0)?;
        self.delimited_end(
            b"compute",
            "expected End compute after the Compute expression",
        )?;
        self.period()?;
        self.emit(Op::BindScalar(opener), initializer);
        Ok(())
    }
    fn arithmetic_update(&mut self, increase: bool) -> Result<()> {
        let operator = self.bump().span;
        if self.kind().reserved() {
            return Err(self.err("G013", "reserved word in update position"));
        }
        if !self.kind().identifier() {
            return Err(self.err("G006", "expected update target"));
        }
        let target = self.bump().span;
        self.bump(); // The statement lookahead already verified by.
        self.emit(Op::Read(target), target);
        self.expr(0)?;
        self.emit(if increase { Op::Add } else { Op::Sub }, operator);
        self.emit(Op::Update(target), target);
        self.period()
    }
    fn period(&mut self) -> Result<()> {
        if self.eat(K::Dot) && self.kind() == K::Dot {
            return Err(self.err("G010", "only one trailing period is allowed"));
        }
        Ok(())
    }
    fn display(&mut self) -> Result<()> {
        self.bump();
        loop {
            let start = self.at;
            let span = self.expr(0)?;
            let literal = match self.tokens[start].kind {
                K::Text(id) if self.at == start + 1 => {
                    self.ops.pop();
                    Some(id)
                }
                _ => None,
            };
            let more = self.eat(K::Comma);
            self.emit(
                match (more, literal) {
                    (false, None) => Op::Display,
                    (false, Some(id)) => Op::DisplayText(id),
                    (true, None) => Op::DisplayPart,
                    (true, Some(id)) => Op::DisplayTextPart(id),
                },
                span,
            );
            if !more {
                return self.period();
            }
        }
    }
    fn input(&mut self) -> Result<()> {
        let start = self.bump().span.start;
        if !self.kind().identifier() {
            return Err(self.err("G006", "Read requires one integer binding name"));
        }
        let name = self.bump().span;
        // An assignment to the name as can immediately follow the legacy Read.
        if self.kind() == K::As && self.following() != K::Assign {
            self.bump();
            let (kind, ty) = self.read_kind()?;
            self.emit(Op::ReadRequired(kind), Span::new(start, ty.end));
            self.emit(Op::Bind(name), name);
        } else {
            self.emit(Op::Input(name), name);
        }
        self.period()
    }
    fn read_kind(&mut self) -> Result<(ReadKind, Span)> {
        let kind = match self.kind() {
            K::IntType => ReadKind::Int,
            K::BoolType => ReadKind::Bool,
            K::TextType => ReadKind::Text,
            _ => return Err(self.err("G006", "Read requires Int, Bool or Text after as")),
        };
        Ok((kind, self.bump().span))
    }
    fn read_line(&mut self) -> Result<Span> {
        let start = self.next().span.start;
        self.at += 3; // Read line as
        let (kind, _) = self.read_kind()?;
        let end = self.delimited_end(b"read", "expected End read after the Read line type")?;
        let span = Span::new(start, end);
        self.emit(Op::ReadLine(kind), span);
        Ok(span)
    }
    fn file_expr(&mut self, depth: usize) -> Result<Span> {
        self.expr(depth).map_err(|mut error| {
            if matches!(error.code, "G004" | "G006") {
                error.code = "H001";
            }
            error
        })
    }
    fn file_end(&mut self, word: &[u8], message: &str) -> Result<usize> {
        if !self.eat(K::End) {
            return Err(self.err("H001", message));
        }
        self.file_word(word, message)?;
        Ok(self.tokens[self.at - 1].span.end)
    }
    fn read_bytes(&mut self, depth: usize) -> Result<Span> {
        let start = self.next().span.start;
        self.at += 3; // Read bytes from
        let source = self.file_name()?;
        if !self.eat(K::At) {
            return Err(self.err("H001", "expected at offset after the input capability"));
        }
        self.file_word(b"offset", "expected offset after at")?;
        self.file_expr(depth + 1)?;
        self.file_word(b"up", "expected up to after the byte offset")?;
        if !self.eat(K::To) {
            return Err(self.err("H001", "expected to after up"));
        }
        self.file_expr(depth + 1)?;
        let end = self.file_end(b"read", "expected End read after the byte length")?;
        let span = Span::new(start, end);
        self.emit(Op::ReadBytes(source), span);
        Ok(span)
    }
    fn write_bytes(&mut self) -> Result<()> {
        let start = self.next().span.start;
        self.at += 3; // Write bytes from
        let value = self
            .identifier()
            .map_err(|_| self.err("H001", "expected a named array to write"))?;
        if !self.eat(K::To) {
            return Err(self.err("H001", "expected to after the array name"));
        }
        let destination = self.file_name()?;
        let end = self.file_end(b"write", "expected End write after the output capability")?;
        self.emit(Op::Read(value), value);
        self.emit(Op::WriteBytes(destination), Span::new(start, end));
        self.period()
    }
    fn assertion(&mut self) -> Result<()> {
        self.bump(); // Assert
        let condition = self.expr(0)?;
        self.emit(Op::Assert, condition);
        self.period()
    }
    fn check_expression_depth(&self, depth: usize) -> Result<()> {
        if depth >= 48 {
            return Err(self.edition.limit(self.next().span));
        }
        Ok(())
    }
    fn expr(&mut self, depth: usize) -> Result<Span> {
        self.check_expression_depth(depth)?;
        if self.kind() == K::If {
            self.conditional(depth)
        } else {
            self.logic(depth)
        }
    }
    fn conditional(&mut self, depth: usize) -> Result<Span> {
        let start = self.bump().span.start;
        let guard = self.logic(depth)?;
        self.need(K::Then, "expected then after the guard")?;
        let branch = self.ops.len();
        self.emit(Op::Branch, guard);
        self.expr(depth + 1)?;
        let delimiter = self.next().span;
        self.need(K::Else, "expected else after the true branch")?;
        self.emit(Op::Else, delimiter);
        let end = self.expr(depth + 1)?.end;
        let whole = Span::new(start, end);
        self.ops[branch].origin.related = Some(whole);
        self.emit(Op::Join, whole);
        Ok(whole)
    }
    fn logic(&mut self, depth: usize) -> Result<Span> {
        if self.edition == crate::Edition::Genesis {
            return self.comparison(depth);
        }
        let mut span = self.conjunction(depth)?;
        while matches!(self.kind(), K::Or | K::OrSym) {
            let operator = self.bump().span;
            self.emit(Op::Branch, span);
            self.emit(Op::Bool(true), operator);
            self.emit(Op::Else, operator);
            let rhs = self.conjunction(depth)?;
            self.emit_related(Op::Join, rhs, Some(operator));
            span.end = rhs.end;
        }
        Ok(span)
    }
    fn conjunction(&mut self, depth: usize) -> Result<Span> {
        let mut span = self.inversion(depth)?;
        while matches!(self.kind(), K::And | K::AndSym) {
            let operator = self.bump().span;
            self.emit(Op::Branch, span);
            let rhs = self.inversion(depth)?;
            self.emit(Op::Else, operator);
            self.emit(Op::Bool(false), operator);
            self.emit_related(Op::Join, rhs, Some(operator));
            span.end = rhs.end;
        }
        Ok(span)
    }
    fn inversion(&mut self, depth: usize) -> Result<Span> {
        let first = self.at;
        while matches!(self.kind(), K::Not | K::Bang) {
            if self.at - first + depth >= 47 {
                return Err(self.edition.limit(self.next().span));
            }
            self.bump();
        }
        let end = self.at;
        let mut span = self.comparison(depth + end - first)?;
        for index in (first..end).rev() {
            let op = self.tokens[index].span;
            self.emit(Op::Not, op);
            span.start = op.start;
        }
        Ok(span)
    }
    fn comparison(&mut self, depth: usize) -> Result<Span> {
        let mut s = self.sum(depth)?;
        let operator = match self.kind() {
            K::Gt | K::Exceeds => Some((Op::Gt, 1)),
            K::Eq | K::Equals => Some((Op::Eq, 1)),
            K::Lt => Some((Op::Lt, 1)),
            K::Le => Some((Op::Le, 1)),
            K::Ge => Some((Op::Ge, 1)),
            K::Ne => Some((Op::Ne, 1)),
            K::Name if self.edition == crate::Edition::Evolution => self.word_comparison(),
            _ => None,
        };
        if let Some((op, tokens)) = operator {
            let span = Span::new(
                self.next().span.start,
                self.tokens[self.at + tokens - 1].span.end,
            );
            self.at += tokens;
            s.end = self.sum(depth)?.end;
            self.emit(op, span);
        }
        Ok(s)
    }
    fn word_comparison(&self) -> Option<(Op<Span, Span, Callee>, usize)> {
        if !self.at_text_word(0, b"is") {
            return None;
        }
        let kind = |offset: usize| self.tokens.get(self.at + offset).map(|t| t.kind);
        match kind(1) {
            Some(K::Not) if self.at_text_word(2, b"equal") && kind(3) == Some(K::To) => {
                Some((Op::Ne, 4))
            }
            Some(K::At) if self.at_text_word(2, b"least") => Some((Op::Ge, 3)),
            Some(K::At) if self.at_text_word(2, b"most") => Some((Op::Le, 3)),
            _ if self.at_text_word(1, b"equal") && kind(2) == Some(K::To) => Some((Op::Eq, 3)),
            _ if self.at_text_word(1, b"greater") && self.at_text_word(2, b"than") => {
                Some((Op::Gt, 3))
            }
            _ if self.at_text_word(1, b"less") && self.at_text_word(2, b"than") => {
                Some((Op::Lt, 3))
            }
            _ => None,
        }
    }
    fn sum(&mut self, depth: usize) -> Result<Span> {
        let mut s = self.product(depth)?;
        while matches!(self.kind(), K::Plus | K::PlusWord | K::Minus | K::MinusWord) {
            let t = self.bump();
            s.end = self.product(depth)?.end;
            self.emit(
                if matches!(t.kind, K::Plus | K::PlusWord) {
                    Op::Add
                } else {
                    Op::Sub
                },
                t.span,
            );
        }
        Ok(s)
    }
    fn product(&mut self, depth: usize) -> Result<Span> {
        let mut s = self.unary(depth)?;
        while matches!(
            self.kind(),
            K::Div | K::Divided | K::Mul | K::Times | K::Rem | K::Modulo
        ) {
            let t = self.bump();
            let mut operator = t.span;
            if t.kind == K::Divided {
                operator.end = self.next().span.end;
                self.need(K::By, "expected by after divided")?;
            }
            s.end = self.unary(depth)?.end;
            self.emit(
                match t.kind {
                    K::Mul | K::Times => Op::Mul,
                    K::Rem | K::Modulo => Op::Rem,
                    _ => Op::Div,
                },
                operator,
            );
        }
        Ok(s)
    }
    fn unary(&mut self, depth: usize) -> Result<Span> {
        let first = self.at;
        let (end, mut span) = loop {
            if self.kind() != K::Minus {
                let end = self.at;
                break (end, self.atom(depth + (end - first))?);
            }
            let at = self.at;
            let sign = self.bump().span;
            if self.kind() == K::Int && sign.end == self.next().span.start {
                let literal = Span::new(sign.start, self.bump().span.end);
                self.emit(Op::Int(literal), literal);
                break (at, literal);
            }
            if depth + (at - first) >= 47 {
                return Err(self.edition.limit(sign));
            }
        };
        for index in (first..end).rev() {
            let op = self.tokens[index].span;
            self.emit(Op::Neg, op);
            span.start = op.start;
        }
        Ok(span)
    }
    fn subscript(&mut self, name: Span, depth: usize) -> Result<(Span, Span)> {
        self.join();
        self.bump();
        self.emit(Op::Read(name), name);
        let index = self.expr(depth + 1)?;
        let end = self.next().span.end;
        self.need(K::BracketClose, "expected ] after array index")?;
        Ok((index, Span::new(name.start, end)))
    }
    fn array_literal(&mut self, depth: usize) -> Result<Span> {
        let start = self.bump().span;
        let opening = self.ops.len();
        self.emit(Op::ArrayStart(0, None), start);
        let mut count = 0;
        loop {
            if count == MAX_ARRAY_ELEMENTS {
                return Err(self.edition.limit(self.next().span));
            }
            let element = self.expr(depth + 1)?;
            self.emit(Op::ArrayElement(count), element);
            count += 1;
            if !self.eat(K::Comma) {
                break;
            }
        }
        let whole = Span::new(start.start, self.next().span.end);
        self.need(K::BracketClose, "expected ] after array literal")?;
        self.ops[opening].op = Op::ArrayStart(count, None);
        self.emit(Op::ArrayEnd, whole);
        Ok(whole)
    }
    fn atom(&mut self, depth: usize) -> Result<Span> {
        let t = self.next();
        let op = match t.kind {
            K::Text(id) => Op::NewText(id),
            K::Int => Op::Int(t.span),
            K::BracketOpen => return self.array_literal(depth),
            K::Some | K::None | K::Success | K::Failure if self.following() == K::Of => {
                return self.tag_constructor(depth);
            }
            K::Match if matches!(self.following(), K::MatchOption | K::MatchResult) => {
                return self.tag_match(depth);
            }
            K::Sum if self.tokens[self.at + 1].kind == K::Of => return self.aggregate(depth),
            K::New if self.tokens[self.at + 1].kind == K::RecordWord => {
                return self.record_constructor(depth);
            }
            K::Field if self.tokens[self.at + 1].kind == K::Named => {
                let (binding, field) = self.field()?;
                self.emit(Op::ReadField(binding, field), field);
                return Ok(Span::new(t.span.start, binding.end));
            }
            K::Input
                if self.edition == crate::Edition::Evolution
                    && self.at_text_word(1, b"bytes")
                    && self.at_text_word(2, b"from") =>
            {
                return self.read_bytes(depth);
            }
            K::Input
                if self.at_text_word(1, b"line")
                    && self
                        .tokens
                        .get(self.at + 2)
                        .is_some_and(|t| t.kind == K::As) =>
            {
                return self.read_line();
            }
            name if name.identifier() => return self.named_atom(depth),
            K::True | K::False => Op::Bool(t.kind == K::True),
            K::Open => {
                self.bump();
                self.expr(depth + 1)?;
                let end = self.next().span.end;
                self.need(K::Close, "expected closing parenthesis")?;
                return Ok(Span::new(t.span.start, end));
            }
            K::It => {
                return Err(self.err("G012", "a value requires an explicit name; it is reserved"));
            }
            _ => return Err(self.err("G004", "expected an operand")),
        };
        self.bump();
        self.emit(op, t.span);
        Ok(t.span)
    }

    // Keep alternative-specific work out of the atom frame, which remains
    // live across every nested expression, including in debug builds.
    fn named_atom(&mut self, depth: usize) -> Result<Span> {
        if self.edition == crate::Edition::Evolution && self.kind() == K::Name {
            if let Some(rule) = self
                .extensions
                .matched(self.bytes, &self.tokens[self.at..])
                .cloned()
            {
                return self.extension_atom(rule, depth);
            }
            if self.at_text_word(0, b"the")
                && let Some(span) = self.context_read()
            {
                return Ok(span);
            }
            // An incomplete palindrome prefix can be a value followed by a binding.
            if self.at_text_word(0, b"whether")
                && self.following().identifier()
                && self.at_text_word(2, b"is")
                && self.at_text_word(3, b"a")
                && self.at_text_word(4, b"palindrome")
            {
                return self.palindrome(depth);
            }
            if self.at_text_word(0, b"Find")
                && self.at_text_word(1, b"first")
                && self.at_text_word(2, b"occurrence")
            {
                return self.find_text(depth);
            }
            // Like Sum of, the pending assignment lookahead can leave of as a name.
            if self.at_text_word(0, b"Collect") && self.following() == K::Of {
                return self.collect(depth);
            }
            if self.at_text_word(0, b"Count")
                && self.at_text_word(1, b"elements")
                && self
                    .tokens
                    .get(self.at + 2)
                    .is_some_and(|token| token.kind == K::ForEnd)
            {
                return self.count(depth);
            }
        }
        let span = self.bump().span;
        let qualified = self.eat(K::Qualify);
        if qualified || (self.edition == crate::Edition::Evolution && self.kind() == K::Open) {
            let name = if qualified { self.identifier()? } else { span };
            self.need_joined(K::Open, "expected ( after qualified function name")?;
            let (count, end) = self.arguments(depth)?;
            self.emit(
                Op::Call(
                    Callee {
                        alias: qualified.then_some(span),
                        name,
                    },
                    count,
                ),
                name,
            );
            return Ok(Span::new(span.start, end));
        }
        if self.kind() == K::BracketOpen {
            let (index, whole) = self.subscript(span, depth)?;
            self.emit(Op::Index, index);
            return Ok(whole);
        }
        self.emit(Op::Read(span), span);
        Ok(span)
    }

    fn at_text_word(&self, offset: usize, word: &[u8]) -> bool {
        self.tokens.get(self.at + offset).is_some_and(|token| {
            token.kind == K::Name && &self.bytes[token.span.start..token.span.end] == word
        })
    }

    fn context_read(&mut self) -> Option<Span> {
        let (reference, words) = if self.following() == K::MatchResult {
            (ContextRef::Result, 2)
        } else if self.at_text_word(1, b"current") {
            if self.at_text_word(2, b"element") {
                (ContextRef::Element, 3)
            } else if self.at_text_word(2, b"index") {
                (ContextRef::Index, 3)
            } else {
                return None;
            }
        } else {
            return None;
        };
        // Preserve the boundary between an expression and a following bare binding.
        if self.tokens.get(self.at + words)?.kind == K::Assign {
            return None;
        }
        let start = self.next().span.start;
        self.at += words;
        let span = Span::new(start, self.tokens[self.at - 1].span.end);
        self.emit(Op::ContextRead(reference), span);
        Some(span)
    }

    fn palindrome(&mut self, depth: usize) -> Result<Span> {
        let start = self.bump().span.start;
        self.check_expression_depth(depth + 1)?;
        let value = self.bump().span;
        self.at += 2; // The atom lookahead already verified is a.
        let whole = Span::new(start, self.bump().span.end);
        self.emit(Op::Read(value), value);
        self.emit(Op::Intrinsic(Intrinsic::IsPalindrome, 1), whole);
        Ok(whole)
    }

    fn find_text(&mut self, depth: usize) -> Result<Span> {
        let start = self.next().span.start;
        self.at += 3; // Find first occurrence
        self.need(K::Of, "expected of after Find first occurrence")?;
        self.check_expression_depth(depth + 1)?;
        let pattern = self.identifier()?;
        self.need(K::In, "expected in after the pattern name")?;
        let haystack = self.identifier()?;
        self.need(K::End, "expected End find after the haystack name")?;
        if !self.at_text_word(0, b"find") {
            return Err(self.err("G006", "expected End find"));
        }
        let whole = Span::new(start, self.bump().span.end);
        self.emit(Op::Read(haystack), haystack);
        self.emit(Op::Read(pattern), pattern);
        self.emit(Op::Intrinsic(Intrinsic::TextIndexOf, 2), whole);
        Ok(whole)
    }

    fn record_constructor(&mut self, depth: usize) -> Result<Span> {
        let start = self.bump().span.start;
        self.bump();
        let name = self.record_name()?;
        self.need_joined(K::Open, "expected ( after record type")?;
        let (count, end) = self.arguments(depth)?;
        self.emit(Op::NewRecord(name, count), name);
        Ok(Span::new(start, end))
    }

    fn tag_constructor(&mut self, depth: usize) -> Result<Span> {
        let constructor = self.bump();
        let of = self.bump().span;
        let op = match constructor.kind {
            K::Some => Op::TagSome(TagKind::Option),
            K::Success => Op::TagSome(TagKind::Result),
            K::Failure if self.eat(K::TextType) => Op::TagErrorText,
            K::Failure => Op::TagError(self.scalar_element(TAGGED_PAYLOAD_TYPE)?),
            K::None => {
                let op = if self.eat(K::TextType) {
                    Op::TagNoneText
                } else {
                    Op::TagNone(self.scalar_element(TAGGED_PAYLOAD_TYPE)?)
                };
                let whole = Span::new(constructor.span.start, self.tokens[self.at - 1].span.end);
                self.emit(op, whole);
                return Ok(whole);
            }
            _ => unreachable!("tag constructor opener"),
        };
        self.need(K::Open, "expected ( before the constructor operand")?;
        let operand = self.expr(depth + 1)?;
        let end = self.next().span.end;
        self.need(K::Close, "expected ) after the constructor operand")?;
        self.emit_related(op, operand, Some(Span::new(constructor.span.start, of.end)));
        Ok(Span::new(constructor.span.start, end))
    }

    fn tag_match(&mut self, depth: usize) -> Result<Span> {
        let start = self.bump().span.start;
        let kind = if self.bump().kind == K::MatchOption {
            TagKind::Option
        } else {
            TagKind::Result
        };
        let selector = self.expr(depth + 1)?;
        let opening = self.match_first_arm(kind, selector)?;
        self.expr(depth + 1)?;
        self.match_second_arm(kind)?;
        self.expr(depth + 1)?;
        self.need(K::End, "expected End match after the second arm")?;
        let end = self.next().span.end;
        self.need(K::MatchEnd, "expected End match")?;
        let whole = Span::new(start, end);
        self.ops[opening].origin.related = Some(whole);
        self.emit(Op::MatchEnd, whole);
        Ok(whole)
    }

    fn match_first_arm(&mut self, kind: TagKind, selector: Span) -> Result<usize> {
        self.need(K::With, "expected with after the match selector")?;
        match kind {
            TagKind::Option => self.need(K::Some, "expected Some first and None second")?,
            TagKind::Result => self.need(K::Ok, "expected Ok first and Error second")?,
        }
        let value = self.identifier()?;
        self.need(K::Then, "expected then after the match binding")?;
        let opening = self.ops.len();
        self.emit(Op::MatchStart(kind, value), selector);
        Ok(opening)
    }

    fn match_second_arm(&mut self, kind: TagKind) -> Result<()> {
        let delimiter = self.next().span;
        let alternative = match kind {
            TagKind::Option => {
                self.need(K::None, "expected Some first and None second")?;
                None
            }
            TagKind::Result => {
                self.need(K::Error, "expected Ok first and Error second")?;
                Some(self.identifier()?)
            }
        };
        self.need(K::Then, "expected then before the second match arm")?;
        self.emit(Op::MatchElse(alternative), delimiter);
        Ok(())
    }

    fn aggregate(&mut self, depth: usize) -> Result<Span> {
        let start = self.bump().span.start;
        self.need(K::Of, "expected of after Sum")?;
        let first = self.ops.len();
        let projection = self.expr(depth + 1)?;
        let projected = self.ops.len() - first;
        self.need(K::ForEnd, "expected for after Sum projection")?;
        let (binder, index) = self.traversal_binding()?;
        self.need(K::In, "expected in after Sum binding")?;
        let source = self.identifier()?;
        self.emit(Op::Read(source), source);
        self.emit(Op::SumStart(binder, index), source);
        if self.eat(K::Where) {
            let filter = self.expr(depth + 1)?;
            self.emit(Op::SumFilter, filter);
        }
        self.need(K::End, "expected End sum")?;
        let end = self.next().span.end;
        self.need(K::SumEnd, "expected End sum")?;
        // The projection appears first in source but executes after binding and filtering.
        self.ops[first..].rotate_left(projected);
        self.emit(Op::SumEnd, projection);
        Ok(Span::new(start, end))
    }

    fn collect(&mut self, depth: usize) -> Result<Span> {
        let start = self.next().span.start;
        self.at += 2; // Collect of
        let first = self.ops.len();
        let projection = self.expr(depth + 1)?;
        let projected = self.ops.len() - first;
        self.need(K::ForEnd, "expected for after Collect projection")?;
        let (element, index) = self.traversal_binding()?;
        self.need(K::In, "expected in after Collect binding")?;
        let source = self.identifier()?;
        self.emit(Op::Read(source), source);
        self.emit(Op::CollectStart(element, index, None), source);
        if self.eat(K::Where) {
            let filter = self.expr(depth + 1)?;
            self.emit(Op::CollectFilter, filter);
        }
        let end = self.delimited_end(b"collect", "expected End collect")?;
        // The projection appears first in source but executes after binding and filtering.
        self.ops[first..].rotate_left(projected);
        self.emit(Op::CollectEnd, projection);
        Ok(Span::new(start, end))
    }

    fn count(&mut self, depth: usize) -> Result<Span> {
        let start = self.next().span.start;
        self.at += 3; // Count elements for
        let (element, index) = self.traversal_binding()?;
        self.need(K::In, "expected in after Count binding")?;
        let source = self.identifier()?;
        self.emit(Op::Read(source), source);
        self.emit(Op::CountStart(element, index), source);
        self.need(K::Where, "expected where after Count collection name")?;
        let predicate = self.expr(depth + 1)?;
        let end = self.delimited_end(b"count", "expected End count")?;
        self.emit(Op::CountEnd, predicate);
        Ok(Span::new(start, end))
    }

    fn delimited_end(&mut self, word: &[u8], message: &str) -> Result<usize> {
        self.need(K::End, message)?;
        if !self.at_text_word(0, word) {
            return Err(self.err("G006", message));
        }
        Ok(self.bump().span.end)
    }

    fn traversal_binding(&mut self) -> Result<(Span, Option<Span>)> {
        let element = self.identifier()?;
        let index = self.eat(K::At).then(|| self.identifier()).transpose()?;
        Ok((element, index))
    }

    fn arguments(&mut self, depth: usize) -> Result<(usize, usize)> {
        let mut count = 0;
        if self.kind() != K::Close {
            loop {
                self.expr(depth + 1)?;
                count += 1;
                if !self.eat(K::Comma) {
                    break;
                }
            }
        }
        let end = self.next().span.end;
        self.need(K::Close, "expected ) after arguments")?;
        Ok((count, end))
    }

    fn field(&mut self) -> Result<(Span, Span)> {
        self.bump();
        self.bump();
        let field = self.identifier()?;
        self.need(K::Of, "expected of after field name")?;
        let binding = self.identifier()?;
        Ok((binding, field))
    }
}
