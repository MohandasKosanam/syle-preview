use crate::source::{Diagnostic, Result, Span};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Let,
    Yield,
    Be,
    PlusWord,
    Exceeds,
    If,
    Then,
    Else,
    True,
    False,
    It,
    Name,
    Int,
    Dot,
    Colon,
    Qualify,
    Import,
    As,
    Export,
    Comma,
    Function,
    Returns,
    Return,
    FunctionEnd,
    IntType,
    BoolType,
    TextType,
    ArrayType,
    OptionType,
    ResultType,
    Borrow,
    Mutable,
    Open,
    Close,
    BracketOpen,
    BracketClose,
    Plus,
    Div,
    Gt,
    Assign,
    Eq,
    Set,
    To,
    MinusWord,
    Times,
    Divided,
    By,
    Modulo,
    Equals,
    Not,
    And,
    Or,
    Minus,
    Mul,
    Rem,
    Lt,
    Bang,
    Ge,
    Le,
    Ne,
    AndSym,
    OrSym,
    Display,
    Input,
    Text(usize),
    IfStmt,
    WhileStmt,
    End,
    Do,
    WhileEnd,
    For,
    Each,
    In,
    ForEnd,
    Sum,
    Of,
    Where,
    SumEnd,
    At,
    Record,
    New,
    RecordWord,
    Field,
    Named,
    Match,
    MatchOption,
    MatchResult,
    With,
    MatchEnd,
    Some,
    None,
    Success,
    Failure,
    Ok,
    Error,
    Eof,
}

