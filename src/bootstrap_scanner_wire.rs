//! Source-free validation of scanner bootstrap interchanges.
mod successor;
pub use successor::{
    decode_advanced_for_observation, decode_composition_for_observation,
    decode_generics_for_observation, decode_integrated_for_observation,
    decode_ownership_for_observation, decode_successor_for_observation,
    decode_tagged_for_observation, decode_text_for_observation, decode_text_ops_for_observation,
    decode_types_for_observation,
};

use crate::{
    ir::{
        Element, FileCapability, FileMode, Function, Instruction, MAX_ARRAY_ELEMENTS,
        MAX_PARAMETERS, Module, Op, Origin, Parameter, Profile, Program, ReadKind, Record,
        Signature, Specialization, TagKind, Ty,
    },
    source::Span,
};

pub const MAX_BYTES: usize = 36_864;
const ROW_BYTES: usize = 18;
const MAX_SOURCE: usize = 12_288;
const MAX_WIDE_SOURCE: usize = 36_855;
const MAX_ROWS: usize = 2_000;
const INTEGRATED_VERSION: u8 = 14;

#[derive(Clone, Copy)]
struct Row {
    opcode: u8,
    ty: u8,
    origin: Origin,
    payload: [u8; 8],
}

impl Row {
    fn decode(
        bytes: [u8; ROW_BYTES],
        source_len: usize,
        version: u8,
    ) -> Result<Self, &'static str> {
        let [opcode, ty, a, b, c, d, e, f, g, h, payload @ ..] = bytes;
        let span = |a, b| Span::new(word(a), word(b));
        let valid = |span: Span| span.start < span.end && span.end <= source_len;
        let primary = span([a, b], [c, d]);
        let largest_tag = if version >= INTEGRATED_VERSION {
            21
        } else if version >= 10 {
            19
        } else if version >= 9 {
            10
        } else if version >= 4 {
            7
        } else {
            6
        };
        if !valid(primary) || ty > largest_tag {
            return Err("invalid origin or type tag");
        }
        let related = match span([e, f], [g, h]) {
            related if related.start == 65535 && related.end == 65535 => None,
            related if matches!(opcode, 17 | 19) && valid(related) => Some(related),
            related
                if version >= 11
                    && opcode == 25
                    && valid(related)
                    && related.start > primary.end =>
            {
                Some(related)
            }
            related
                if version >= 10
                    && matches!(opcode, 89 | 91)
                    && valid(related)
                    && related.end <= primary.start =>
            {
                Some(related)
            }
            related
                if version >= 10
                    && opcode == 92
                    && valid(related)
                    && related.start < primary.start
                    && related.end > primary.end =>
            {
                Some(related)
            }
            related
                if version >= 6
                    && (opcode == 3 || (version >= 9 && opcode == 87))
                    && matches!(ty, 1 | 2)
                    && valid(related)
                    && (version >= 7 || related.end <= primary.start) =>
            {
                Some(related)
            }
            _ => return Err("invalid related origin"),
        };
        let flags = word([payload[6], payload[7]]);
        if version >= 11 {
            let marked = (opcode == 25 && flags & 8 != 0) || (opcode == 26 && flags == 1);
            if marked {
                let signature_type = span([payload[0], payload[1]], [payload[2], payload[3]]);
                if !valid(signature_type)
                    || signature_type.start <= primary.end
                    || payload[4..6] != [0, 0]
                {
                    return Err("invalid generic signature type origin");
                }
            }
        }
        Ok(Self {
            opcode,
            ty,
            origin: Origin {
                span: primary,
                related,
            },
            payload,
        })
    }

    fn field(self, index: usize) -> usize {
        word([self.payload[index * 2], self.payload[index * 2 + 1]])
    }

    fn unused(self, words: usize) -> bool {
        self.payload[words * 2..].iter().all(|&value| value == 0)
    }

    fn typed_payload(self, words: usize, version: u8) -> bool {
        if version >= 4 && self.ty == 4 {
            self.payload[words * 2..4].iter().all(|&value| value == 0) && self.field(3) == 0
        } else {
            self.unused(words)
        }
    }

    fn result(self, version: u8) -> Result<Option<Ty>, &'static str> {
        match self.ty {
            0 => Ok(None),
            1 => Ok(Some(Ty::Int)),
            2 => Ok(Some(Ty::Bool)),
            3 => Ok(Some(Ty::Array(Element::Int))),
            8 if version >= 9 => Ok(Some(Ty::Array(Element::Bool))),
            16 if version >= 10 => Ok(Some(Ty::Tagged(TagKind::Option, Element::Int))),
            17 if version >= 10 => Ok(Some(Ty::Tagged(TagKind::Option, Element::Bool))),
            18 if version >= 10 => Ok(Some(Ty::Tagged(TagKind::Result, Element::Int))),
            19 if version >= 10 => Ok(Some(Ty::Tagged(TagKind::Result, Element::Bool))),
            20 if version >= INTEGRATED_VERSION => Ok(Some(Ty::OwnedTagged(TagKind::Option))),
            21 if version >= INTEGRATED_VERSION => Ok(Some(Ty::OwnedTagged(TagKind::Result))),
            4 if version < 4 => Ok(Some(Ty::Record(0))),
            4 if matches!(self.opcode, 3 | 20 | 25 | 26 | 39) => {
                Ok(Some(Ty::Record(self.field(2))))
            }
            7 if version >= 12 && matches!(self.opcode, 20 | 25 | 56 | 59) => Ok(Some(Ty::Text)),
            7 if version >= 13 && self.opcode == 95 => Ok(Some(Ty::Text)),
            7 if version >= INTEGRATED_VERSION && matches!(self.opcode, 92 | 94 | 97) => {
                Ok(Some(Ty::Text))
            }
            7 if version >= 4 && matches!(self.opcode, 68 | 69) => Ok(Some(Ty::Text)),
            _ => Err("borrow mode outside a parameter"),
        }
    }

    fn marker(self, op: u8) -> bool {
        self.opcode == op && self.ty == 0 && self.unused(0)
    }

    fn instruction(self, profile: Profile, version: u8) -> Result<Instruction, &'static str> {
        use Op::*;
        let integer = i64::from_le_bytes(self.payload);
        let a = self.field(0);
        let b = self.field(1);
        let scalar = |value| match value {
            1 => Ok(Element::Int),
            2 => Ok(Element::Bool),
            _ => Err("invalid tagged payload type"),
        };
        let family = |value| match value {
            1 => Ok(TagKind::Option),
            2 => Ok(TagKind::Result),
            _ => Err("invalid tagged family"),
        };
        let op = match self.opcode {
            1 if profile.fits(integer) => Int(integer),
            2 if (0..=1).contains(&integer) => Bool(integer == 1),
            3 if self.typed_payload(1, version) => Read(a),
            4..=16 if self.unused(0) => [Add, Sub, Mul, Div, Rem, Neg, Lt, Le, Gt, Ge, Eq, Ne, Not]
                [usize::from(self.opcode - 4)],
            17 if self.unused(2) => Branch,
            18 if self.unused(1) => Else,
            19 if self.unused(1) => Join,
            20 if self.typed_payload(2, version) && b <= MAX_PARAMETERS => Call(a, b),
            21 if self.unused(1) => Bind(a),
            22 if self.unused(1) => Update(a),
            23 if self.unused(0) => Return,
            24 if self.unused(0) => Yield,
            33 if self.unused(0) => Index,
            34 if self.unused(1) => ReserveArray(a),
            35 if self.unused(0) => IndexCheck,
            36 if self.unused(0) => IndexWrite,
            37 if a == 0 && b == 2 && self.unused(2) => {
                let kind = if version >= 9 && self.ty == 8 {
                    crate::ir::Intrinsic::NewBoolArray
                } else {
                    crate::ir::Intrinsic::NewIntArray
                };
                Intrinsic(kind, b)
            }
            38 if a == 0 && b == 1 && self.unused(2) => {
                Intrinsic(crate::ir::Intrinsic::ArrayLength, b)
            }
            39 if b <= 8
                && self.typed_payload(2, version)
                && (version < 4 || self.ty == 4)
                && (if version >= 4 { self.field(2) } else { 0 }) == a =>
            {
                NewRecord(a, b)
            }
            40 if self.unused(2) => ReadField(a, i64::try_from(b).unwrap()),
            41..=48 if self.unused(0) => [
                IfStart,
                Otherwise,
                EndIf,
                LoopHead,
                LoopTest,
                EndLoop,
                RepeatStart,
                RepeatEnd,
            ][usize::from(self.opcode - 41)],
            49 if self.unused(1) => EachStart(a, None),
            50 if self.unused(0) => EachEnd,
            51 if self.unused(1) => ExitLoop(a),
            52 if self.unused(1) => ContinueLoop(a),
            53 if self.unused(1) => ReadBytes(a),
            54 if self.unused(1) => WriteBytes(a),
            55 if self.unused(1) => DisplayText(a),
            56 if self.unused(1) => Loan(a),
            57 if self.unused(1) => ExclusiveLoan(a),
            58 if self.unused(1) => TraversalLoan(a),
            59 if version >= 4
                && (self.ty == 3
                    || (version >= 9 && self.ty == 8)
                    || (version >= 12 && self.ty == 7)
                    || (version >= INTEGRATED_VERSION && matches!(self.ty, 20 | 21)))
                && self.unused(1) =>
            {
                Move(a)
            }
            61 if version >= 4 && self.unused(2) => WriteField(a, i64::try_from(b).unwrap()),
            62 if version >= 4
                && self.unused(2)
                && (b == 1 || (version >= 9 && b == 2))
                && (1..=MAX_ARRAY_ELEMENTS).contains(&a) =>
            {
                ArrayStart(a, Some(if b == 1 { Element::Int } else { Element::Bool }))
            }
            63 if version >= 4 && self.unused(1) && a < MAX_ARRAY_ELEMENTS => ArrayElement(a),
            64 if version >= 4 && self.unused(0) => ArrayEnd,
            65 if version >= 4 && self.unused(1) => DisplayTextPart(a),
            66 if version >= 4 && self.unused(0) => DisplayPart,
            67 if version >= 4 && self.unused(0) => Display,
            68 if version >= 4 && self.ty == 7 && self.unused(1) => NewText(a),
            69 if version >= 4 && self.ty == 7 && self.unused(1) => Inspect(a),
            70 if version >= 5 && self.marker(70) => Assert,
            72 if version >= 6 && self.ty == 0 && self.unused(1) => BindScalar(a),
            76 if version >= 6
                && (self.ty == 1 || (version >= 9 && self.ty == 2))
                && b == a + 1
                && self.unused(2) =>
            {
                EachStart(a, Some(b))
            }
            77 | 79
                if version >= 7
                    && (self.ty == 1 || (version >= 9 && self.ty == 2))
                    && (b == 65535 || b == a + 1)
                    && self.unused(2) =>
            {
                let index = (b != 65535).then_some(b);
                if self.opcode == 77 {
                    CountStart(a, index)
                } else {
                    SumStart(a, index)
                }
            }
            78 if version >= 7 && self.ty == 1 && self.unused(0) => CountEnd,
            80 if version >= 7 && self.marker(80) => SumFilter,
            81 if version >= 7 && self.ty == 1 && self.unused(0) => SumEnd,
            82 if version >= 8
                && (self.ty == 1 || (version >= 9 && self.ty == 2))
                && (b == 65535 || b == a + 1)
                && (self.field(2) == 1 || (version >= 9 && self.field(2) == 2))
                && self.unused(3) =>
            {
                CollectStart(
                    a,
                    (b != 65535).then_some(b),
                    Some(if self.field(2) == 1 {
                        Element::Int
                    } else {
                        Element::Bool
                    }),
                )
            }
            83 if version >= 8 && self.marker(83) => CollectFilter,
            84 if version >= 8
                && (self.ty == 3 || (version >= 9 && self.ty == 8))
                && self.unused(0) =>
            {
                CollectEnd
            }
            85 if version >= 9
                && matches!(self.ty, 1 | 2)
                && (b == 65535 || b == a + 1)
                && self.unused(2) =>
            {
                EachMutableStart(a, (b != 65535).then_some(b))
            }
            86 if version >= 9 && matches!(self.ty, 3 | 8) && self.unused(1) => {
                MutableTraversalLoan(a)
            }
            87 if version >= 9 && matches!(self.ty, 1 | 2) && self.unused(1) => ReadElement(a),
            88 if version >= 9 && self.ty == 0 && self.unused(1) => WriteElement(a),
            89 if version >= 10
                && (matches!(self.ty, 16..=19)
                    || (version >= INTEGRATED_VERSION && matches!(self.ty, 20 | 21)))
                && self.unused(1)
                && self.origin.related.is_some() =>
            {
                TagSome(family(a)?)
            }
            90 if version >= 10 && matches!(self.ty, 16 | 17) && self.unused(1) => {
                TagNone(scalar(a)?)
            }
            90 if version >= INTEGRATED_VERSION && self.ty == 20 && a == 7 && self.unused(1) => {
                TagNoneText
            }
            91 if version >= 10
                && matches!(self.ty, 18 | 19)
                && self.unused(1)
                && self.origin.related.is_some() =>
            {
                TagError(scalar(a)?)
            }
            91 if version >= INTEGRATED_VERSION
                && self.ty == 21
                && a == 7
                && self.unused(1)
                && self.origin.related.is_some() =>
            {
                TagErrorText
            }
            92 if version >= 10
                && (matches!(self.ty, 1 | 2)
                    || (version >= INTEGRATED_VERSION && self.ty == 7))
                && self.origin.related.is_some() =>
            {
                MatchStart(family(a)?, b)
            }
            93 if version >= 10 && self.ty == u8::from(a != 65535) && self.unused(2) => {
                MatchElse((a != 65535).then_some(a))
            }
            94 if version >= 10
                && (matches!(self.ty, 1 | 2)
                    || (version >= INTEGRATED_VERSION && self.ty == 7))
                && self.unused(1) =>
            {
                MatchEnd
            }
            95 if version >= 13 && self.unused(2) => {
                use crate::ir::Intrinsic as TextOp;
                let (kind, arity, tag) = match a {
                    0 => (TextOp::ByteLength, 1, 1),
                    1 => (TextOp::TextEquals, 2, 2),
                    2 => (TextOp::CloneText, 1, 7),
                    3 => (TextOp::Concat, 2, 7),
                    4 => (TextOp::ScalarLength, 1, 1),
                    5 => (TextOp::CodePointAt, 2, 16),
                    6 => (TextOp::ReverseText, 1, 7),
                    7 => (TextOp::TextIndexOf, 2, 16),
                    8 => (TextOp::IsPalindrome, 1, 2),
                    _ => return Err("unknown SYEI Text intrinsic"),
                };
                if b != arity || self.ty != tag {
                    return Err("invalid SYEI Text intrinsic arity or result");
                }
                Intrinsic(kind, arity)
            }
            96 | 97 if version >= INTEGRATED_VERSION && self.unused(1) => {
                let (kind, payload_tag, result_tag) = match a {
                    1 => (ReadKind::Int, 1, 18),
                    2 => (ReadKind::Bool, 2, 19),
                    7 => (ReadKind::Text, 7, 21),
                    _ => return Err("invalid SYEI console input kind"),
                };
                let required = self.opcode == 97;
                if self.ty != if required { payload_tag } else { result_tag } {
                    return Err("invalid SYEI console input result type");
                }
                if required {
                    ReadRequired(kind)
                } else {
                    ReadLine(kind)
                }
            }
            98 | 99 if version >= INTEGRATED_VERSION && self.ty == 0 && self.unused(1) => {
                if self.opcode == 98 {
                    Input(a)
                } else {
                    InputElement(a)
                }
            }
            _ => return Err("operation or its payload is outside the scanner profile"),
        };
        Ok(Instruction {
            op,
            ty: self.result(version)?,
        })
    }
}

