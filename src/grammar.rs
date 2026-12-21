//! Bounded, source-local templates for ordinary Evolution calls.
use crate::ir::Callee;
use crate::lexer::{Kind, Token, word_kind};
use crate::source::{Diagnostic, Result, Span};

const MAX_DEFINITIONS: usize = 64;
const MAX_ACTIVE: usize = 32;
const MAX_PATTERN_BYTES: usize = 160;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Part<'a> {
    Word(&'a [u8]),
    Hole(&'a [u8]),
}

#[derive(Clone)]
pub(crate) struct Rule<'a> {
    pub parts: Vec<Part<'a>>,
    pub target: Callee,
    pub arity: usize,
    pub pattern: Span,
    pub name_span: Span,
    prefix: usize,
}

struct Definition<'a> {
    name: &'a [u8],
    version: u16,
    rule: Rule<'a>,
}

#[derive(Default)]
pub(crate) struct Registry<'a> {
    definitions: Vec<Definition<'a>>,
    active: Vec<(usize, Span)>,
}

fn error(code: &'static str, span: Span, message: &str) -> Diagnostic {
    Diagnostic::new(code, "grammar extension", span, message)
}

fn identifier(bytes: &[u8]) -> bool {
    bytes
        .first()
        .is_some_and(|b| b.is_ascii_alphabetic() || *b == b'_')
        && bytes
            .iter()
            .all(|b| b.is_ascii_alphanumeric() || *b == b'_')
        && word_kind(bytes, true).identifier()
}

impl<'a> Registry<'a> {
    pub fn define(
        &mut self,
        bytes: &'a [u8],
        name: Span,
        version: u16,
        pattern: Span,
        target: Callee,
        mapping: &[Span],
    ) -> Result<()> {
        let name_word = &bytes[name.start..name.end];
        if let Some(first) = self
            .definitions
            .iter()
            .find(|d| d.name == name_word && d.version == version)
        {
            return Err(
                error("G009", name, "duplicate expression definition and version")
                    .related(first.rule.pattern, "first definition"),
            );
        }
        if self.definitions.len() == MAX_DEFINITIONS {
            return Err(error(
                "C001",
                name,
                "a source supports at most 64 expression definitions",
            ));
        }
        let raw = &bytes[pattern.start + 1..pattern.end - 1];
        if raw.len() > MAX_PATTERN_BYTES {
            return Err(error(
                "C001",
                pattern,
                "an expression template supports at most 160 bytes",
            ));
        }
        let invalid = |message| error("G018", pattern, message);
        let mut parts = Vec::new();
        let mut holes = Vec::new();
        let mut words = 0;
        for item in raw.split(|b| *b == b' ') {
            if let Some(hole) = item.strip_prefix(b"{").and_then(|h| h.strip_suffix(b"}")) {
                if !identifier(hole) || holes.contains(&hole) {
                    return Err(invalid(
                        "template slots must have distinct valid identifier names",
                    ));
                }
                if !matches!(parts.last(), Some(Part::Word(_))) {
                    return Err(invalid("each slot must follow a fixed word"));
                }
                holes.push(hole);
                parts.push(Part::Hole(hole));
            } else {
                if item.is_empty() || !item.iter().all(u8::is_ascii_lowercase) {
                    return Err(invalid(
                        "use lowercase ASCII words, braced slots and single spaces",
                    ));
                }
                if matches!(
                    item,
                    b"is"
                        | b"current"
                        | b"whether"
                        | b"repeat"
                        | b"compute"
                        | b"increase"
                        | b"decrease"
                        | b"exit"
                        | b"continue"
                        | b"define"
                        | b"use"
                ) || !matches!(word_kind(item, true), Kind::Name | Kind::Of | Kind::With)
                {
                    return Err(error(
                        "G003",
                        pattern,
                        "template word conflicts with core grammar",
                    ));
                }
                words += 1;
                parts.push(Part::Word(item));
            }
        }
        let prefix = parts
            .iter()
            .take_while(|part| matches!(part, Part::Word(_)))
            .count();
        if !(2..=8).contains(&prefix)
            || !parts
                .iter()
                .take(2)
                .all(|part| matches!(part, Part::Word(word) if word_kind(word, true) == Kind::Name))
            || !(1..=4).contains(&holes.len())
            || words > 12
            || !matches!(parts.last(), Some(Part::Hole(_)))
        {
            return Err(invalid(
                "use two to eight leading words with two ordinary names first, one to four slots, at most twelve fixed words, and a final slot",
            ));
        }
        if !mapping
            .iter()
            .map(|s| &bytes[s.start..s.end])
            .eq(holes.iter().copied())
        {
            return Err(error(
                "G018",
                target.name,
                "target arguments must list the template slots exactly once, in order",
            )
            .related(pattern, "template slots"));
        }
        self.definitions.push(Definition {
            name: name_word,
            version,
            rule: Rule {
                parts,
                target,
                arity: holes.len(),
                pattern,
                name_span: name,
                prefix,
            },
        });
        Ok(())
    }

    pub fn activate(
        &mut self,
        bytes: &[u8],
        name: Span,
        version: u16,
        use_span: Span,
    ) -> Result<Span> {
        let spelling = &bytes[name.start..name.end];
        let selected = self
            .definitions
            .iter()
            .position(|d| d.name == spelling && d.version == version)
            .ok_or_else(|| {
                error(
                    "G019",
                    use_span,
                    "this source has no expression definition with that name and version",
                )
            })?;
        let choice = &self.definitions[selected];
        for &(earlier, origin) in &self.active {
            let previous = &self.definitions[earlier];
            if earlier == selected {
                return Err(
                    error("G009", use_span, "expression version is already active")
                        .related(origin, "previous activation"),
                );
            }
            if choice.name == previous.name {
                return Err(error(
                    "G003",
                    use_span,
                    "only one version of an expression may be active",
                )
                .related(origin, "other active version"));
            }
            let common = choice.rule.prefix.min(previous.rule.prefix);
            if choice.rule.parts[..common] == previous.rule.parts[..common] {
                return Err(error(
                    "G003",
                    use_span,
                    "expression prefix overlaps an active expression",
                )
                .related(origin, "conflicting activation"));
            }
        }
        if self.active.len() == MAX_ACTIVE {
            return Err(error(
                "C001",
                use_span,
                "a source supports at most 32 active expressions",
            ));
        }
        self.active.push((selected, use_span));
        Ok(choice.rule.name_span)
    }

    pub fn matched(&self, bytes: &[u8], tokens: &[Token]) -> Option<&Rule<'a>> {
        self.active.iter().map(|&(id, _)| &self.definitions[id].rule).find(|rule| {
            rule.parts[..rule.prefix].iter().enumerate().all(|(at, part)| {
                matches!(part, Part::Word(word) if word_matches(bytes, tokens.get(at..).unwrap_or_default(), word))
            })
        })
    }

    pub fn targets(&self) -> Vec<(Callee, usize)> {
        self.definitions
            .iter()
            .map(|d| (d.rule.target, d.rule.arity))
            .collect()
    }
}

pub(crate) fn word_matches(bytes: &[u8], tail: &[Token], word: &[u8]) -> bool {
    tail.first().is_some_and(|token| {
        token.kind == word_kind(word, true)
            && &bytes[token.span.start..token.span.end] == word
            && !tail.get(1).is_some_and(|next| next.kind == Kind::Assign)
    })
}
