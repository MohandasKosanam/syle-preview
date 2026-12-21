//! Edition-aware whitespace formatting using the production lexer and parser.
//!
//! Formatting preserves every source token's spelling and all whitespace
//! distinctions that affect the grammar. It never inserts or removes periods,
//! rewrites an English phrase, or changes escaped or Unicode literal contents.

use crate::Edition;
use crate::lexer::{self, Kind, Token};
use crate::parser::{self, Layout};
use crate::source::{Diagnostic, MAX_BYTES, Result, Span};

const INDENT: &str = "    ";

/// Format a syntactically valid entry or an imported source unit.
///
/// Callers that know the unit's role should use [`format_unit`]. Semantic
/// validation, including profile-specific checks and import resolution, is
/// performed through the compiler by callers with the relevant context.
pub fn format_source(bytes: &[u8], edition: Edition) -> Result<String> {
    let (tokens, _) = lexer::lex(bytes, edition)?;
    match parser::layout(bytes, &tokens, edition, true) {
        Ok(layout) => render(bytes, &tokens, layout, edition, true),
        Err(entry_error) if edition != Edition::Genesis => {
            match parser::layout(bytes, &tokens, edition, false) {
                Ok(layout) => render(bytes, &tokens, layout, edition, false),
                Err(_) => Err(entry_error),
            }
        }
        Err(entry_error) => Err(entry_error),
    }
}

/// Format a source whose role (entry or imported unit) is already known.
pub fn format_unit(bytes: &[u8], edition: Edition, entry: bool) -> Result<String> {
    let (tokens, _) = lexer::lex(bytes, edition)?;
    let layout = parser::layout(bytes, &tokens, edition, entry)?;
    render(bytes, &tokens, layout, edition, entry)
}

fn render(
    bytes: &[u8],
    tokens: &[Token],
    layout: Layout,
    edition: Edition,
    entry: bool,
) -> Result<String> {
    let mut out = String::with_capacity(bytes.len());
    let mut depth = 0;
    for (index, current) in tokens.iter().enumerate() {
        if current.kind == Kind::Eof {
            break;
        }
        let spelling = std::str::from_utf8(token_bytes(bytes, current))
            .expect("the lexer validated source token bytes");
        if index > 0 {
            let previous = &tokens[index - 1];
            let gap = &bytes[previous.span.end..current.span.start];
            let line_breaks = gap.iter().filter(|&&byte| byte == b'\n').count();
            if let Some(next_depth) = layout.lines[index] {
                depth = next_depth;
                new_line(&mut out, depth, line_breaks > 1);
            } else if numeric_minus(previous, current, bytes) {
                // A separated prefix minus and digit token is not a signed
                // literal in Evolution. Keep the original adjacency exactly.
                if !gap.is_empty() {
                    if line_breaks > 0 {
                        new_line(&mut out, depth + 1, line_breaks > 1);
                    } else {
                        out.push(' ');
                    }
                }
            } else if current.kind == Kind::Dot {
                // A trailing period belongs to the preceding statement.
            } else if line_breaks > 0 {
                let continuation = !matches!(current.kind, Kind::Close | Kind::BracketClose);
                new_line(&mut out, depth + usize::from(continuation), line_breaks > 1);
            } else if !layout.joins[index] && !punctuation_join(previous.kind, current.kind) {
                out.push(' ');
            }
        } else {
            depth = layout.lines[index].unwrap_or(0);
        }
        if out.len() + spelling.len() >= MAX_BYTES {
            return Err(edition.limit(current.span));
        }
        out.push_str(spelling);
    }
    if !out.is_empty() {
        out.push('\n');
    }

    // The grammar parser's layout marks are advisory. Independently relex the
    // exact candidate bytes, compare all tokens and grammar-sensitive gaps, and
    // reparse in the same edition and source role before returning the result.
    verify(bytes, tokens, out.as_bytes(), edition, entry)?;
    Ok(out)
}

fn new_line(out: &mut String, depth: usize, paragraph: bool) {
    out.push('\n');
    if paragraph {
        out.push('\n');
    }
    for _ in 0..depth {
        out.push_str(INDENT);
    }
}

fn punctuation_join(previous: Kind, current: Kind) -> bool {
    matches!(
        current,
        Kind::Comma | Kind::Colon | Kind::Close | Kind::BracketClose | Kind::Qualify
    ) || matches!(
        previous,
        Kind::Open | Kind::BracketOpen | Kind::Qualify | Kind::Bang
    )
}

fn token_bytes<'a>(bytes: &'a [u8], token: &Token) -> &'a [u8] {
    &bytes[token.span.start..token.span.end]
}

fn numeric_minus(previous: &Token, current: &Token, bytes: &[u8]) -> bool {
    previous.kind == Kind::Minus
        && token_bytes(bytes, current)
            .first()
            .is_some_and(u8::is_ascii_digit)
}

fn invariant_error() -> Diagnostic {
    Diagnostic::new(
        "G006",
        "formatter",
        Span::default(),
        "formatting could not preserve the source grammar",
    )
}

fn verify(
    original: &[u8],
    tokens: &[Token],
    formatted: &[u8],
    edition: Edition,
    entry: bool,
) -> Result<()> {
    let (result, _) = lexer::lex(formatted, edition).map_err(|_| invariant_error())?;
    if result.len() != tokens.len() {
        return Err(invariant_error());
    }
    for (index, (before, after)) in tokens.iter().zip(&result).enumerate() {
        if before.kind != after.kind
            || token_bytes(original, before) != token_bytes(formatted, after)
        {
            return Err(invariant_error());
        }
        if index > 0 {
            let previous = &tokens[index - 1];
            if numeric_minus(previous, before, original)
                && (previous.span.end == before.span.start)
                    != (result[index - 1].span.end == after.span.start)
            {
                return Err(invariant_error());
            }
        }
    }
    parser::parse(formatted, &result, edition, entry).map_err(|_| invariant_error())?;
    Ok(())
}