fn word(bytes: [u8; 2]) -> usize {
    usize::from(u16::from_le_bytes(bytes))
}

fn u16_field(bytes: &mut &[u8]) -> Result<usize, &'static str> {
    let (head, rest) = bytes
        .split_first_chunk::<2>()
        .ok_or("missing metadata length")?;
    *bytes = rest;
    Ok(word(*head))
}

fn metadata<'a>(bytes: &mut &'a [u8], cap: usize) -> Result<&'a [u8], &'static str> {
    let n = u16_field(bytes)?;
    if n > cap {
        return Err("metadata exceeds its byte limit");
    }
    let (value, rest) = bytes
        .split_at_checked(n)
        .ok_or("truncated metadata value")?;
    *bytes = rest;
    Ok(value)
}

fn at(version: u8, row: usize, reason: &str) -> String {
    format!("SYEI v{version} row {}: {reason}", row + 1)
}

/// Restricts typed operations and checks frame integrity before invoking the
/// production IR validator. This validates structure independently of source correspondence.
pub fn decode(bytes: &[u8]) -> Result<Program, String> {
    decode_frame(bytes, 2, MAX_SOURCE)
}

/// Decode a wide development frame for conformance and semantic observation.
/// The native scanner command accepts only the version checked by `decode`.
pub fn decode_wide_for_observation(bytes: &[u8]) -> Result<Program, String> {
    decode_frame(bytes, 3, MAX_WIDE_SOURCE)
}

