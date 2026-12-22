//! Source-free SYGI v5 through v14 observation. Each public entry selects one version.
use super::{
    INTEGRATED_VERSION, MAX_BYTES, MAX_ROWS, MAX_WIDE_SOURCE, ROW_BYTES, Row, at, decode_body,
    decode_function, decode_record, metadata, u16_field,
};
use std::ops::Range;

use crate::{
    ir::{FileCapability, FileMode, Import, MAX_FILE_CAPABILITIES, Module, Profile, Program},
    modules::{MAX_IMPORTS, MAX_PROJECT_BYTES, portable_path},
    source::Span,
};

const VERSION: u8 = 5;
const MAX_WIRE_BYTES: usize = 16 * 1024 * 1024;

fn take<'a>(bytes: &mut &'a [u8], n: usize) -> Result<&'a [u8], &'static str> {
    let (head, rest) = bytes.split_at_checked(n).ok_or("truncated SYGI data")?;
    *bytes = rest;
    Ok(head)
}

fn text(bytes: &[u8]) -> Result<&str, &'static str> {
    std::str::from_utf8(bytes).map_err(|_| "invalid SYGI text")
}

fn decode_literal(raw: &[u8]) -> Result<String, &'static str> {
    let mut decoded = String::with_capacity(raw.len());
    let mut chars = text(raw)?.chars();
    while let Some(c) = chars.next() {
        let value = match c {
            '\\' => match chars.next() {
                Some('n') => '\n',
                Some('t') => '\t',
                Some('"') => '"',
                Some('\\') => '\\',
                _ => return Err("invalid SYEI literal escape"),
            },
            c if c == '"' || c.is_control() => return Err("invalid SYEI literal scalar"),
            c => c,
        };
        decoded.push(value);
    }
    Ok(decoded)
}

struct Frame<'a> {
    size: usize,
    rows: Vec<Row>,
    capabilities: Vec<&'a str>,
    aliases: Vec<&'a str>,
    raw_literals: Vec<&'a [u8]>,
}

impl<'a> Frame<'a> {
    fn read(
        bytes: &mut &'a [u8],
        version: u8,
        width: u8,
        base: usize,
        literals: &mut Vec<String>,
        repeated_literals: Option<(usize, &[&[u8]])>,
    ) -> Result<Self, String> {
        let before = bytes.len();
        if take(bytes, 8)? != [b'S', b'Y', b'E', b'I', version, 2, width, 1] {
            return Err("invalid SYEI header".into());
        }
        let size = u16_field(bytes)?;
        let count = u16_field(bytes)?;
        if size > MAX_WIDE_SOURCE || count > 2 * MAX_ROWS {
            return Err("SYEI segment exceeds resource limits".into());
        }
        let encoded = take(bytes, count * ROW_BYTES)?;
        let mut rows = Vec::with_capacity(count);
        // Only source origins are rebased. Lazy links remain frame-local and
        // loop transfers stay relative to the first instruction in the body.
        let absolute = |span: Span| Span::new(base + span.start, base + span.end);
        for (i, raw) in encoded.as_chunks::<ROW_BYTES>().0.iter().enumerate() {
            let mut row = Row::decode(*raw, size, version).map_err(|e| at(version, i, e))?;
            row.origin.span = absolute(row.origin.span);
            row.origin.related = row.origin.related.map(absolute);
            rows.push(row);
        }
        let caps = u16_field(bytes)?;
        let strings = u16_field(bytes)?;
        let imports = u16_field(bytes)?;
        if caps > MAX_FILE_CAPABILITIES || strings > 32 || imports > MAX_IMPORTS {
            return Err("invalid SYEI metadata counts".into());
        }
        let mut capabilities = Vec::with_capacity(caps);
        for _ in 0..caps {
            capabilities.push(text(metadata(bytes, 48)?)?);
        }
        let mut remaining = 1024;
        let mut end = base;
        let mut spans = Vec::with_capacity(strings);
        let mut raw_literals = Vec::with_capacity(strings);
        let mut uses = rows.iter().filter(|r| matches!(r.opcode, 55 | 65 | 68));
        let first_literal = repeated_literals.map_or(literals.len(), |(first, _)| first);
        if repeated_literals
            .is_some_and(|(first, raw)| first + strings != literals.len() || raw.len() != strings)
        {
            return Err("specialization literal count differs".into());
        }
        for index in first_literal..first_literal + strings {
            let raw = metadata(bytes, remaining)?;
            let row = uses.next().ok_or("unused SYEI literal")?;
            let span = row.origin.span;
            if row.field(0) != index || span.end - span.start != raw.len() + 2 {
                return Err("invalid SYEI literal identity or origin".into());
            }
            let literal = if version >= 12 {
                if spans
                    .iter()
                    .any(|previous: &Span| previous.start < span.end && span.start < previous.end)
                {
                    return Err("overlapping SYEI literal origins".into());
                }
                spans.push(span);
                decode_literal(raw)?
            } else {
                if span.start < end
                    || raw
                        .iter()
                        .any(|b| !matches!(b, 32..=126) || matches!(b, b'"' | b'\\'))
                {
                    return Err("invalid SYEI literal origin or data".into());
                }
                end = span.end;
                text(raw)?.to_owned()
            };
            remaining -= raw.len();
            if let Some((first, previous)) = repeated_literals {
                if raw != previous[index - first] {
                    return Err("specialization literal differs".into());
                }
            } else {
                literals.push(literal);
            }
            raw_literals.push(raw);
        }
        if uses.next().is_some() {
            return Err("missing SYEI literal".into());
        }
        let mut aliases = Vec::with_capacity(imports);
        for _ in 0..imports {
            aliases.push(text(metadata(bytes, size.min(4096))?)?);
        }
        if take(bytes, 4)? != b"DONE" || before - bytes.len() > 2 * MAX_BYTES {
            return Err("incomplete or oversized SYEI frame".into());
        }
        Ok(Self {
            size,
            rows,
            capabilities,
            aliases,
            raw_literals,
        })
    }

