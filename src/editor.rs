//! Read-only editor observations attached to the production parser and resolver.
use crate::{parser, source::Span};

// The browser shares parser observation sites without the editor protocol.
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum TokenKind {
    Keyword = 0,
    Operator = 1,
    Number = 2,
    String = 3,
    Variable = 4,
    Function = 5,
    Type = 6,
    Namespace = 7,
    Parameter = 8,
    Property = 9,
    Macro = 10,
}

#[derive(Clone, Copy)]
pub(crate) enum SymbolKind {
    Namespace,
    Function,
    Variable,
    Parameter,
    Record,
    Property,
    Vocabulary,
}

impl SymbolKind {
    fn token(self) -> TokenKind {
        match self {
            Self::Namespace => TokenKind::Namespace,
            Self::Function => TokenKind::Function,
            Self::Variable => TokenKind::Variable,
            Self::Parameter => TokenKind::Parameter,
            Self::Record => TokenKind::Type,
            Self::Property => TokenKind::Property,
            Self::Vocabulary => TokenKind::Macro,
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn protocol(self) -> usize {
        match self {
            Self::Namespace => 3,
            Self::Function => 12,
            Self::Variable | Self::Parameter => 13,
            Self::Record => 23,
            Self::Property => 7,
            Self::Vocabulary => 12,
        }
    }
}

#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
struct Reference {
    source: Span,
    module: usize,
    target: Span,
    kind: TokenKind,
}

pub(crate) struct SourceIndex {
    module: usize,
    symbols: Vec<(Span, SymbolKind)>,
    references: Vec<Reference>,
    tokens: Vec<(Span, TokenKind)>,
}

impl SourceIndex {
    pub(crate) fn new(module: usize) -> Self {
        Self {
            module,
            symbols: Vec::new(),
            references: Vec::new(),
            tokens: Vec::new(),
        }
    }

    pub(crate) fn observes(&self, module: usize) -> bool {
        self.module == module
    }

    pub(crate) fn symbol(&mut self, span: Span, kind: SymbolKind) {
        self.symbols.push((span, kind));
        self.token(span, kind.token());
    }

    pub(crate) fn token(&mut self, span: Span, kind: TokenKind) {
        self.tokens.push((span, kind));
    }

    pub(crate) fn unit(&mut self, unit: &parser::Unit) {
        for import in &unit.imports {
            self.symbol(import.alias, SymbolKind::Namespace);
        }
        for record in &unit.records {
            self.symbol(record.name, SymbolKind::Record);
            for &(field, _) in &record.fields {
                self.symbol(field, SymbolKind::Property);
            }
        }
        for function in &unit.functions {
            self.symbol(function.name, SymbolKind::Function);
            for &(parameter, _) in &function.params {
                self.symbol(parameter, SymbolKind::Parameter);
            }
            if let Some(generic) = &function.generic {
                self.token(generic.binder, TokenKind::Type);
            }
        }
        for capability in &unit.file_claims {
            self.symbol(capability.name, SymbolKind::Variable);
        }
    }

    pub(crate) fn local(&mut self, source: Span, target: Span, kind: TokenKind) {
        self.reference(source, self.module, target, kind);
    }

    pub(crate) fn reference(&mut self, source: Span, module: usize, target: Span, kind: TokenKind) {
        self.references.push(Reference {
            source,
            module,
            target,
            kind,
        });
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod protocol;
#[cfg(not(target_arch = "wasm32"))]
pub use protocol::inspect;

#[cfg(not(target_arch = "wasm32"))]
pub fn portable_overlay_path(path: &str) -> bool {
    crate::modules::portable_path(path)
}