/// Independently validate nominal bootstrap IR. The v4 native component command
/// admits only the role and artifact pairs in ADR-0037 before calling this decoder.
/// The earlier scanner command continues to use the v2-only decoder.
pub fn decode_nominal_for_observation(bytes: &[u8]) -> Result<Program, String> {
    decode_frame(bytes, 4, MAX_WIDE_SOURCE)
}

fn decode_frame(bytes: &[u8], version: u8, max_source: usize) -> Result<Program, String> {
    let (max_bytes, max_rows) = if version == 4 {
        (2 * MAX_BYTES, 2 * MAX_ROWS)
    } else {
        (MAX_BYTES, MAX_ROWS)
    };
    let frame = bytes
        .strip_suffix(b"DONE")
        .ok_or_else(|| format!("missing SYEI v{version} completion marker"))?;
    if bytes.len() > max_bytes {
        return Err(format!("SYEI v{version} exceeds byte limit"));
    }
    let (header, body) = frame
        .split_first_chunk::<12>()
        .ok_or_else(|| format!("truncated SYEI v{version} header"))?;
    let [
        b'S',
        b'Y',
        b'E',
        b'I',
        encoded_version,
        2,
        width,
        1,
        a,
        b,
        c,
        d,
    ] = *header
    else {
        return Err(format!("invalid SYEI v{version} header"));
    };
    if encoded_version != version {
        return Err(format!("invalid SYEI v{version} header"));
    }
    let profile = match width {
        32 => Profile::P32,
        64 => Profile::P64,
        _ => return Err("invalid target width".into()),
    };
    let source_len = word([a, b]);
    let count = word([c, d]);
    if !(1..=max_source).contains(&source_len) || !(2..=max_rows).contains(&count) {
        return Err(format!("invalid SYEI v{version} source size or row count"));
    }
    let (encoded_rows, mut tail) = body
        .split_at_checked(count * ROW_BYTES)
        .ok_or_else(|| format!("truncated SYEI v{version} rows"))?;
    let rows: Vec<Row> = encoded_rows
        .as_chunks::<ROW_BYTES>()
        .0
        .iter()
        .enumerate()
        .map(|(i, bytes)| Row::decode(*bytes, source_len, version).map_err(|e| at(version, i, e)))
        .collect::<Result<_, _>>()?;

    let capability_count = u16_field(&mut tail)?;
    let literal_count = u16_field(&mut tail)?;
    if capability_count > 2 || literal_count > 16 {
        return Err("capability or literal count outside the scanner profile".into());
    }
    let mut file_capabilities = Vec::<FileCapability>::new();
    for row in rows.iter().take(capability_count).copied() {
        let key = metadata(&mut tail, 48)?;
        let name = std::str::from_utf8(key).map_err(|_| "invalid capability name")?;
        if !crate::ir::adapter_name(name)
            || row.origin.span.end - row.origin.span.start != name.len()
        {
            return Err("invalid capability name".into());
        }
        let mode = match row {
            row if row.marker(28) => FileMode::Input,
            row if row.marker(29) => FileMode::Output,
            _ => return Err("invalid capability declaration".into()),
        };
        if file_capabilities
            .iter()
            .any(|cap| cap.mode == mode || cap.name == name)
        {
            return Err("duplicate capability mode or name".into());
        }
        file_capabilities.push(FileCapability {
            module: 0,
            name: name.to_owned(),
            declaration: row.origin.span,
            mode,
        });
    }
    if file_capabilities.len() != capability_count {
        return Err("missing capability declarations".into());
    }
    let mut literals = Vec::with_capacity(literal_count);
    let mut literal_bytes = 0;
    for _ in 0..literal_count {
        let text = metadata(&mut tail, 512 - literal_bytes)?;
        if text
            .iter()
            .any(|byte| !matches!(byte, 32..=126) || matches!(byte, b'"' | b'\\'))
        {
            return Err("invalid static literal".into());
        }
        literal_bytes += text.len();
        literals.push(String::from_utf8(text.to_vec()).map_err(|_| "invalid static literal")?);
    }
    if !tail.is_empty() {
        return Err(format!("unexpected data after SYEI v{version} metadata"));
    }
    let mut next_literal = 0;
    let mut prior_literal_end = 0;
    for row in &rows {
        if row.opcode == 55 || (version == 4 && matches!(row.opcode, 65 | 68)) {
            if row.field(0) != next_literal
                || next_literal >= literal_count
                || row.origin.span.start < prior_literal_end
                || row.origin.span.end - row.origin.span.start != literals[next_literal].len() + 2
            {
                return Err("invalid display literal order".into());
            }
            prior_literal_end = row.origin.span.end;
            next_literal += 1;
        }
    }
    if next_literal != literal_count {
        return Err("unused literal metadata".into());
    }

    let mut cursor = capability_count;
    let mut records = Vec::new();
    while rows.get(cursor).is_some_and(|row| row.marker(30)) && (version == 4 || records.is_empty())
    {
        let (record, next) = decode_record(&rows, cursor, version)?;
        records.push(record);
        cursor = next;
    }

    let mut functions = Vec::new();
    let mut signatures = Vec::new();
    while rows.get(cursor).is_some_and(|row| row.opcode == 25) {
        let (function, signature, next) = decode_function(&rows, cursor, profile, version, 0)?;
        functions.push(function);
        signatures.push(signature);
        cursor = next;
    }
    let (code, origins) = decode_body(&rows[cursor..], cursor, profile, false, version)?;
    let program = Program {
        modules: vec![Module {
            source: "<scanner-bootstrap>".to_owned(),
            source_len,
            imports: vec![],
            functions: 0..functions.len(),
            records: 0..records.len(),
            literals: 0..literals.len(),
            file_capabilities: 0..file_capabilities.len(),
        }],
        records,
        signatures,
        functions,
        literals,
        file_capabilities,
        profile,
        code,
        origins,
        package: None,
    };
    program.validate()?;
    Ok(program)
}

