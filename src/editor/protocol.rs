use super::TokenKind;
use crate::lexer::{self, Kind};
use crate::modules::{self, Graph};
use crate::source::{Diagnostic, ProjectError, Span};
use crate::{Edition, Timings, formatter, ir::Profile, parser};
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::io;
use std::path::Path;

/// Use the same parser, module graph, name resolver, typechecker and IR
/// validator as check. The caller owns the physical containment of the loader.
pub fn inspect(
    file: &Path,
    source: &str,
    profile: Profile,
    edition: Edition,
    format: bool,
    mut load: impl FnMut(&str) -> io::Result<Vec<u8>>,
) -> io::Result<String> {
    let tokens = lexer::lex(source.as_bytes(), edition).map(|(tokens, _)| tokens);
    let library = tokens.as_ref().is_ok_and(|tokens| {
        edition != Edition::Genesis
            && parser::parse(source.as_bytes(), tokens, edition, true).is_err()
            && parser::parse(source.as_bytes(), tokens, edition, false).is_ok()
    });
    let parent = file.parent().unwrap_or(Path::new(""));
    let synthetic = file
        .file_name()
        .and_then(|name| name.to_str())
        .filter(|name| library && modules::portable_path(name))
        .map(|name| {
            (
                name,
                format!("Import \"{name}\" as editor_module\nYield 0\n"),
            )
        });
    let synthetic_path = parent.join("<editor>");
    let (entry_file, entry_bytes) = match &synthetic {
        Some((_, text)) => (synthetic_path.as_path(), text.as_bytes()),
        None => (file, source.as_bytes()),
    };
    let mut captured = BTreeMap::new();
    let mut loader = |relative: &str| {
        if synthetic
            .as_ref()
            .is_some_and(|(name, _)| *name == relative)
        {
            return Ok(source.as_bytes().to_vec());
        }
        let bytes = load(relative)?;
        captured.insert(relative.to_owned(), bytes.clone());
        Ok(bytes)
    };

    let mut timing = Timings::default();
    let mut files = Vec::new();
    let mut index = None;
    let compiled = Graph::read(
        entry_file,
        entry_bytes,
        edition,
        &mut timing,
        Some(&mut loader),
        Some(usize::from(synthetic.is_some())),
    )
    .and_then(|mut graph| {
        files = graph
            .sources
            .iter()
            .map(|source| source.file.clone())
            .collect();
        index = graph.editor.take();
        crate::build_program(graph, profile, &mut timing, index.as_mut())
    });

    let mut diagnostic = None;
    let mut formatted = None;
    let mut selected = None;
    match compiled {
        Err(error) => diagnostic = Some(error),
        Ok(program) => {
            selected = index.as_ref();
            if format {
                let validate_format = || -> io::Result<String> {
                    let text =
                        formatter::format_unit(source.as_bytes(), edition, synthetic.is_none())
                            .map_err(|error| io::Error::other(error.message))?;
                    let (after_entry, module) = match &synthetic {
                        Some((name, entry)) => (entry.as_bytes(), Some(*name)),
                        None => (text.as_bytes(), None),
                    };
                    let after = crate::compile_project(
                        entry_file,
                        after_entry,
                        profile,
                        edition,
                        &mut Timings::default(),
                        |relative| {
                            if module == Some(relative) {
                                Ok(text.as_bytes().to_vec())
                            } else {
                                captured.get(relative).cloned().ok_or_else(|| {
                                    io::Error::new(
                                        io::ErrorKind::NotFound,
                                        "dependency was not captured",
                                    )
                                })
                            }
                        },
                    )
                    .map_err(io::Error::other)?;
                    if !crate::same_meaning(&program, &after) {
                        return Err(io::Error::other("canonical meaning changed"));
                    }
                    Ok(text)
                };
                match validate_format() {
                    Ok(text) => formatted = Some(text),
                    Err(_) => {
                        diagnostic = Some(ProjectError::new(
                            Diagnostic::new(
                                "FMT002",
                                "formatting",
                                Span::default(),
                                "formatter could not verify an equivalent source",
                            ),
                            file,
                            source.as_bytes(),
                        ))
                    }
                }
            }
        }
    }

    let mut coordinates = BTreeMap::new();
    coordinates.insert(file.to_path_buf(), Coordinates::new(source.as_bytes()));
    for (relative, bytes) in &captured {
        coordinates.insert(parent.join(relative), Coordinates::new(bytes));
    }
    let empty = Coordinates::new(b"");
    let locate = |path: &Path| coordinates.get(path).unwrap_or(&empty);
    let here = locate(file);

    let mut json = String::from("{\"diagnostic\":");
    if let Some(error) = diagnostic {
        encode_diagnostic(&mut json, &error, &locate);
        check_response_size(&json)?;
    } else {
        json.push_str("null");
    }

    json.push_str(",\"definitions\":[");
    if let Some(selected) = selected {
        for (n, link) in selected.references.iter().enumerate() {
            if n != 0 {
                json.push(',');
            }
            let target = &files[link.module];
            json.push_str("{\"file\":");
            quote(&mut json, &target.to_string_lossy());
            here.encode_span(&mut json, link.source, "start", "end");
            locate(target).encode_span(&mut json, link.target, "targetStart", "targetEnd");
            json.push('}');
            check_response_size(&json)?;
        }
    }
    json.push_str("],\"symbols\":[");
    if let Some(selected) = selected {
        let mut symbols = selected.symbols.clone();
        symbols.sort_by_key(|(span, _)| (span.start, span.end));
        for (n, (span, kind)) in symbols.into_iter().enumerate() {
            if n != 0 {
                json.push(',');
            }
            json.push_str("{\"name\":");
            quote(&mut json, &source[span.start..span.end]);
            write!(json, ",\"kind\":{}", kind.protocol()).unwrap();
            here.encode_span(&mut json, span, "start", "end");
            json.push('}');
            check_response_size(&json)?;
        }
    }
    json.push_str("],\"tokens\":[");
    if let Ok(tokens) = tokens {
        let mut overrides = BTreeMap::new();
        if let Some(index) = selected {
            for &(span, kind) in &index.tokens {
                overrides.insert((span.start, span.end), kind);
            }
            for link in &index.references {
                overrides.insert((link.source.start, link.source.end), link.kind);
            }
        }
        let mut first = true;
        for token in tokens {
            let span = token.span;
            let kind = overrides
                .get(&(span.start, span.end))
                .copied()
                .or_else(|| lexical_kind(token.kind));
            if let Some(kind) = kind {
                if !first {
                    json.push(',');
                }
                first = false;
                write!(json, "{{\"type\":{}", kind as usize).unwrap();
                here.encode_span(&mut json, span, "start", "end");
                json.push('}');
                check_response_size(&json)?;
            }
        }
    }
    json.push_str("],\"formatted\":");
    if let Some(text) = formatted {
        quote(&mut json, &text);
    } else {
        json.push_str("null");
    }
    json.push('}');
    check_response_size(&json)?;
    Ok(json)
}

