//! Source-free validation for the SYL-035 scalar Evolution bootstrap tape.
use crate::{
    ir::{
        Function, Instruction, MAX_PARAMETERS, Module, Op, Origin, Parameter, Profile, Program,
        Signature, Ty,
    },
    source::Span,
};

const HEADER: usize = 12;
const RECORD: usize = 18;
const MAX_SOURCE_BYTES: usize = 2048;
const MAX_RECORDS: usize = 224;
pub const MAX_BYTES: usize = HEADER + RECORD * MAX_RECORDS + b"DONE".len();
const NO_RELATED: usize = u16::MAX as usize;

#[derive(Clone, Copy)]
struct Row {
    code: u8,
    ty: Option<Ty>,
    origin: Origin,
    payload: [u8; 8],
}

impl Row {
    fn read(bytes: [u8; RECORD], len: usize) -> Result<Self, &'static str> {
        let [code, type_tag, a, b, c, d, e, f, g, h, payload @ ..] = bytes;
        let span = |lo, hi| {
            Span::new(
                usize::from(u16::from_le_bytes(lo)),
                usize::from(u16::from_le_bytes(hi)),
            )
        };
        let primary = span([a, b], [c, d]);
        if primary.start >= primary.end || primary.end > len {
            return Err("invalid primary span");
        }
        let related = match span([e, f], [g, h]) {
            range if range.start == NO_RELATED && range.end == NO_RELATED => None,
            range if matches!(code, 17 | 19) && range.start < range.end && range.end <= len => {
                Some(range)
            }
            _ => return Err("invalid related span"),
        };
        let ty = match type_tag {
            0 => None,
            1 => Some(Ty::Int),
            2 => Some(Ty::Bool),
            _ => return Err("unsupported type tag"),
        };
        Ok(Self {
            code,
            ty,
            origin: Origin {
                span: primary,
                related,
            },
            payload,
        })
    }

    fn word(self, index: usize) -> usize {
        let offset = 2 * index;
        usize::from(u16::from_le_bytes([
            self.payload[offset],
            self.payload[offset + 1],
        ]))
    }

    fn zeros(self, words: usize) -> bool {
        self.payload[2 * words..].iter().all(|byte| *byte == 0)
    }

    fn instruction(self, profile: Profile) -> Result<Instruction, &'static str> {
        use Op::*;
        let value = i64::from_le_bytes(self.payload);
        let op = match self.code {
            1 if profile.fits(value) => Int(value),
            2 if (0..=1).contains(&value) => Bool(value == 1),
            3 if self.zeros(1) => Read(self.word(0)),
            4..=16 if value == 0 => match self.code {
                4 => Add,
                5 => Sub,
                6 => Mul,
                7 => Div,
                8 => Rem,
                9 => Neg,
                10 => Lt,
                11 => Le,
                12 => Gt,
                13 => Ge,
                14 => Eq,
                15 => Ne,
                _ => Not,
            },
            17 if self.zeros(2) => Branch,
            18 if self.zeros(1) => Else,
            19 if self.zeros(1) => Join,
            20 if self.zeros(2) && self.word(1) <= MAX_PARAMETERS => {
                Call(self.word(0), self.word(1))
            }
            21 if self.zeros(1) => Bind(self.word(0)),
            22 if self.zeros(1) => Update(self.word(0)),
            23 if value == 0 => Return,
            24 if value == 0 => Yield,
            _ => return Err("invalid operation or payload"),
        };
        Ok(Instruction { op, ty: self.ty })
    }
}