fn decode_record(rows: &[Row], mut cursor: usize, version: u8) -> Result<(Record, usize), String> {
    let name = rows[cursor].origin.span;
    cursor += 1;
    let mut fields = Vec::new();
    while let Some(field) = rows.get(cursor).copied().filter(|r| r.opcode == 31) {
        let element = match field.ty {
            1 => Element::Int,
            2 => Element::Bool,
            _ => return Err(at(version, cursor, "non-scalar field")),
        };
        if !field.unused(0) || fields.len() >= 8 {
            return Err(at(version, cursor, "invalid field declaration"));
        }
        fields.push((field.origin.span, element));
        cursor += 1;
    }
    if fields.is_empty() || rows.get(cursor).is_none_or(|r| !r.marker(32)) {
        return Err(at(version, cursor, "missing fields or record delimiter"));
    }
    Ok((Record { name, fields }, cursor + 1))
}

fn decode_function(
    rows: &[Row],
    mut cursor: usize,
    profile: Profile,
    version: u8,
    module: usize,
) -> Result<(Function, Signature, usize), String> {
    let mut row = rows[cursor];
    let flags = row.field(3);
    let mut specialization = None;
    let generic = version >= 11 && row.origin.related.is_some();
    if generic {
        let binder = row.origin.related.unwrap();
        let argument = match flags & !9 {
            2 => Element::Int,
            4 => Element::Bool,
            _ => return Err(at(version, cursor, "invalid specialization variant")),
        };
        let result = flags & 8 != 0;
        if result {
            let variant = if argument == Element::Int { 1 } else { 2 };
            if row.ty != variant || row.field(1) - row.field(0) != binder.end - binder.start {
                return Err(at(version, cursor, "invalid generic result substitution"));
            }
            row.payload[..4].fill(0);
        }
        specialization = Some(Specialization {
            argument,
            binder,
            parameters: 0,
            result,
        });
    } else if version >= 11 && flags > 1 {
        return Err(at(version, cursor, "generic declaration missing binder"));
    }
    let exported = if generic {
        flags & 1 != 0
    } else {
        version >= 5 && flags == 1
    };
    if exported || generic {
        // Validate the remaining payload under the same nominal rules as v4.
        row.payload[6..].fill(0);
    }
    let result = match row.result(version)? {
        Some(ty @ (Ty::Int | Ty::Bool | Ty::Record(_) | Ty::Tagged(..)))
            if row.typed_payload(0, version) =>
        {
            ty
        }
        Some(ty @ Ty::Array(_)) if version >= 4 && row.unused(0) => ty,
        Some(Ty::Text) if version >= 12 && row.unused(0) => Ty::Text,
        Some(ty @ Ty::OwnedTagged(_)) if version >= INTEGRATED_VERSION && row.unused(0) => ty,
        _ => return Err(at(version, cursor, "unsupported function result")),
    };
    cursor += 1;
    let (mut params, mut parameters) = (Vec::new(), Vec::new());
    while let Some(mut param) = rows.get(cursor).copied().filter(|r| r.opcode == 26) {
        if params.len() >= MAX_PARAMETERS {
            return Err(at(version, cursor, "invalid parameter declaration"));
        }
        if version >= 11 && param.field(3) == 1 {
            let variant = specialization
                .as_mut()
                .ok_or("generic parameter without binder")?;
            let expected = if variant.argument == Element::Int {
                1
            } else {
                2
            };
            if param.ty != expected
                || param.field(1) - param.field(0) != variant.binder.end - variant.binder.start
            {
                return Err(at(
                    version,
                    cursor,
                    "invalid generic parameter substitution",
                ));
            }
            variant.parameters |= 1u64 << params.len();
            param.payload.fill(0);
        }
        if !param.typed_payload(0, version) {
            return Err(at(version, cursor, "invalid parameter declaration"));
        }
        params.push(match param.ty {
            1 => Parameter::Value(Ty::Int),
            2 => Parameter::Value(Ty::Bool),
            3 if version >= 8 => Parameter::Value(Ty::Array(Element::Int)),
            8 if version >= 9 => Parameter::Value(Ty::Array(Element::Bool)),
            9 if version >= 9 => Parameter::BorrowArray(Element::Bool),
            10 if version >= 9 => Parameter::BorrowMutableArray(Element::Bool),
            7 if version >= 12 => Parameter::Value(Ty::Text),
            13 if version >= 12 => Parameter::BorrowText,
            16..=19 if version >= 10 => Parameter::Value(param.result(version)?.unwrap()),
            20 | 21 if version >= INTEGRATED_VERSION => {
                Parameter::Value(param.result(version)?.unwrap())
            }
            4 if version >= 4 => Parameter::Value(Ty::Record(param.field(2))),
            5 => Parameter::BorrowArray(Element::Int),
            6 => Parameter::BorrowMutableArray(Element::Int),
            _ => return Err(at(version, cursor, "unsupported parameter type")),
        });
        parameters.push(param.origin.span);
        cursor += 1;
    }
    let end = rows[cursor..]
        .iter()
        .position(|r| r.marker(27))
        .map(|at| cursor + at)
        .ok_or("missing EndFunction delimiter")?;
    let (code, origins) = decode_body(&rows[cursor..end], cursor, profile, true, version)?;
    Ok((
        Function {
            name: row.origin.span,
            module,
            exported,
            specialization,
            external: None,
            parameters,
            code,
            origins,
        },
        Signature {
            parameters: params,
            result,
        },
        end + 1,
    ))
}