    // Import declarations occur only at the start of the first frame, so
    // their two payload offsets are already source-relative.
    fn prelude(
        &self,
        program: &mut Program,
        module: &mut Module,
        version: u8,
    ) -> Result<usize, String> {
        let mut cursor = 0;
        let mut end = 0;
        for &alias in &self.aliases {
            let row = self.rows.get(cursor).ok_or("missing import")?;
            let path = row.origin.span;
            let alias_span = Span::new(row.field(0), row.field(1));
            if row.opcode != 71
                || row.ty != 0
                || !row.unused(3)
                || path.start < end
                || path.end >= alias_span.start
                || alias_span.start >= alias_span.end
                || alias_span.end > self.size
                || alias_span.end - alias_span.start != alias.len()
            {
                return Err(at(version, cursor, "invalid import or alias origin"));
            }
            end = alias_span.end;
            module.imports.push(Import {
                alias: alias.to_owned(),
                target: row.field(2),
                path,
                alias_span,
            });
            cursor += 1;
        }
        for &name in &self.capabilities {
            let row = self.rows.get(cursor).ok_or("missing file capability")?;
            let mode = match row {
                row if row.marker(28) => FileMode::Input,
                row if row.marker(29) => FileMode::Output,
                _ => return Err(at(version, cursor, "invalid capability declaration")),
            };
            if program.file_capabilities.len() >= MAX_FILE_CAPABILITIES
                || row.origin.span.start < end
            {
                return Err("invalid capability count or order".into());
            }
            end = row.origin.span.end;
            program.file_capabilities.push(FileCapability {
                module: program.modules.len(),
                name: name.to_owned(),
                declaration: row.origin.span,
                mode,
            });
            cursor += 1;
        }
        while self.rows.get(cursor).is_some_and(|r| r.marker(30)) {
            if program.records.len() >= 256 {
                return Err("too many SYGI records".into());
            }
            let (record, next) = decode_record(&self.rows, cursor, version)?;
            for row in &self.rows[cursor..next] {
                if row.origin.span.start < end {
                    return Err("unordered record declaration".into());
                }
                end = row.origin.span.end;
            }
            program.records.push(record);
            cursor = next;
        }
        Ok(cursor)
    }
}

// Match catalog.syl's shared declaration table (eight header cells, then
// eight cells per name) and the separate result/parameter mode table.
#[derive(Default)]
struct Catalog {
    names: usize,
    modes: usize,
}

impl Catalog {
    fn account(&mut self, rows: &[Row], paired: bool) -> Result<(), String> {
        for row in rows {
            if matches!(row.opcode, 28..=31 | 71) || (row.opcode == 25 && !paired) {
                self.names += 1;
                let span = row.origin.span;
                if self.names > 511 || span.end - span.start > 4096 {
                    return Err("SYGI declaration catalog exhausted".into());
                }
            }
            if matches!(row.opcode, 25 | 26) {
                self.modes += 1;
                if self.modes > 4096 {
                    return Err("SYGI signature catalog exhausted".into());
                }
            }
        }
        Ok(())
    }
}

fn check_specialization_origins(rows: &[Row], base: usize) -> Result<(), String> {
    let Some(head) = rows.first().filter(|row| row.opcode == 25) else {
        return Ok(());
    };
    let Some(binder) = head.origin.related else {
        return Ok(());
    };
    let parameter_end = rows
        .iter()
        .skip(1)
        .take_while(|row| row.opcode == 26)
        .count()
        + 1;
    let parameters = &rows[1..parameter_end];
    if parameters
        .first()
        .is_none_or(|row| row.origin.span.start <= binder.end)
    {
        return Err("generic binder is outside the function header".into());
    }
    let body_start = rows[parameter_end..]
        .iter()
        .map(|row| row.origin.span.start)
        .min()
        .ok_or("missing generic body")?;
    let signature_end = if head.field(3) & 8 != 0 {
        let result = base + head.field(0);
        if base + head.field(1) >= body_start
            || parameters
                .last()
                .is_some_and(|row| row.origin.span.end >= result)
        {
            return Err("generic result type is outside the function header".into());
        }
        result
    } else {
        body_start
    };
    for (i, row) in parameters.iter().enumerate() {
        if row.field(3) == 1 {
            let limit = parameters
                .get(i + 1)
                .map_or(signature_end, |next| next.origin.span.start);
            if base + row.field(1) >= limit {
                return Err("generic parameter type is outside the parameter".into());
            }
        }
    }
    Ok(())
}

struct SpecializationFrame<'a> {
    base: usize,
    size: usize,
    rows: usize,
    first_literal: usize,
    raw_literals: Vec<&'a [u8]>,
    signature: Vec<Option<Range<usize>>>,
}

impl SpecializationFrame<'_> {
    fn signature_spans(frame: &Frame<'_>) -> Vec<Option<Range<usize>>> {
        frame
            .rows
            .iter()
            .take_while(|row| matches!(row.opcode, 25 | 26))
            .map(|row| {
                let marked = if row.opcode == 25 {
                    row.field(3) & 8 != 0
                } else {
                    row.field(3) == 1
                };
                marked.then(|| row.field(0)..row.field(1))
            })
            .collect()
    }
}

struct Decoder {
    program: Program,
    version: u8,
    width: u8,
    frames: usize,
    source_bytes: usize,
    catalog: Catalog,
}