fn lexical_kind(kind: Kind) -> Option<TokenKind> {
    use Kind::*;
    Option::Some(match kind {
        Name | Eof => return Option::None,
        Int => TokenKind::Number,
        Text(_) => TokenKind::String,
        IntType | BoolType | TextType | ArrayType | OptionType | ResultType => TokenKind::Type,
        Dot | Colon | Qualify | Comma | Open | Close | BracketOpen | BracketClose | Plus | Div
        | Gt | Assign | Eq | Minus | Mul | Rem | Lt | Bang | Ge | Le | Ne | AndSym | OrSym => {
            TokenKind::Operator
        }
        _ => TokenKind::Keyword,
    })
}

struct Coordinates<'a> {
    bytes: &'a [u8],
    lines: Vec<usize>,
    // End offset, byte-to-UTF-16 difference after this scalar, and start
    // offset. Invalid subsequences in a disk file count as replacement
    // scalars, so the prefix of a lexical error retains exact coordinates.
    scalars: Vec<(usize, usize, usize)>,
}

impl<'a> Coordinates<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        let mut lines = vec![0];
        for (offset, &byte) in bytes.iter().enumerate() {
            if byte == b'\n' || byte == b'\r' && bytes.get(offset + 1) != Some(&b'\n') {
                lines.push(offset + 1);
            }
        }
        let mut scalars = Vec::new();
        let mut start = 0;
        let mut difference = 0;
        for chunk in bytes.utf8_chunks() {
            for (relative, ch) in chunk
                .valid()
                .char_indices()
                .filter(|(_, ch)| !ch.is_ascii())
            {
                let offset = start + relative;
                difference += ch.len_utf8() - ch.len_utf16();
                scalars.push((offset + ch.len_utf8(), difference, offset));
            }
            start += chunk.valid().len();
            if !chunk.invalid().is_empty() {
                let end = start + chunk.invalid().len();
                difference += chunk.invalid().len() - 1;
                scalars.push((end, difference, start));
                start = end;
            }
        }
        Self {
            bytes,
            lines,
            scalars,
        }
    }

    fn position(&self, offset: usize, end: bool) -> (usize, usize) {
        let mut offset = offset.min(self.bytes.len());
        let next = self
            .scalars
            .partition_point(|&(boundary, _, _)| boundary <= offset);
        if let Some(&(boundary, _, start)) = self.scalars.get(next)
            && start < offset
        {
            offset = if end { boundary } else { start };
        }
        let line = self.lines.partition_point(|&start| start <= offset) - 1;
        let start = self.lines[line];
        if self.bytes.get(offset) == Some(&b'\n')
            && offset > start
            && self.bytes[offset - 1] == b'\r'
        {
            offset -= 1;
        }
        let discount = |byte| {
            let n = self
                .scalars
                .partition_point(|&(boundary, _, _)| boundary <= byte);
            if n == 0 { 0 } else { self.scalars[n - 1].1 }
        };
        (
            line,
            (offset - start) - (discount(offset) - discount(start)),
        )
    }

    fn encode_span(&self, json: &mut String, span: Span, start_key: &str, end_key: &str) {
        let (line, column) = self.position(span.start, false);
        write!(json, ",\"{start_key}\":[{line},{column}]").unwrap();
        let (line, column) = self.position(span.end, true);
        write!(json, ",\"{end_key}\":[{line},{column}]").unwrap();
    }
}