struct AggregateOrigin {
    source: Span,
    sum: bool,
    operand: Option<Span>,
    filtered: bool,
    binders: [Option<Span>; 2],
}

impl AggregateOrigin {
    fn read(&mut self, binder: usize, primary: Span, related: Span) -> bool {
        if related.end > self.source.start
            || self.binders[binder].is_some_and(|span| span != related)
        {
            return false;
        }
        if related.end > primary.start && (!self.sum || primary.end > related.start) {
            return false;
        }
        self.binders[binder] = Some(related);
        match self.binders {
            [Some(element), Some(index)] => element.end < index.start,
            _ => true,
        }
    }

    fn add(&mut self, origin: Span) {
        self.operand = Some(self.operand.map_or(origin, |span| {
            Span::new(span.start.min(origin.start), span.end.max(origin.end))
        }));
    }

    fn contains_operand(&self, span: Span) -> bool {
        self.operand
            .is_some_and(|operand| span.start <= operand.start && operand.end <= span.end)
    }

    fn close(&self, projection: bool, span: Span) -> bool {
        if projection {
            self.sum
                && span.end <= self.source.start
                && self
                    .binders
                    .iter()
                    .flatten()
                    .all(|binder| span.end < binder.start)
                && self.contains_operand(span)
        } else {
            !self.sum && span.start >= self.source.end && self.contains_operand(span)
        }
    }
}