impl Decoder {
    fn module(&mut self, bytes: &mut &[u8]) -> Result<(), String> {
        let p = &mut self.program;
        let id = p.modules.len();
        let path_len = u16_field(bytes)?;
        let (length, rest) = bytes
            .split_first_chunk::<4>()
            .ok_or("truncated SYGI module")?;
        *bytes = rest;
        let source_len =
            usize::try_from(u32::from_le_bytes(*length)).map_err(|_| "invalid module length")?;
        let count = u16_field(bytes)?;
        if !(1..=256).contains(&count)
            || self.frames + count > 1024
            || source_len > crate::source::MAX_BYTES
            || self.source_bytes + source_len > MAX_PROJECT_BYTES
            || path_len > 1024
        {
            return Err("invalid SYGI module resource bounds".into());
        }
        self.frames += count;
        self.source_bytes += source_len;
        let source = text(take(bytes, path_len)?)?;
        if !portable_path(source) || (id == 0 && source.contains('/')) {
            return Err("invalid SYGI module path".into());
        }
        let mut module = Module {
            source: source.to_owned(),
            source_len,
            imports: Vec::new(),
            functions: p.functions.len()..p.functions.len(),
            records: p.records.len()..p.records.len(),
            literals: p.literals.len()..p.literals.len(),
            file_capabilities: p.file_capabilities.len()..p.file_capabilities.len(),
        };
        let mut base = 0;
        let mut pending: Option<SpecializationFrame<'_>> = None;
        for i in 0..count {
            let paired = pending.take();
            let frame_base = paired.as_ref().map_or(base, |prior| prior.base);
            let first_literal = p.literals.len();
            let frame = Frame::read(
                bytes,
                self.version,
                self.width,
                frame_base,
                &mut p.literals,
                paired
                    .as_ref()
                    .map(|prior| (prior.first_literal, prior.raw_literals.as_slice())),
            )
            .map_err(|e| format!("module {id} frame {i}: {e}"))?;
            let variant = frame
                .rows
                .first()
                .filter(|row| self.version >= 11 && row.opcode == 25)
                .map_or(0, |row| row.field(3) & 6);
            if let Some(prior) = &paired {
                if variant != 4
                    || prior.size != frame.size
                    || prior.rows != frame.rows.len()
                    || prior.signature != SpecializationFrame::signature_spans(&frame)
                {
                    return Err("invalid Bool specialization frame".into());
                }
            } else {
                if variant == 4 {
                    return Err("unpaired Bool specialization".into());
                }
                if variant == 2 {
                    if i + 1 == count || frame.size == 0 {
                        return Err("misplaced Int specialization frame".into());
                    }
                    pending = Some(SpecializationFrame {
                        base,
                        size: frame.size,
                        rows: frame.rows.len(),
                        first_literal,
                        raw_literals: frame.raw_literals.clone(),
                        signature: SpecializationFrame::signature_spans(&frame),
                    });
                }
                base += frame.size;
            }
            if self.version >= 11 {
                check_specialization_origins(&frame.rows, frame_base)?;
            }
            self.catalog.account(&frame.rows, paired.is_some())?;
            if base > source_len || (frame.size == 0 && count != 1) {
                return Err("invalid SYGI source partition".into());
            }
            let cursor = if i == 0 {
                frame.prelude(p, &mut module, self.version)?
            } else {
                if !frame.aliases.is_empty() || !frame.capabilities.is_empty() {
                    return Err("misplaced SYGI prelude metadata".into());
                }
                0
            };
            let rows = &frame.rows;
            let last = i + 1 == count;
            if rows.first().is_some_and(|r| r.opcode == 25) {
                let (function, signature, next) =
                    decode_function(rows, 0, p.profile, self.version, id)?;
                if next != rows.len() || (self.version >= 11 && p.functions.len() >= 512) {
                    return Err("invalid SYGI function partition".into());
                }
                p.functions.push(function);
                p.signatures.push(signature);
            } else if cursor < rows.len() {
                if id != 0 || !last || (i != 0 && p.functions.len() == module.functions.start) {
                    return Err("misplaced SYGI root body".into());
                }
                (p.code, p.origins) =
                    decode_body(&rows[cursor..], cursor, p.profile, false, self.version)?;
            } else if rows.is_empty() && !last {
                return Err("misplaced empty SYGI frame".into());
            }
        }
        if base != source_len || (id == 0 && p.code.is_empty()) {
            return Err("incomplete SYGI module or missing entry body".into());
        }
        module.functions.end = p.functions.len();
        module.records.end = p.records.len();
        module.literals.end = p.literals.len();
        module.file_capabilities.end = p.file_capabilities.len();
        p.modules.push(module);
        Ok(())
    }
}

/// Decode a complete source-free successor project for comparison or observation.
/// A validated graph establishes structural correctness, not source provenance.
pub fn decode_successor_for_observation(bytes: &[u8]) -> Result<Program, String> {
    decode_project(bytes, VERSION)
}

/// Decode and independently validate a SYL-040 observation artifact.
/// The returned graph conveys no native emission authority.
pub fn decode_advanced_for_observation(bytes: &[u8]) -> Result<Program, String> {
    decode_project(bytes, 6)
}

/// Decode and independently validate a SYL-041 observation artifact.
/// The returned graph conveys no native emission authority.
pub fn decode_composition_for_observation(bytes: &[u8]) -> Result<Program, String> {
    decode_project(bytes, 7)
}

/// Decode the separately versioned SYL-042 observation profile.
/// Validation grants no native emission authority.
pub fn decode_ownership_for_observation(bytes: &[u8]) -> Result<Program, String> {
    decode_project(bytes, 8)
}

/// Decode the SYL-043 type profile for independent semantic observation.
pub fn decode_types_for_observation(bytes: &[u8]) -> Result<Program, String> {
    decode_project(bytes, 9)
}

/// Decode the scalar Option and Result profile for independent semantic observation.
/// Validation checks structural origins and grants no native emission authority.
pub fn decode_tagged_for_observation(bytes: &[u8]) -> Result<Program, String> {
    decode_project(bytes, 10)
}

/// Decode a bounded generic profile for independent semantic observation.
pub fn decode_generics_for_observation(bytes: &[u8]) -> Result<Program, String> {
    decode_project(bytes, 11)
}

/// Decode general owned Text under the bounded source-free observation profile.
pub fn decode_text_for_observation(bytes: &[u8]) -> Result<Program, String> {
    decode_project(bytes, 12)
}

/// Decode the bounded capability-neutral Text intrinsic profile for observation.
pub fn decode_text_ops_for_observation(bytes: &[u8]) -> Result<Program, String> {
    decode_project(bytes, 13)
}

/// Decode owned alternatives and typed console input for independent observation.
/// Validation grants no native emission authority.
pub fn decode_integrated_for_observation(bytes: &[u8]) -> Result<Program, String> {
    decode_project(bytes, INTEGRATED_VERSION)
}