/// Validate frame bounds, the scalar allowlist, explicit branch navigation, and
/// the reconstructed production IR. Source correspondence belongs to the caller.
pub fn decode(bytes: &[u8]) -> Result<Program, String> {
    let (header, tail) = bytes
        .split_first_chunk::<HEADER>()
        .ok_or("truncated SYEI header")?;
    let [b'S', b'Y', b'E', b'I', 1, 1, width, 1, lo, hi, a, b] = *header else {
        return Err("invalid SYEI header".into());
    };
    let profile = match width {
        32 => Profile::P32,
        64 => Profile::P64,
        _ => return Err("unsupported SYEI target width".into()),
    };
    let len = usize::from(u16::from_le_bytes([lo, hi]));
    let count = usize::from(u16::from_le_bytes([a, b]));
    if !(1..=MAX_SOURCE_BYTES).contains(&len) || !(2..=MAX_RECORDS).contains(&count) {
        return Err("SYEI source length or row count is outside bounds".into());
    }
    let records = tail.strip_suffix(b"DONE").ok_or("invalid SYEI footer")?;
    if records.len() != RECORD * count {
        return Err("SYEI length differs from row count".into());
    }
    let rows: Vec<_> = records
        .as_chunks::<RECORD>()
        .0
        .iter()
        .enumerate()
        .map(|(i, bytes)| Row::read(*bytes, len).map_err(|why| at_row(i, why)))
        .collect::<Result<_, _>>()?;

    let mut signatures = Vec::new();
    let mut functions = Vec::new();
    let mut cursor = 0;
    while let Some(row) = rows.get(cursor).filter(|row| row.code == 25) {
        let name = row.origin.span;
        let result = declaration_type(*row).map_err(|why| at_row(cursor, why))?;
        cursor += 1;
        let mut parameters = Vec::new();
        let mut declarations = Vec::new();
        while let Some(row) = rows.get(cursor).filter(|row| row.code == 26) {
            if parameters.len() == MAX_PARAMETERS {
                return Err(at_row(cursor, "parameter count outside bounds"));
            }
            let ty = declaration_type(*row).map_err(|why| at_row(cursor, why))?;
            parameters.push(Parameter::Value(ty));
            declarations.push(row.origin.span);
            cursor += 1;
        }

        let start = cursor;
        let end = rows[start..]
            .iter()
            .position(|row| row.code == 27)
            .map(|offset| start + offset)
            .ok_or("missing EndFunction record")?;
        let marker = rows[end];
        if marker.ty.is_some() || !marker.zeros(0) {
            return Err(at_row(end, "noncanonical EndFunction payload"));
        }
        let (code, origins) = body(&rows[start..end], start, profile, 23)?;
        functions.push(Function {
            name,
            module: 0,
            exported: false,
            specialization: None,
            external: None,
            parameters: declarations,
            code,
            origins,
        });
        signatures.push(Signature { parameters, result });
        cursor = end + 1;
    }

    let (code, origins) = body(&rows[cursor..], cursor, profile, 24)?;
    let program = Program {
        modules: vec![Module {
            source: "<bootstrap-evolution>".to_string(),
            source_len: len,
            imports: Vec::new(),
            functions: 0..functions.len(),
            records: 0..0,
            literals: 0..0,
            file_capabilities: 0..0,
        }],
        records: Vec::new(),
        signatures,
        functions,
        literals: Vec::new(),
        file_capabilities: Vec::new(),
        profile,
        code,
        origins,
        package: None,
    };
    program.validate()?;
    Ok(program)
}

fn declaration_type(row: Row) -> Result<Ty, &'static str> {
    if !row.zeros(0) {
        return Err("noncanonical declaration payload");
    }
    row.ty.ok_or("missing scalar declaration type")
}

fn at_row(index: usize, reason: &str) -> String {
    format!("SYEI row {}: {reason}", index + 1)
}

struct Branch {
    start: usize,
    otherwise: usize,
    join: usize,
    else_seen: bool,
}

fn body(
    rows: &[Row],
    start: usize,
    profile: Profile,
    terminator: u8,
) -> Result<(Vec<Instruction>, Vec<Origin>), String> {
    if rows.last().is_none_or(|row| row.code != terminator) {
        return Err(at_row(start, "missing final Return or Yield"));
    }
    let mut branches = Vec::<Branch>::new();
    let mut code = Vec::with_capacity(rows.len());
    let mut origins = Vec::with_capacity(rows.len());
    for (i, row) in rows.iter().enumerate() {
        let ordinal = start + i + 1;
        let error = |why| at_row(ordinal - 1, why);
        match row.code {
            17 => {
                let (otherwise, join) = (row.word(0), row.word(1));
                if !(ordinal < otherwise && otherwise < join && join < start + rows.len()) {
                    return Err(error("branch targets must be forward within this body"));
                }
                branches.push(Branch {
                    start: ordinal,
                    otherwise,
                    join,
                    else_seen: false,
                });
            }
            18 => {
                let branch = branches
                    .last_mut()
                    .ok_or_else(|| error("unexpected Else"))?;
                if branch.otherwise != ordinal || branch.join != row.word(0) || branch.else_seen {
                    return Err(error("Else targets do not identify the open branch"));
                }
                branch.else_seen = true;
            }
            19 => {
                let branch = branches.pop().ok_or_else(|| error("unexpected Join"))?;
                if !branch.else_seen || branch.join != ordinal || branch.start != row.word(0) {
                    return Err(error("Join targets do not identify the open branch"));
                }
                let first = branch.start - start - 1;
                let otherwise = branch.otherwise - start - 1;
                if !branch_origins(rows, first, otherwise, i) {
                    return Err(error("noncanonical conditional source origins"));
                }
            }
            23 | 24 if i + 1 != rows.len() || !branches.is_empty() => {
                return Err(error("early body termination"));
            }
            _ => {}
        }
        code.push(row.instruction(profile).map_err(error)?);
        origins.push(row.origin);
    }
    Ok((code, origins))
}

fn branch_origins(rows: &[Row], first: usize, otherwise: usize, end: usize) -> bool {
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
            let synthetic = |row: Row, value: i64| {
                row.code == 2
                    && row.ty == Some(Ty::Bool)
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