#[derive(Default)]
struct ContextFrame {
    result: Option<usize>,
    traversal: Option<(usize, Option<usize>)>,
    aggregate: Option<AggregateOrigin>,
}

struct ContextOrigins {
    scopes: Vec<ContextFrame>,
    snapshots: std::collections::BTreeSet<usize>,
    aggregate_depth: usize,
}

impl ContextOrigins {
    fn new() -> Self {
        Self {
            scopes: vec![ContextFrame::default()],
            snapshots: std::collections::BTreeSet::new(),
            aggregate_depth: 0,
        }
    }

    fn check(&mut self, op: &crate::ir::Code, origin: Origin) -> Result<(), &'static str> {
        use Op::*;
        if self.aggregate_depth > 0 {
            let last = self.scopes.len()
                - usize::from(matches!(
                    op,
                    CountEnd | SumFilter | SumEnd | CollectFilter | CollectEnd
                ));
            for a in self.scopes[..last]
                .iter_mut()
                .filter_map(|scope| scope.aggregate.as_mut())
            {
                a.add(origin.span);
            }
        }
        if matches!(
            op,
            Otherwise | EndIf | EndLoop | RepeatEnd | EachEnd | CountEnd | SumEnd | CollectEnd
        ) {
            if self.scopes.len() == 1 {
                return Err("context scope has no enclosing block");
            }
            let scope = self.scopes.pop().unwrap();
            if matches!(op, CountEnd | SumEnd | CollectEnd) {
                if scope
                    .aggregate
                    .is_none_or(|a| !a.close(matches!(op, SumEnd | CollectEnd), origin.span))
                {
                    return Err("invalid aggregation source and expression origins");
                }
                self.aggregate_depth -= 1;
            }
        }
        match *op {
            IfStart | Otherwise | LoopTest | RepeatStart => {
                self.scopes.push(ContextFrame::default());
            }
            EachStart(element, index)
            | EachMutableStart(element, index)
            | CountStart(element, index)
            | SumStart(element, index)
            | CollectStart(element, index, _) => {
                let aggregation = matches!(op, CountStart(..) | SumStart(..) | CollectStart(..));
                if aggregation {
                    if self.aggregate_depth == 10 {
                        return Err("aggregation nesting exceeds the composition limit");
                    }
                    self.aggregate_depth += 1;
                }
                self.scopes.push(ContextFrame {
                    traversal: Some((element, index)),
                    aggregate: aggregation.then_some(AggregateOrigin {
                        source: origin.span,
                        sum: matches!(op, SumStart(..) | CollectStart(..)),
                        operand: None,
                        filtered: false,
                        binders: [None; 2],
                    }),
                    ..ContextFrame::default()
                });
            }
            SumFilter | CollectFilter => {
                let aggregate = self
                    .scopes
                    .last_mut()
                    .unwrap()
                    .aggregate
                    .as_mut()
                    .ok_or("Sum filter lacks an opener")?;
                if !aggregate.sum
                    || aggregate.filtered
                    || origin.span.start < aggregate.source.end
                    || !aggregate.contains_operand(origin.span)
                {
                    return Err("invalid sum filter and projection order");
                }
                aggregate.filtered = true;
                aggregate.operand = None;
            }
            BindScalar(id) => {
                self.snapshots.insert(id);
                self.scopes.last_mut().unwrap().result = Some(id);
            }
            Read(id) | ReadElement(id) => {
                let valid = match (self.snapshots.contains(&id), origin.related) {
                    (true, Some(related)) => {
                        related.end <= origin.span.start
                            && self.scopes.iter().rev().find_map(|scope| scope.result) == Some(id)
                    }
                    (false, Some(related)) => self
                        .scopes
                        .iter_mut()
                        .rev()
                        .find_map(|scope| {
                            scope.traversal.map(|(element, index)| {
                                let binder = usize::from(element != id);
                                if binder == 1 && index != Some(id) {
                                    return false;
                                }
                                match &mut scope.aggregate {
                                    Some(a) => a.read(binder, origin.span, related),
                                    None => related.end <= origin.span.start,
                                }
                            })
                        })
                        .unwrap_or(false),
                    (false, None) => true,
                    (true, None) => false,
                };
                if !valid {
                    return Err("invalid contextual read target or origin");
                }
            }
            _ => {}
        }
        Ok(())
    }
}