fn check_response_size(json: &str) -> io::Result<()> {
    if json.len() > 16 * 1024 * 1024 {
        return Err(io::Error::other("Syle editor response exceeds 16 MiB"));
    }
    Ok(())
}

fn encode_diagnostic<'a>(
    json: &mut String,
    error: &ProjectError,
    locate: &impl Fn(&Path) -> &'a Coordinates<'a>,
) {
    let code = &error.diagnostic;
    json.push_str("{\"file\":");
    quote(json, &error.source.to_string_lossy());
    json.push_str(",\"code\":");
    quote(json, code.code);
    json.push_str(",\"message\":");
    quote(json, &code.message);
    locate(&error.source).encode_span(json, code.span, "start", "end");
    json.push_str(",\"related\":[");
    let mut first = true;
    let mut related = |path: &Path, span, label: &str| {
        if !first {
            json.push(',');
        }
        first = false;
        json.push_str("{\"file\":");
        quote(json, &path.to_string_lossy());
        json.push_str(",\"message\":");
        quote(json, label);
        locate(path).encode_span(json, span, "start", "end");
        json.push('}');
    };
    if let Some((span, label)) = code.related {
        related(&error.source, span, label);
    }
    for item in &error.related_locations {
        related(&item.source, item.span, &item.message);
    }
    json.push_str("]}");
}

fn quote(json: &mut String, value: &str) {
    json.push('"');
    for ch in value.chars() {
        match ch {
            '"' => json.push_str("\\\""),
            '\\' => json.push_str("\\\\"),
            ch if ch <= '\u{1f}' => write!(json, "\\u{:04x}", u32::from(ch)).unwrap(),
            ch => json.push(ch),
        }
    }
    json.push('"');
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utf16_positions_count_surrogates_and_crlf() {
        let coordinates = Coordinates::new("a😀é\r\nb".as_bytes());
        assert_eq!(coordinates.position(1, false), (0, 1));
        assert_eq!(coordinates.position(3, false), (0, 1));
        assert_eq!(coordinates.position(3, true), (0, 3));
        assert_eq!(coordinates.position(8, true), (0, 4));
        assert_eq!(coordinates.position(9, false), (1, 0));
        let invalid = Coordinates::new(b"x\r\ny\r\xff");
        assert_eq!(invalid.position(5, false), (2, 0));
        assert_eq!(invalid.position(6, true), (2, 1));
    }
}
