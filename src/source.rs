use std::{
    fmt::{self, Display, Formatter},
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Span {
    pub start: usize,
    pub end: usize,
}

impl Span {
    pub fn new(start: usize, end: usize) -> Self {
        Self { start, end }
    }
}

#[derive(Debug)]
pub struct Diagnostic {
    pub severity: &'static str,
    pub code: &'static str,
    pub phase: &'static str,
    pub span: Span,
    pub message: String,
    pub related: Option<(Span, &'static str)>,
}

impl Diagnostic {
    pub fn new(
        code: &'static str,
        phase: &'static str,
        span: Span,
        message: impl Into<String>,
    ) -> Self {
        Self {
            severity: "error",
            code,
            phase,
            span,
            message: message.into(),
            related: None,
        }
    }
    pub fn related(mut self, span: Span, label: &'static str) -> Self {
        self.related = Some((span, label));
        self
    }
    pub fn render(&self, file: &Path, bytes: &[u8]) -> String {
        // Construct the physical line index only when a diagnostic needs display coordinates.
        let coordinates = coordinates(bytes);
        let mut out = format!(
            "{}:{}: {} {} ({}) {}\n",
            file.display(),
            coordinates(self.span),
            self.severity,
            self.code,
            self.phase,
            self.message
        );
        let at = self.span.start.min(bytes.len());
        let start = bytes[..at]
            .iter()
            .rposition(|&b| b == b'\n')
            .map_or(0, |i| i + 1)
            .max(at.saturating_sub(80));
        let stop = bytes[start..]
            .iter()
            .position(|&b| b == b'\n')
            .map_or(bytes.len(), |n| {
                let lf = start + n;
                if lf > start && bytes[lf - 1] == b'\r' {
                    lf - 1
                } else {
                    lf
                }
            })
            .min(start + 160);
        for &b in &bytes[start..stop] {
            if b.is_ascii_graphic() || b == b' ' || b == b'\t' {
                out.push(char::from(b));
            } else {
                out.push_str(&format!("\\x{b:02X}"));
            }
        }
        if let Some((span, label)) = self.related {
            out.push_str(&format!("\nrelated {} {label}", coordinates(span)));
        }
        out
    }
}

fn coordinates(bytes: &[u8]) -> impl Fn(Span) -> String + '_ {
    let mut starts = vec![0];
    starts.extend(
        bytes
            .iter()
            .enumerate()
            .filter_map(|(i, &b)| (b == b'\n').then_some(i + 1)),
    );
    move |span| {
        let location = |at: usize| {
            let at = at.min(bytes.len());
            let line = starts.partition_point(|&s| s <= at);
            let prefix = &bytes[starts[line - 1]..at];
            let columns = std::str::from_utf8(prefix).map_or(prefix.len(), |s| s.chars().count());
            (line, columns + 1)
        };
        let (l, c) = location(span.start);
        let (el, ec) = location(span.end);
        format!("{l}:{c}-{el}:{ec} bytes [{},{})", span.start, span.end)
    }
}

/// A secondary location in a project diagnostic.
#[derive(Debug)]
pub struct RelatedLocation {
    pub source: PathBuf,
    pub span: Span,
    pub message: String,
}

/// A diagnostic rendered with its own source snapshot and any cross-file locations.
#[derive(Debug)]
pub struct ProjectError {
    pub diagnostic: Box<Diagnostic>,
    pub source: PathBuf,
    pub related_locations: Vec<RelatedLocation>,
    rendered: String,
}

impl ProjectError {
    pub(crate) fn new(diagnostic: Diagnostic, file: &Path, bytes: &[u8]) -> Self {
        let rendered = diagnostic.render(file, bytes);
        Self {
            diagnostic: Box::new(diagnostic),
            source: file.to_path_buf(),
            related_locations: Vec::new(),
            rendered,
        }
    }

    pub(crate) fn with_location(
        mut self,
        file: &Path,
        bytes: &[u8],
        span: Span,
        label: &str,
    ) -> Self {
        use fmt::Write;
        self.related_locations.push(RelatedLocation {
            source: file.to_path_buf(),
            span,
            message: label.to_owned(),
        });
        let location = coordinates(bytes)(span);
        let _ = write!(
            self.rendered,
            "\nrelated {}:{location} {label}",
            file.display()
        );
        self
    }

    pub fn render(&self) -> &str {
        &self.rendered
    }
}

impl Display for ProjectError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.render())
    }
}

impl std::error::Error for ProjectError {}

pub type Result<T> = std::result::Result<T, Diagnostic>;
pub const MAX_BYTES: usize = 2 * 1024 * 1024;
impl crate::Edition {
    pub(crate) fn limit(self, span: Span) -> Diagnostic {
        match self {
            Self::Genesis => limit(span),
            Self::Evolution => Diagnostic::new(
                "C001",
                "resources",
                span,
                "Evolution compiler resource limit exceeded",
            ),
        }
    }
}
pub fn limit(span: Span) -> Diagnostic {
    Diagnostic::new(
        "C001",
        "resources",
        span,
        "Genesis compiler resource limit exceeded",
    )
}

/// Append one JSON string without altering Unicode scalar values.
pub fn quote_json(json: &mut String, value: &str) {
    use std::fmt::Write as _;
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
    fn excerpts_show_bare_cr_and_strip_crlf() {
        let diag = Diagnostic::new("G007", "lexer", Span::new(0, 1), "invalid byte");
        for (source, line) in [
            (b"\r".as_slice(), "\\x0D"),
            (b"@\rnext\n", "@\\x0Dnext"),
            (b"@\r\nnext", "@"),
        ] {
            assert_eq!(
                diag.render(Path::new("a.syl"), source).lines().nth(1),
                Some(line)
            );
        }
    }
}