struct ValueBranch {
    first: usize,
    alternative: usize,
    join: usize,
    seen_alternative: bool,
    match_arms: Option<[Span; 2]>,
    enclosing_match_arm: Option<Span>,
}

impl ValueBranch {
    fn current_match_arm(&self) -> Option<Span> {
        self.match_arms
            .map(|arms| arms[usize::from(self.seen_alternative)])
            .or(self.enclosing_match_arm)
    }
}

fn contains_origin(outer: Span, inner: Span) -> bool {
    outer.start <= inner.start && inner.end <= outer.end
}

fn preceding_value_in_origin(rows: &[Row], index: usize) -> bool {
    index > 0 && contains_origin(rows[index].origin.span, rows[index - 1].origin.span)
}

fn match_arm_origins(
    rows: &[Row],
    opening: usize,
    alternative: usize,
    end: usize,
) -> Result<[Span; 2], &'static str> {
    let row = rows[opening];
    let selector = row.origin.span;
    let delimiter = rows[alternative];
    let closing = rows[end];
    let whole = row.origin.related.ok_or("missing match origin")?;
    let option = row.field(0) == 1;
    let keyword = delimiter.origin.span;
    if !preceding_value_in_origin(rows, opening)
        || delimiter.opcode != 93
        || closing.opcode != 94
        || closing.origin.span != whole
        || option != (delimiter.field(0) == 65535)
        || keyword.end - keyword.start != if option { 4 } else { 5 }
        || selector.end >= keyword.start
        || keyword.end >= whole.end
    {
        return Err("invalid match family or origins");
    }
    Ok([
        Span::new(selector.end, keyword.start),
        Span::new(keyword.end, whole.end),
    ])
}