fn decode_project(mut bytes: &[u8], version: u8) -> Result<Program, String> {
    if bytes.len() > MAX_WIRE_BYTES {
        return Err("SYGI exceeds 16 MiB".into());
    }
    let [b'S', b'Y', b'G', b'I', encoded_version, width, count, 1] = *take(&mut bytes, 8)? else {
        return Err("invalid SYGI header".into());
    };
    if encoded_version != version {
        return Err("unexpected SYGI version".into());
    }
    if !(1..=MAX_IMPORTS + 1).contains(&usize::from(count)) {
        return Err("invalid SYGI module count".into());
    }
    let profile = match width {
        32 => Profile::P32,
        64 => Profile::P64,
        _ => return Err("invalid SYGI target width".into()),
    };
    let mut decoder = Decoder {
        program: Program {
            profile,
            modules: vec![],
            records: vec![],
            signatures: vec![],
            functions: vec![],
            literals: vec![],
            file_capabilities: vec![],
            code: vec![],
            origins: vec![],
            package: None,
        },
        version,
        width,
        frames: 0,
        source_bytes: 0,
        catalog: Catalog::default(),
    };
    for _ in 0..count {
        decoder.module(&mut bytes)?;
    }
    if bytes != b"DONE" {
        return Err("missing SYGI completion marker or trailing bytes".into());
    }
    let program = decoder.program;
    // Validates DFS order and depth, direct export visibility, nominal ranges,
    // exact grants, ownership, control flow, stack types and instruction IDs.
    program.validate()?;
    for module in program.modules() {
        let prefix = module.source.rfind('/').map_or(0, |i| i + 1);
        for edge in &module.imports {
            let target = &program.modules()[edge.target];
            if edge.path.end - edge.path.start != target.source.len() - prefix + 2 {
                return Err("import span disagrees with relative module path".into());
            }
        }
    }
    Ok(program)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ir::Op;

    fn row(op: u8, ty: u8, start: u8, end: u8, fields: [u16; 4]) -> [u8; ROW_BYTES] {
        let mut r = [0; ROW_BYTES];
        r[..10].copy_from_slice(&[op, ty, start, 0, end, 0, 255, 255, 255, 255]);
        for (slot, value) in r[10..].as_chunks_mut::<2>().0.iter_mut().zip(fields) {
            slot.copy_from_slice(&value.to_le_bytes());
        }
        r
    }

    fn module(wire: &mut Vec<u8>, name: &[u8], size: u32, frames: u16) {
        wire.extend((name.len() as u16).to_le_bytes());
        wire.extend(size.to_le_bytes());
        wire.extend(frames.to_le_bytes());
        wire.extend(name);
    }

    fn frame(wire: &mut Vec<u8>, size: u16, rows: &[[u8; ROW_BYTES]], tail: &[u8]) -> usize {
        wire.extend(b"SYEI\x05\x02\x40\x01");
        wire.extend(size.to_le_bytes());
        wire.extend((rows.len() as u16).to_le_bytes());
        let start = wire.len();
        wire.extend(rows.as_flattened());
        wire.extend(tail);
        wire.extend(b"DONE");
        start
    }

    #[test]
    fn integrated_wire_checks_console_effects_and_revision() {
        use crate::ir::{ConsoleEffect, ReadKind, TagKind, Ty};

        let mut wire = b"SYGI\x0e\x40\x01\x01".to_vec();
        module(&mut wire, b"main.syl", 100, 1);
        let start = frame(
            &mut wire,
            100,
            &[
                row(97, 1, 0, 13, [1, 0, 0, 0]),
                row(21, 0, 5, 6, [0, 0, 0, 0]),
                row(98, 0, 19, 20, [0, 0, 0, 0]),
                row(96, 21, 26, 52, [7, 0, 0, 0]),
                row(21, 0, 22, 23, [1, 0, 0, 0]),
                row(90, 20, 57, 69, [7, 0, 0, 0]),
                row(21, 0, 53, 54, [2, 0, 0, 0]),
                row(3, 1, 76, 77, [0, 0, 0, 0]),
                row(24, 0, 76, 77, [0; 4]),
            ],
            &[0; 6],
        );
        wire[start - 8] = INTEGRATED_VERSION;
        wire.extend(b"DONE");
        let validated = decode_integrated_for_observation(&wire).unwrap();
        let instructions = validated.instructions();
        assert_eq!(instructions[0].op, Op::ReadRequired(ReadKind::Int));
        assert_eq!(instructions[2].op, Op::Input(0));
        assert_eq!(instructions[3].op, Op::ReadLine(ReadKind::Text));
        assert_eq!(instructions[3].ty, Some(Ty::OwnedTagged(TagKind::Result)));
        assert_eq!(instructions[5].op, Op::TagNoneText);
        for index in [0, 2, 3] {
            assert_eq!(
                instructions[index].op.console_effect(),
                Some(ConsoleEffect::Stdin)
            );
        }
        for (row, field, byte) in [
            (0, 10, 6), // Invalid payload kind.
            (0, 12, 1), // Extra payload.
            (1, 0, 22), // Required read must initialize a fresh binding.
            (2, 1, 1),  // Legacy read is a complete statement.
            (2, 0, 99), // The initialized scalar slot is an ordinary binding.
            (3, 1, 20), // Recoverable Text uses Result.
            (3, 10, 2), // Read kind and result must agree.
            (5, 10, 1), // Absent owned Text has no scalar payload.
            (7, 10, 2), // Owned alternatives may not be copied as Int.
        ] {
            let mut changed = wire.clone();
            changed[start + row * ROW_BYTES + field] = byte;
            assert!(
                decode_integrated_for_observation(&changed).is_err(),
                "row {row}, byte {field}"
            );
        }
        assert!(decode_text_ops_for_observation(&wire).is_err());
        wire[4] = 13;
        wire[start - 8] = 13;
        assert!(decode_text_ops_for_observation(&wire).is_err());
        assert!(decode_integrated_for_observation(&wire).is_err());
    }

    #[test]
    fn text_intrinsic_wire_checks_exact_signature_and_revision() {
        let with_revision = |wire: &mut Vec<u8>, rows: &[[u8; ROW_BYTES]]| {
            let raw = "é".as_bytes();
            let mut metadata = vec![0, 0, 1, 0, 0, 0, 2, 0];
            metadata.extend(raw);
            let start = frame(wire, 30, rows, &metadata);
            wire[start - 8] = 13;
            start
        };
        let mut wire = b"SYGI\x0d\x40\x01\x01".to_vec();
        module(&mut wire, b"main.syl", 30, 1);
        let root = with_revision(
            &mut wire,
            &[
                row(68, 7, 4, 8, [0; 4]),
                row(21, 0, 1, 2, [0; 4]),
                row(56, 7, 23, 24, [0; 4]),
                row(95, 1, 12, 22, [0, 1, 0, 0]),
                row(24, 0, 6, 25, [0; 4]),
            ],
        );
        wire.extend(b"DONE");
        let program = decode_text_ops_for_observation(&wire).unwrap();
        assert_eq!(program.literals(), ["é"]);
        assert_eq!(
            program.instructions()[3].op,
            Op::Intrinsic(crate::ir::Intrinsic::ByteLength, 1)
        );
        assert!(decode_text_for_observation(&wire).is_err());
        for (field, invalid) in [(1, 2), (10, 9), (12, 2), (14, 1), (16, 1)] {
            let mut damaged = wire.clone();
            damaged[root + 3 * ROW_BYTES + field] = invalid;
            assert!(
                decode_text_ops_for_observation(&damaged).is_err(),
                "field {field}"
            );
        }
    }

    #[test]
    fn text_wire_preserves_owners_shared_loans_and_literal_bytes() {
        let mut wire = b"SYGI\x0c\x40\x01\x01".to_vec();
        module(&mut wire, b"main.syl", 130, 3);
        let emit = |wire: &mut Vec<u8>, size, rows: &[[u8; ROW_BYTES]], tail: &[u8]| {
            let start = frame(wire, size, rows, tail);
            wire[start - 8] = 12;
            start
        };
        emit(
            &mut wire,
            40,
            &[
                row(25, 7, 9, 13, [0; 4]),
                row(26, 7, 14, 15, [0; 4]),
                row(59, 7, 28, 29, [0; 4]),
                row(23, 0, 28, 29, [0; 4]),
                row(27, 0, 30, 39, [0; 4]),
            ],
            &[0; 6],
        );
        let read = emit(
            &mut wire,
            40,
            &[
                row(25, 1, 9, 13, [0; 4]),
                row(26, 13, 14, 15, [0; 4]),
                row(69, 7, 25, 26, [0; 4]),
                row(67, 0, 25, 26, [0; 4]),
                row(1, 1, 31, 32, [4, 0, 0, 0]),
                row(23, 0, 31, 32, [0; 4]),
                row(27, 0, 33, 40, [0; 4]),
            ],
            &[0; 6],
        );
        let raw = "é\\n".as_bytes();
        let mut trailer = vec![0, 0, 1, 0, 0, 0, raw.len() as u8, 0];
        trailer.extend(raw);
        let root = emit(
            &mut wire,
            50,
            &[
                row(68, 7, 4, 10, [0; 4]),
                row(21, 0, 1, 2, [0; 4]),
                row(56, 7, 20, 21, [0; 4]),
                row(20, 1, 15, 19, [1, 1, 0, 0]),
                row(67, 0, 15, 21, [0; 4]),
                row(59, 7, 28, 29, [0; 4]),
                row(20, 7, 23, 27, [0, 1, 0, 0]),
                row(67, 0, 23, 29, [0; 4]),
                row(1, 1, 45, 46, [2, 0, 0, 0]),
                row(24, 0, 39, 46, [0; 4]),
            ],
            &trailer,
        );
        wire.extend(b"DONE");
        let program = decode_text_for_observation(&wire).unwrap();
        assert_eq!(program.literals(), ["é\n"]);
        assert_eq!(program.instructions()[2].op, Op::Loan(0));
        assert_eq!(program.instructions()[5].op, Op::Move(0));
        assert!(decode_generics_for_observation(&wire).is_err());

        for (offset, byte) in [
            (read + ROW_BYTES + 1, 7),  // an owned slot cannot satisfy a shared input
            (read + 2 * ROW_BYTES, 59), // borrowed parameters cannot move
            (root + 2 * ROW_BYTES, 3),  // copying a Text owner
            (root + 5 * ROW_BYTES, 69), // an inspection cannot feed an owning call
            (root + 10 * ROW_BYTES + 8, 0xff), // invalid UTF-8
            (root + 10 * ROW_BYTES + 11, b'r'), // invalid escape
        ] {
            let mut invalid = wire.clone();
            invalid[offset] = byte;
            assert!(
                decode_text_for_observation(&invalid).is_err(),
                "offset {offset}"
            );
        }
    }

    #[test]
    fn generic_wire_checks_paired_frames_and_shared_literals() {
        for width in [32, 64] {
            let mut wire = b"SYGI\x0b\x40\x01\x01".to_vec();
            wire[5] = width;
            module(&mut wire, b"main.syl", 65, 3);
            let add_frame = |wire: &mut Vec<u8>, size, rows: &[[u8; ROW_BYTES]], tail: &[u8]| {
                let offset = frame(wire, size, rows, tail);
                wire[offset - 8] = 11;
                wire[offset - 6] = width;
                offset
            };
            let generic = |ty, flag: u16| {
                let mut declaration = row(25, ty, 1, 8, [25, 26, 0, flag | 8]);
                declaration[6..10].copy_from_slice(&[9, 0, 10, 0]);
                [
                    declaration,
                    row(26, ty, 12, 13, [15, 16, 0, 1]),
                    row(55, 0, 27, 30, [0; 4]),
                    row(3, ty, 31, 32, [0; 4]),
                    row(23, 0, 31, 32, [0; 4]),
                    row(27, 0, 34, 46, [0; 4]),
                ]
            };
            let text = [0, 0, 1, 0, 0, 0, 1, 0, b'!'];
            let first = add_frame(&mut wire, 50, &generic(1, 2), &text);
            let second = add_frame(&mut wire, 50, &generic(2, 4), &text);
            add_frame(
                &mut wire,
                15,
                &[
                    row(1, 1, 11, 12, [8, 0, 0, 0]),
                    row(20, 1, 6, 7, [0, 1, 0, 0]),
                    row(24, 0, 0, 13, [0; 4]),
                ],
                &[0; 6],
            );
            wire.extend(b"DONE");
            let p = decode_generics_for_observation(&wire).unwrap();
            assert_eq!(p.functions().len(), 2);
            assert_eq!(p.functions()[0].name, p.functions()[1].name);
            assert_eq!(p.functions()[0].specialization.unwrap().parameters, 1);
            assert_eq!(p.literals(), ["!"]);
            assert_eq!(p.modules()[0].literals, 0..1);
            assert!(decode_tagged_for_observation(&wire).is_err());

            for (offset, byte) in [
                (first + 16, 12),                   // swapped variant
                (second + 16, 10),                  // missing Bool frame
                (second + 16, 28),                  // reserved flag
                (second - 4, 49),                   // incorrect repeated source length
                (second + 6, 8),                    // disagreeing binder origin
                (second + ROW_BYTES + 10, 16),      // invalid type token span
                (second + 2 * ROW_BYTES + 10, 1),   // invalid literal ID
                (second + 6 * ROW_BYTES + 8, b'?'), // literal mismatch
            ] {
                let mut bad = wire.clone();
                bad[offset] = byte;
                assert!(
                    decode_generics_for_observation(&bad).is_err(),
                    "offset {offset}"
                );
            }
        }
    }

    #[test]
    fn successor_catalog_shares_declaration_and_signature_budgets() {
        let decl = |op| Row::decode(row(op, 1, 0, 1, [0; 4]), 1, VERSION).unwrap();
        let mut catalog = Catalog::default();
        catalog.account(&[decl(25); 63], false).unwrap();
        catalog.account(&[decl(26); 4032], false).unwrap();
        catalog.account(&[decl(25)], false).unwrap();
        assert!(catalog.account(&[decl(26)], false).is_err());
        let mut catalog = Catalog::default();
        catalog.account(&[decl(31); 506], false).unwrap();
        catalog
            .account(&[decl(25), decl(28), decl(29), decl(30), decl(71)], false)
            .unwrap();
        assert!(catalog.account(&[decl(31)], false).is_err());
    }

    #[test]
    fn successor_checks_segment_origins_visibility_and_metadata() {
        let mut wire = b"SYGI\x05\x40\x02\x01".to_vec();
        module(&mut wire, b"main.syl", 66_032, 3);
        let import = frame(
            &mut wire,
            33_000,
            &[row(71, 0, 7, 16, [20, 21, 1, 0])],
            &[0, 0, 0, 0, 1, 0, 1, 0, b'l'],
        );
        let function = |id, export| {
            [
                row(25, 1, 16, 17, [0, 0, 0, export]),
                row(55, 0, 39, 42, [id, 0, 0, 0]),
                row(1, 1, 50, 51, [0; 4]),
                row(23, 0, 50, 51, [0; 4]),
                row(27, 0, 52, 64, [0; 4]),
            ]
        };
        frame(
            &mut wire,
            33_000,
            &function(0, 0),
            &[0, 0, 1, 0, 0, 0, 1, 0, b'A'],
        );
        let root = frame(
            &mut wire,
            32,
            &[
                row(2, 2, 7, 11, [1, 0, 0, 0]),
                row(70, 0, 7, 11, [0; 4]),
                row(20, 1, 21, 22, [1, 0, 0, 0]),
                row(24, 0, 18, 24, [0; 4]),
            ],
            &[0; 6],
        );
        module(&mut wire, b"lib.syl", 64, 1);
        let export = frame(
            &mut wire,
            64,
            &function(1, 1),
            &[0, 0, 1, 0, 0, 0, 1, 0, b'B'],
        );
        wire.extend(b"DONE");

        let decode = decode_successor_for_observation;
        let p = decode(&wire).unwrap();
        assert_eq!(p.functions()[0].name.start, 33_016);
        assert_eq!(p.functions()[1].name.start, 16);
        assert_eq!(p.origins()[0].span, Span::new(66_007, 66_011));
        assert_eq!(p.instructions()[1].op, Op::Assert);
        assert_eq!(p.instructions()[2].op, Op::Call(1, 0));
        assert_eq!(p.literals(), ["A", "B"]);
        assert_eq!(p.modules()[1].literals, 1..2);
        let mut wrong_guard = wire.clone();
        wrong_guard[root..root + 2].copy_from_slice(&[1, 1]);
        assert_eq!(decode(&wrong_guard).unwrap_err(), "Assert requires Bool");
        for (offset, value) in [
            (4, 4),
            (5, 32),
            (10, 0xff),
            (import - 6, 32),
            (import + 4, 15),
            (import + 12, 22),
            (import + 14, 0),
            (import + 16, 1),
            (root, 1),
            (root + ROW_BYTES + 10, 1),
            (root + 2 * ROW_BYTES + 10, 2),
            (export + 16, 0),
            (export + 16, 2),
            (export + ROW_BYTES + 10, 0),
        ] {
            let mut forged = wire.clone();
            forged[offset] = value;
            assert!(decode(&forged).is_err(), "accepted byte {offset} = {value}");
        }
        for end in 0..wire.len() {
            assert!(decode(&wire[..end]).is_err(), "accepted prefix of {end}");
        }
        wire.push(0);
        assert!(decode(&wire).is_err());
    }

    #[test]
    fn advanced_context_frames_reject_incompatible_and_invalid_rows() {
        let mut input = b"SYGI\x06\x40\x01\x01".to_vec();
        module(&mut input, b"main.syl", 70, 1);
        let mut read = row(3, 1, 58, 68, [1, 0, 0, 0]);
        read[6..10].copy_from_slice(&[29, 0, 36, 0]);
        let start = frame(
            &mut input,
            70,
            &[
                row(1, 1, 8, 9, [7, 0, 0, 0]),
                row(72, 0, 8, 9, [0; 4]),
                row(1, 1, 37, 38, [8, 0, 0, 0]),
                row(72, 0, 37, 38, [1, 0, 0, 0]),
                read,
                row(24, 0, 58, 68, [0; 4]),
            ],
            &[0; 6],
        );
        input[start - 8] = 6;
        input.extend(b"DONE");
        let read = start + 4 * ROW_BYTES;
        let bind = start + ROW_BYTES;
        let p = decode_advanced_for_observation(&input).unwrap();
        assert_eq!(p.instructions()[3].op, Op::BindScalar(1));
        assert_eq!(p.origins()[4].related, Some(Span::new(29, 36)));
        assert!(decode_successor_for_observation(&input).is_err());
        for (offset, data) in [
            (4, 5),
            (start - 8, 5),
            (bind, 73),
            (bind + 1, 1),
            (bind + 10, 2),
            (bind + 12, 1),
            (read + 1, 2),
            (read + 6, 65),
            (read + 8, 60),
            (read + 10, 0),
        ] {
            let mut invalid = input.clone();
            invalid[offset] = data;
            assert!(
                decode_advanced_for_observation(&invalid).is_err(),
                "accepted byte {offset} = {data}"
            );
        }
        let mut missing_origin = input.clone();
        missing_origin[read + 6..read + 10].fill(255);
        assert!(decode_advanced_for_observation(&missing_origin).is_err());
        for n in 0..input.len() {
            assert!(
                decode_advanced_for_observation(&input[..n]).is_err(),
                "accepted prefix {n}"
            );
        }
        input.push(0);
        assert!(decode_advanced_for_observation(&input).is_err());
    }

    #[test]
    fn composition_wire_validates_regions_and_version() {
        let mut input = b"SYGI\x07\x40\x01\x01".to_vec();
        module(&mut input, b"main.syl", 100, 1);
        let mut projection = row(3, 1, 20, 39, [2, 0, 0, 0]);
        projection[6..10].copy_from_slice(&[41, 0, 42, 0]);
        let start = frame(
            &mut input,
            100,
            &[
                row(62, 0, 4, 9, [1, 1, 0, 0]),
                row(1, 1, 5, 6, [7, 0, 0, 0]),
                row(63, 0, 5, 6, [0; 4]),
                row(64, 3, 4, 9, [0; 4]),
                row(21, 0, 0, 1, [0; 4]),
                row(58, 3, 44, 45, [0; 4]),
                row(79, 1, 44, 45, [1, 2, 0, 0]),
                row(2, 2, 51, 55, [1, 0, 0, 0]),
                row(80, 0, 51, 55, [0; 4]),
                projection,
                row(81, 1, 20, 39, [0; 4]),
                row(24, 0, 15, 63, [0; 4]),
            ],
            &[0; 6],
        );
        input[start - 8] = 7;
        input.extend(b"DONE");
        let decode = decode_composition_for_observation;
        assert_eq!(
            decode(&input).unwrap().instructions()[6].op,
            Op::SumStart(1, Some(2))
        );
        assert!(decode_advanced_for_observation(&input).is_err());
        assert!(decode_successor_for_observation(&input).is_err());
        let offset = |row, byte| start + row * ROW_BYTES + byte;
        for (position, replacement) in [
            (4, 6),
            (start - 8, 6),
            (offset(5, 0), 57),
            (offset(5, 2), 43),
            (offset(6, 12), 1),
            (offset(6, 0), 82),
            (offset(7, 1), 1),
            (offset(8, 0), 81),
            (offset(8, 2), 52),
            (offset(9, 6), 21),
            (offset(9, 8), 46),
            (offset(9, 10), 0),
            (offset(10, 0), 78),
            (offset(10, 2), 21),
            (offset(10, 4), 43),
        ] {
            let mut changed = input.clone();
            changed[position] = replacement;
            assert!(
                decode(&changed).is_err(),
                "unexpected row byte {position} accepted"
            );
        }
        for n in 0..input.len() {
            assert!(decode(&input[..n]).is_err(), "accepted prefix {n}");
        }
        input.push(0);
        assert!(decode(&input).is_err());
    }

    #[test]
    fn ownership_wire_checks_moves_loans_and_collect_regions() {
        let mut input = b"SYGI\x08\x40\x01\x01".to_vec();
        module(&mut input, b"main.syl", 100, 1);
        let mut projection = row(3, 1, 20, 39, [2, 0, 0, 0]);
        projection[6..10].copy_from_slice(&[41, 0, 42, 0]);
        let start = frame(
            &mut input,
            100,
            &[
                row(62, 0, 4, 9, [1, 1, 0, 0]),
                row(1, 1, 5, 6, [7, 0, 0, 0]),
                row(63, 0, 5, 6, [0; 4]),
                row(64, 3, 4, 9, [0; 4]),
                row(21, 0, 0, 1, [0; 4]),
                row(58, 3, 44, 45, [0; 4]),
                row(82, 1, 44, 45, [1, 2, 1, 0]),
                row(2, 2, 51, 55, [1, 0, 0, 0]),
                row(83, 0, 51, 55, [0; 4]),
                projection,
                row(84, 3, 20, 39, [0; 4]),
                row(21, 0, 12, 13, [3, 0, 0, 0]),
                row(59, 3, 64, 65, [3, 0, 0, 0]),
                row(22, 0, 66, 67, [0; 4]),
                row(56, 3, 69, 70, [0; 4]),
                row(38, 1, 68, 71, [0, 1, 0, 0]),
                row(24, 0, 15, 63, [0; 4]),
            ],
            &[0; 6],
        );
        input[start - 8] = 8;
        input.extend(b"DONE");
        let decode = decode_ownership_for_observation;
        assert!(decode_composition_for_observation(&input).is_err());
        assert_eq!(
            decode(&input).unwrap().instructions()[6].op,
            Op::CollectStart(1, Some(2), Some(crate::ir::Element::Int))
        );
        assert!(decode_advanced_for_observation(&input).is_err());
        assert!(decode_successor_for_observation(&input).is_err());
        let offset = |row, byte| start + row * ROW_BYTES + byte;
        for (position, replacement) in [
            (4, 6),
            (start - 8, 6),
            (offset(5, 0), 57),
            (offset(5, 2), 43),
            (offset(6, 12), 1),
            (offset(7, 1), 1),
            (offset(8, 0), 81),
            (offset(8, 2), 52),
            (offset(9, 6), 21),
            (offset(9, 8), 46),
            (offset(9, 10), 0),
            (offset(10, 0), 78),
            (offset(10, 2), 21),
            (offset(10, 4), 43),
            (offset(6, 14), 2),
            (offset(8, 0), 80),
            (offset(10, 0), 81),
            (offset(10, 1), 1),
            (offset(12, 0), 3),
            (offset(12, 10), 9),
            (offset(12, 12), 1),
            (offset(14, 10), 3), // Loan after move
            (offset(14, 0), 59), // Move in place of loan
        ] {
            let mut changed = input.clone();
            changed[position] = replacement;
            assert!(
                decode(&changed).is_err(),
                "unexpected row byte {position} accepted"
            );
        }
        for n in 0..input.len() {
            assert!(decode(&input[..n]).is_err(), "accepted prefix {n}");
        }
        input.push(0);
        assert!(decode(&input).is_err());
    }

    #[test]
    fn tagged_wire_checks_arm_links_types_and_origins() {
        use crate::ir::{Element, TagKind, Ty};

        // Match result Success of (true) with Ok flag then if flag then 1
        // else 2 Error code then code End match
        let mut success = row(89, 19, 31, 35, [2, 0, 0, 0]);
        success[6..10].copy_from_slice(&[19, 0, 29, 0]);
        let mut opening = row(92, 2, 19, 36, [2, 0, 10, 12]);
        opening[6..10].copy_from_slice(&[6, 0, 107, 0]);
        let mut conditional = row(17, 0, 58, 62, [7, 9, 0, 0]);
        conditional[6..10].copy_from_slice(&[55, 0, 76, 0]);
        let rows = [
            row(2, 2, 31, 35, [1, 0, 0, 0]),
            success,
            opening,
            row(3, 2, 58, 62, [0; 4]),
            conditional,
            row(1, 1, 68, 69, [1, 0, 0, 0]),
            row(18, 0, 70, 74, [9, 0, 0, 0]),
            row(1, 1, 75, 76, [2, 0, 0, 0]),
            row(19, 1, 55, 76, [5, 0, 0, 0]),
            row(93, 1, 77, 82, [1, 12, 0, 0]),
            row(3, 1, 93, 97, [1, 0, 0, 0]),
            row(94, 1, 6, 107, [3, 0, 0, 0]),
            row(24, 0, 6, 107, [0; 4]),
        ];

        for width in [32, 64] {
            let mut wire = [b'S', b'Y', b'G', b'I', 10, width, 1, 1].to_vec();
            module(&mut wire, b"main.syl", 107, 1);
            let start = frame(&mut wire, 107, &rows, &[0; 6]);
            wire[start - 8] = 10;
            wire[start - 6] = width;
            wire.extend(b"DONE");
            let program = decode_tagged_for_observation(&wire).unwrap();
            assert_eq!(program.instructions()[1].op, Op::TagSome(TagKind::Result));
            assert_eq!(
                program.instructions()[1].ty,
                Some(Ty::Tagged(TagKind::Result, Element::Bool))
            );
            assert_eq!(
                program.instructions()[2].op,
                Op::MatchStart(TagKind::Result, 0)
            );
            assert_eq!(program.instructions()[9].op, Op::MatchElse(Some(1)));
            assert_eq!(program.instructions()[11].op, Op::MatchEnd);
            assert!(decode_types_for_observation(&wire).is_err());

            for (row, byte, replacement) in [
                (0, 2, 30),  // The producer starts before the constructor operand.
                (2, 2, 32),  // The selector origin excludes its producer.
                (5, 4, 79),  // The inner If's first arm crosses the match alternative.
                (9, 4, 81),  // Error requires a five-byte delimiter.
                (10, 2, 80), // The second arm starts inside the delimiter.
                (1, 1, 17),  // The constructor family and result type disagree.
                (1, 12, 1),  // Unused constructor payload must be zero.
                (2, 1, 1),   // The successful binder inherits Bool from the selector.
                (2, 14, 9),  // The alternative link points to the inner If's join.
                (9, 10, 0),  // A closed arm's binder identity cannot be reused.
                (9, 14, 1),  // Unused alternative payload must be zero.
                (10, 10, 0), // The second arm cannot read the first arm's binder.
                (11, 10, 5), // The match end must link back to the match opener.
            ] {
                let mut invalid = wire.clone();
                invalid[start + row * ROW_BYTES + byte] = replacement;
                assert!(
                    decode_tagged_for_observation(&invalid).is_err(),
                    "accepted incorrect field at row {row}, byte {byte}"
                );
            }
        }
    }

    #[test]
    fn types_wire_checks_bool_array_loans_and_mutable_places() {
        let mut input = b"SYGI\x09\x40\x01\x01".to_vec();
        module(&mut input, b"main.syl", 100, 1);
        let start = frame(
            &mut input,
            100,
            &[
                row(62, 0, 2, 8, [1, 2, 0, 0]),
                row(2, 2, 3, 7, [1, 0, 0, 0]),
                row(63, 0, 3, 7, [0; 4]),
                row(64, 8, 2, 8, [0; 4]),
                row(21, 0, 0, 1, [0; 4]),
                row(86, 8, 18, 19, [0; 4]),
                row(85, 2, 18, 19, [1, 2, 0, 0]),
                row(87, 2, 24, 25, [1, 0, 0, 0]),
                row(16, 2, 20, 25, [0; 4]),
                row(88, 0, 21, 22, [1, 0, 0, 0]),
                row(50, 0, 28, 31, [0; 4]),
                row(58, 8, 60, 61, [0; 4]),
                row(82, 2, 60, 61, [3, 65535, 2, 0]),
                row(3, 2, 42, 43, [3, 0, 0, 0]),
                row(84, 8, 42, 43, [0; 4]),
                row(21, 0, 33, 34, [4, 0, 0, 0]),
                row(56, 8, 79, 80, [4, 0, 0, 0]),
                row(38, 1, 72, 81, [0, 1, 0, 0]),
                row(24, 0, 68, 81, [0; 4]),
            ],
            &[0; 6],
        );
        input[start - 8] = 9;
        input.extend(b"DONE");
        let p = decode_types_for_observation(&input).unwrap();
        assert_eq!(p.instructions()[6].op, Op::EachMutableStart(1, Some(2)));
        assert_eq!(
            p.instructions()[12].op,
            Op::CollectStart(3, None, Some(crate::ir::Element::Bool))
        );
        assert!(decode_ownership_for_observation(&input).is_err());

        let offset = |row, byte| start + row * ROW_BYTES + byte;
        for (pos, replacement) in [
            (offset(0, 12), 1), // Wrong element kind.
            (offset(1, 1), 1),
            (offset(3, 1), 3),
            (offset(5, 0), 58), // Shared access cannot back a writable element.
            (offset(5, 1), 3),
            (offset(6, 1), 1),
            (offset(7, 0), 3), // Writable place requires an explicit read.
            (offset(7, 10), 2),
            (offset(9, 0), 22),
            (offset(9, 10), 2),
            (offset(12, 14), 1),
            (offset(14, 1), 3),
            (offset(16, 10), 0), // Read the wrong owner.
        ] {
            let mut broken = input.clone();
            broken[pos] = replacement;
            if pos != offset(16, 10) {
                assert!(
                    decode_types_for_observation(&broken).is_err(),
                    "invalid field {pos}"
                );
            } else {
                // Both owners are live and typed alike here, so this substitution
                // is structurally valid and would require a changed manifest hash.
                assert!(decode_types_for_observation(&broken).is_ok());
            }
        }
        input.pop();
        assert!(decode_types_for_observation(&input).is_err());
    }
}