impl Kind {
    pub fn tagged_contextual(self) -> bool {
        matches!(
            self,
            Self::OptionType
                | Self::ResultType
                | Self::Match
                | Self::MatchOption
                | Self::MatchResult
                | Self::With
                | Self::MatchEnd
                | Self::Some
                | Self::None
                | Self::Success
                | Self::Failure
                | Self::Ok
                | Self::Error
        )
    }
    pub fn contextual(self) -> bool {
        matches!(
            self,
            Self::Function
                | Self::Import
                | Self::As
                | Self::Export
                | Self::Returns
                | Self::Return
                | Self::FunctionEnd
                | Self::IntType
                | Self::BoolType
                | Self::TextType
                | Self::ArrayType
                | Self::Borrow
                | Self::Mutable
                | Self::Display
                | Self::Input
                | Self::IfStmt
                | Self::WhileStmt
                | Self::End
                | Self::Do
                | Self::WhileEnd
                | Self::For
                | Self::Each
                | Self::In
                | Self::ForEnd
                | Self::Sum
                | Self::Of
                | Self::Where
                | Self::SumEnd
                | Self::At
                | Self::Record
                | Self::New
                | Self::RecordWord
                | Self::Field
                | Self::Named
        ) || self.tagged_contextual()
    }
    pub fn identifier(self) -> bool {
        self == Self::Name || self.contextual()
    }
    pub fn reserved(self) -> bool {
        matches!(
            self,
            Self::Let
                | Self::Yield
                | Self::Be
                | Self::PlusWord
                | Self::Exceeds
                | Self::If
                | Self::Then
                | Self::Else
                | Self::True
                | Self::False
                | Self::It
                | Self::Set
                | Self::To
                | Self::MinusWord
                | Self::Times
                | Self::Divided
                | Self::By
                | Self::Modulo
                | Self::Equals
                | Self::Not
                | Self::And
                | Self::Or
        )
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Token {
    pub kind: Kind,
    pub span: Span,
}

pub const MAX_LITERAL_BYTES: usize = 65_536;

fn text_literal(bytes: &[u8], start: usize) -> Result<(String, usize)> {
    let mut at = start + 1;
    let mut decoded = String::new();
    let error = |lo, hi, message| Diagnostic::new("G014", "lexer", Span::new(lo, hi), message);
    loop {
        match bytes.get(at).copied() {
            None => return Err(error(start, at, "unterminated text literal")),
            Some(b'"') => return Ok((decoded, at + 1)),
            Some(b'\\') => {
                let escaped = match bytes.get(at + 1) {
                    Some(b'"') => '"',
                    Some(b'\\') => '\\',
                    Some(b'n') => '\n',
                    Some(b't') => '\t',
                    Some(&b) if !b.is_ascii() => {
                        let first = at + 1;
                        let width = match b {
                            0xc2..=0xdf => 2,
                            0xe0..=0xef => 3,
                            0xf0..=0xf4 => 4,
                            _ => 1,
                        };
                        let end = (first + width).min(bytes.len());
                        if let Err(e) = std::str::from_utf8(&bytes[first..end]) {
                            let size = e.error_len().unwrap_or(end - first);
                            return Err(Diagnostic::new(
                                "G007",
                                "lexer",
                                Span::new(first, first + size),
                                "invalid UTF-8 in literal",
                            ));
                        }
                        return Err(error(at, end, "invalid literal escape"));
                    }
                    _ => {
                        return Err(error(
                            at,
                            (at + 2).min(bytes.len()),
                            "invalid literal escape",
                        ));
                    }
                };
                decoded.push(escaped);
                at += 2;
            }
            Some(0..=31 | 127) => {
                return Err(error(at, at + 1, "raw control character in literal"));
            }
            _ => {
                let begin = at;
                while bytes
                    .get(at)
                    .is_some_and(|b| !matches!(b, b'"' | b'\\' | 0..=31 | 127))
                {
                    at += 1;
                }
                let run = std::str::from_utf8(&bytes[begin..at]).map_err(|e| {
                    let lo = begin + e.valid_up_to();
                    Diagnostic::new(
                        "G007",
                        "lexer",
                        Span::new(lo, lo + e.error_len().unwrap_or(at - lo)),
                        "invalid UTF-8 in literal",
                    )
                })?;
                if let Some((index, c)) = run.char_indices().find(|(_, c)| c.is_control()) {
                    return Err(error(
                        begin + index,
                        begin + index + c.len_utf8(),
                        "raw control character in literal",
                    ));
                }
                if run.len() > MAX_LITERAL_BYTES - decoded.len() {
                    return Err(crate::Edition::Evolution.limit(Span::new(start, at)));
                }
                decoded.push_str(run);
            }
        }
        if decoded.len() > MAX_LITERAL_BYTES {
            return Err(crate::Edition::Evolution.limit(Span::new(start, at)));
        }
    }
}

pub(crate) fn word_kind(word: &[u8], evolution: bool) -> Kind {
    match word {
        b"Let" => Kind::Let,
        b"Yield" => Kind::Yield,
        b"be" => Kind::Be,
        b"plus" => Kind::PlusWord,
        b"exceeds" => Kind::Exceeds,
        b"if" => Kind::If,
        b"then" => Kind::Then,
        b"else" => Kind::Else,
        b"true" => Kind::True,
        b"false" => Kind::False,
        b"it" => Kind::It,
        b"Function" if evolution => Kind::Function,
        b"Import" if evolution => Kind::Import,
        b"as" if evolution => Kind::As,
        b"Export" if evolution => Kind::Export,
        b"returns" if evolution => Kind::Returns,
        b"Return" if evolution => Kind::Return,
        b"function" if evolution => Kind::FunctionEnd,
        b"Int" if evolution => Kind::IntType,
        b"borrow" if evolution => Kind::Borrow,
        b"mutable" if evolution => Kind::Mutable,
        b"Text" if evolution => Kind::TextType,
        b"Array" if evolution => Kind::ArrayType,
        b"Option" if evolution => Kind::OptionType,
        b"Result" if evolution => Kind::ResultType,
        b"Bool" if evolution => Kind::BoolType,
        b"Display" if evolution => Kind::Display,
        b"Read" if evolution => Kind::Input,
        b"If" if evolution => Kind::IfStmt,
        b"While" if evolution => Kind::WhileStmt,
        b"End" if evolution => Kind::End,
        b"do" if evolution => Kind::Do,
        b"while" if evolution => Kind::WhileEnd,
        b"For" if evolution => Kind::For,
        b"each" if evolution => Kind::Each,
        b"in" if evolution => Kind::In,
        b"for" if evolution => Kind::ForEnd,
        b"Sum" if evolution => Kind::Sum,
        b"of" if evolution => Kind::Of,
        b"where" if evolution => Kind::Where,
        b"sum" if evolution => Kind::SumEnd,
        b"at" if evolution => Kind::At,
        b"Record" if evolution => Kind::Record,
        b"New" if evolution => Kind::New,
        b"record" if evolution => Kind::RecordWord,
        b"Field" if evolution => Kind::Field,
        b"named" if evolution => Kind::Named,
        b"Match" if evolution => Kind::Match,
        b"option" if evolution => Kind::MatchOption,
        b"result" if evolution => Kind::MatchResult,
        b"with" if evolution => Kind::With,
        b"match" if evolution => Kind::MatchEnd,
        b"Some" if evolution => Kind::Some,
        b"None" if evolution => Kind::None,
        b"Success" if evolution => Kind::Success,
        b"Failure" if evolution => Kind::Failure,
        b"Ok" if evolution => Kind::Ok,
        b"Error" if evolution => Kind::Error,
        b"Set" if evolution => Kind::Set,
        b"to" if evolution => Kind::To,
        b"minus" if evolution => Kind::MinusWord,
        b"times" if evolution => Kind::Times,
        b"divided" if evolution => Kind::Divided,
        b"by" if evolution => Kind::By,
        b"modulo" if evolution => Kind::Modulo,
        b"equals" if evolution => Kind::Equals,
        b"not" if evolution => Kind::Not,
        b"and" if evolution => Kind::And,
        b"or" if evolution => Kind::Or,
        _ => Kind::Name,
    }
}

pub fn lex(bytes: &[u8], edition: crate::Edition) -> Result<(Vec<Token>, Vec<String>)> {
    if bytes.len() > crate::source::MAX_BYTES {
        return Err(edition.limit(Span::new(0, 0)));
    }
    let evolution = edition == crate::Edition::Evolution;
    let mut literals = Vec::new();
    let mut tokens: Vec<Token> = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        let start = i;
        let b = bytes[i];
        i += 1;
        let k = match b {
            b' ' | b'\t' | b'\n' => continue,
            b'\r' if bytes.get(i) == Some(&b'\n') => {
                i += 1;
                continue;
            }
            b'"' if evolution => {
                let (value, end) = text_literal(bytes, start)?;
                i = end;
                let id = literals.len();
                literals.push(value);
                Kind::Text(id)
            }
            b'a'..=b'z' | b'A'..=b'Z' | b'_' => {
                while bytes
                    .get(i)
                    .is_some_and(|c| c.is_ascii_alphanumeric() || *c == b'_')
                {
                    i += 1;
                }
                word_kind(&bytes[start..i], evolution)
            }
            b'0'..=b'9' | b'-'
                if b != b'-' || !evolution && bytes.get(i).is_some_and(u8::is_ascii_digit) =>
            {
                let digits = start + usize::from(b == b'-');
                while bytes.get(i).is_some_and(u8::is_ascii_digit) {
                    i += 1;
                }
                let plain_end = i;
                if bytes.get(i) == Some(&b'.') && bytes.get(i + 1).is_some_and(u8::is_ascii_digit) {
                    i += 1;
                    while bytes.get(i).is_some_and(u8::is_ascii_digit) {
                        i += 1;
                    }
                } else {
                    while bytes
                        .get(i)
                        .is_some_and(|c| c.is_ascii_alphanumeric() || *c == b'_')
                    {
                        i += 1;
                    }
                }
                if i != plain_end || (bytes[digits] == b'0' && plain_end - digits > 1) {
                    return Err(Diagnostic::new(
                        "G008",
                        "lexer",
                        Span::new(start, i),
                        "invalid decimal integer spelling",
                    ));
                }
                Kind::Int
            }
            b'.' => Kind::Dot,
            b':' if evolution && bytes.get(i) == Some(&b':') => {
                i += 1;
                Kind::Qualify
            }
            b':' if evolution => Kind::Colon,
            b',' if evolution => Kind::Comma,
            b'(' => Kind::Open,
            b')' => Kind::Close,
            b'[' if evolution => Kind::BracketOpen,
            b']' if evolution => Kind::BracketClose,
            b'+' => Kind::Plus,
            b'/' => Kind::Div,
            b'>' if evolution && bytes.get(i) == Some(&b'=') => {
                i += 1;
                Kind::Ge
            }
            b'<' if evolution && bytes.get(i) == Some(&b'=') => {
                i += 1;
                Kind::Le
            }
            b'!' if evolution && bytes.get(i) == Some(&b'=') => {
                i += 1;
                Kind::Ne
            }
            b'&' if evolution && bytes.get(i) == Some(&b'&') => {
                i += 1;
                Kind::AndSym
            }
            b'|' if evolution && bytes.get(i) == Some(&b'|') => {
                i += 1;
                Kind::OrSym
            }
            b'-' if evolution => Kind::Minus,
            b'*' if evolution => Kind::Mul,
            b'%' if evolution => Kind::Rem,
            b'<' if evolution => Kind::Lt,
            b'!' if evolution => Kind::Bang,
            b'>' => Kind::Gt,
            b'=' if bytes.get(i) == Some(&b'=') => {
                i += 1;
                Kind::Eq
            }
            b'=' => Kind::Assign,
            0x20..=0x7e => {
                return Err(Diagnostic::new(
                    "G006",
                    "lexer",
                    Span::new(start, i),
                    "unexpected punctuation",
                ));
            }
            _ => {
                // The edition accepts ASCII only. Decode at most one scalar for its original span.
                let width = match b {
                    0xc2..=0xdf => 2,
                    0xe0..=0xef => 3,
                    0xf0..=0xf4 => 4,
                    _ => 1,
                };
                let end = start + width;
                let end = if bytes
                    .get(start..end)
                    .is_some_and(|s| std::str::from_utf8(s).is_ok())
                {
                    end
                } else {
                    i
                };
                return Err(Diagnostic::new(
                    "G007",
                    "lexer",
                    Span::new(start, end),
                    "unsupported source character or invalid UTF-8",
                ));
            }
        };
        if tokens.len() >= 65_536 {
            return Err(edition.limit(Span::new(start, i)));
        }
        if k == Kind::Assign
            && let Some(previous) = tokens.last_mut()
            && previous.kind.contextual()
        {
            previous.kind = Kind::Name;
        }
        tokens.push(Token {
            kind: k,
            span: Span::new(start, i),
        });
    }
    tokens.push(Token {
        kind: Kind::Eof,
        span: Span::new(i, i),
    });
    Ok((tokens, literals))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn lex(bytes: &[u8]) -> Result<Vec<Token>> {
        super::lex(bytes, crate::Edition::Genesis).map(|(tokens, _)| tokens)
    }
    #[test]
    fn coordinates_and_punctuation() {
        let t = lex(b"\t7.\r\nYield -0").unwrap();
        assert_eq!(t[1].kind, Kind::Dot);
        assert_eq!(t[2].span, Span::new(5, 10));
        assert_eq!(t[3].kind, Kind::Int);
    }
    #[test]
    fn trailing_trivia_at_the_token_limit() {
        let at_limit = "+ ".repeat(65_536);
        assert_eq!(lex(at_limit.as_bytes()).unwrap().len(), 65_537);
        assert_eq!(
            lex(format!("{at_limit}+").as_bytes()).unwrap_err().code,
            "C001"
        );
    }
    #[test]
    fn numeric_and_byte_errors() {
        for (input, end) in [(b"-1.5.".as_slice(), 4), (b"01", 2), (b"12suffix", 8)] {
            let e = lex(input).unwrap_err();
            assert_eq!((e.code, e.span), ("G008", Span::new(0, end)));
        }
        assert_eq!(lex(b"\xff").unwrap_err().code, "G007");
        assert_eq!(lex(b"\r").unwrap_err().code, "G007");
    }
}