fn decode_body(
    rows: &[Row],
    start: usize,
    profile: Profile,
    function: bool,
    version: u8,
) -> Result<(Vec<Instruction>, Vec<Origin>), String> {
    let terminal = if function { 23 } else { 24 };
    if rows.last().is_none_or(|r| !r.marker(terminal)) {
        return Err(at(version, start, "missing terminal Return or Yield"));
    }
    let mut branches: Vec<ValueBranch> = Vec::new();
    let mut context = (version >= 6).then(ContextOrigins::new);
    let mut code = Vec::with_capacity(rows.len());
    let mut origins = Vec::with_capacity(rows.len());
    for (index, row) in rows.iter().copied().enumerate() {
        let ordinal = start + index + 1;
        let error = |e| at(version, ordinal - 1, e);
        if row.opcode == 59 && (4..8).contains(&version) && (!function || index + 2 != rows.len()) {
            return Err(error("owner move is outside a terminal Return"));
        }
        if row.opcode == 69
            && version >= 4
            && rows
                .get(index + 1)
                .is_none_or(|next| !matches!(next.opcode, 66 | 67))
        {
            return Err(error("Text inspection must feed a Display operand"));
        }
        let instruction = row.instruction(profile, version).map_err(error)?;
        if matches!(instruction.op, Op::ReadRequired(_))
            && rows.get(index + 1).is_none_or(|bind| {
                bind.opcode != 21
                    || bind.origin.span.start <= row.origin.span.start
                    || bind.origin.span.end >= row.origin.span.end
            })
        {
            return Err(error(
                "required Read needs its adjacent binding inside the read origin",
            ));
        }
        let match_arm = branches.last().and_then(ValueBranch::current_match_arm);
        // These closing markers describe the match itself. A nested match's
        // complete origin is checked in its enclosing arm at MatchStart.
        if !matches!(row.opcode, 93 | 94)
            && let Some(arm) = match_arm
            && (!contains_origin(arm, row.origin.span)
                || matches!(row.opcode, 89 | 91 | 92)
                    && row
                        .origin
                        .related
                        .is_some_and(|span| !contains_origin(arm, span)))
        {
            return Err(error("source origin lies outside the active match arm"));
        }
        match row.opcode {
            17 | 92 => {
                let tagged = row.opcode == 92;
                let first_link = if tagged { 2 } else { 0 };
                let alternative = row.field(first_link);
                let join = row.field(first_link + 1);
                if !(ordinal < alternative && alternative < join && join < start + rows.len()) {
                    return Err(error("branch extends outside the expression body"));
                }
                let match_arms = if tagged {
                    Some(
                        match_arm_origins(rows, index, alternative - start - 1, join - start - 1)
                            .map_err(error)?,
                    )
                } else {
                    None
                };
                branches.push(ValueBranch {
                    first: ordinal,
                    alternative,
                    join,
                    seen_alternative: false,
                    match_arms,
                    enclosing_match_arm: match_arm,
                });
            }
            18 | 93 => {
                let branch = branches
                    .last_mut()
                    .ok_or_else(|| error("unexpected branch alternative"))?;
                let tagged = row.opcode == 93;
                if branch.match_arms.is_some() != tagged
                    || branch.alternative != ordinal
                    || branch.join != row.field(usize::from(tagged))
                    || branch.seen_alternative
                {
                    return Err(error("alternative does not match the active branch"));
                }
                branch.seen_alternative = true;
            }
            19 | 94 => {
                let branch = branches
                    .pop()
                    .ok_or_else(|| error("unexpected branch end"))?;
                let tagged = row.opcode == 94;
                if branch.match_arms.is_some() != tagged
                    || !branch.seen_alternative
                    || branch.join != ordinal
                    || branch.first != row.field(0)
                    || !tagged
                        && !conditional(
                            rows,
                            branch.first - start - 1,
                            branch.alternative - start - 1,
                            index,
                        )
                {
                    return Err(error("invalid branch links or origins"));
                }
            }
            89 | 91 if !preceding_value_in_origin(rows, index) => {
                return Err(error("constructor operand lies outside its source origin"));
            }
            21 | 22
                if version < 8
                    && index > 0
                    && rows[index - 1].ty == 3
                    && (row.opcode == 22
                        || !(matches!(rows[index - 1].opcode, 37 | 53)
                            || (version >= 4 && matches!(rows[index - 1].opcode, 20 | 64)))) =>
            {
                return Err(error(
                    "array bindings require fresh allocation and cannot be replaced",
                ));
            }
            77 | 79 | 82
                if version >= 7
                    && (index == 0
                        || rows[index - 1].opcode != 58
                        || rows[index - 1].origin.span != row.origin.span) =>
            {
                return Err(error(
                    "aggregation requires an adjacent traversal loan with the same source origin",
                ));
            }
            85 if version >= 9
                && (index == 0
                    || rows[index - 1].opcode != 86
                    || rows[index - 1].origin.span != row.origin.span) =>
            {
                return Err(error(
                    "mutable traversal requires an adjacent loan with the same source origin",
                ));
            }
            23 if !function || !branches.is_empty() => return Err(error("misplaced Return")),
            24 if function || index + 1 != rows.len() || !branches.is_empty() => {
                return Err(error("misplaced Yield"));
            }
            _ => {}
        }
        if let Some(context) = &mut context {
            context.check(&instruction.op, row.origin).map_err(error)?;
        }
        code.push(instruction);
        origins.push(row.origin);
    }
    if !branches.is_empty() {
        return Err(at(version, start, "unterminated value branches"));
    }
    Ok((code, origins))
}

fn conditional(rows: &[Row], first: usize, otherwise: usize, end: usize) -> bool {
    let guard = rows[first].origin;
    let delimiter = rows[otherwise].origin.span;
    let join = rows[end].origin;
    match (guard.related, join.related) {
        (Some(whole), None) => {
            whole == join.span
                && whole.start < guard.span.start
                && guard.span.end <= delimiter.start
                && delimiter.end - delimiter.start == 4
                && delimiter.end < whole.end
        }
        (None, Some(operator)) => {
            if delimiter != operator
                || guard.span.end > operator.start
                || operator.end > join.span.start
            {
                return false;
            }
            let synthetic = |row: Row, value| {
                row.opcode == 2
                    && row.ty == 2
                    && row.origin.span == operator
                    && i64::from_le_bytes(row.payload) == value
            };
            let width = operator.end - operator.start;
            (width == 2 && otherwise == first + 2 && synthetic(rows[first + 1], 1))
                || ((2..=3).contains(&width)
                    && end == otherwise + 2
                    && synthetic(rows[otherwise + 1], 0))
        }
        _ => false,
    }
}
