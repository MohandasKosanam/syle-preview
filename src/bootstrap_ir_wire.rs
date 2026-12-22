//! Validation of the bounded SYLI v1 bootstrap interchange (SYL-034).

use crate::{
    ir::{Instruction, Module, Op, Origin, Profile, Program, Ty},
    source::Span,
};

const HEADER_BYTES: usize = 12;
const RECORD_BYTES: usize = 18;
const MAX_SOURCE_BYTES: usize = 2048;
const MAX_RECORDS: usize = 512;
const MAX_BINDINGS: usize = 169;
pub const MAX_BYTES: usize = HEADER_BYTES + RECORD_BYTES * MAX_RECORDS + b"DONE".len();

/// Decode and validate a single arithmetic program. The caller must establish
/// correspondence between the artifact and its captured source separately.
pub fn decode(bytes: &[u8]) -> Result<Program, String> {
    let (header, body) = bytes
        .split_first_chunk::<HEADER_BYTES>()
        .ok_or("truncated SYLI header")?;
    let [
        b'S',
        b'Y',
        b'L',
        b'I',
        1,
        0,
        width,
        1,
        len_lo,
        len_hi,
        count_lo,
        count_hi,
    ] = *header
    else {
        return Err("invalid SYLI header".into());
    };
    let profile = match width {
        32 => Profile::P32,
        64 => Profile::P64,
        _ => return Err("unsupported SYLI integer width".into()),
    };
    let source_len = usize::from(u16::from_le_bytes([len_lo, len_hi]));
    let count = usize::from(u16::from_le_bytes([count_lo, count_hi]));
    if !(1..=MAX_SOURCE_BYTES).contains(&source_len) || !(2..=MAX_RECORDS).contains(&count) {
        return Err("SYLI source length or record count outside bounds".into());
    }
    let records = body.strip_suffix(b"DONE").ok_or("invalid SYLI footer")?;
    if records.len() != count * RECORD_BYTES {
        return Err("SYLI length does not match record count".into());
    }

    let mut code = Vec::with_capacity(count);
    let mut origins = Vec::with_capacity(count);
    // The wire operands identify exact entries on the postorder stack.
    let mut values = Vec::with_capacity(count);
    let mut bindings = 0;
    for (index, record) in records.as_chunks::<RECORD_BYTES>().0.iter().enumerate() {
        let ordinal = index + 1;
        let error = |reason| format!("SYLI record {ordinal}: {reason}");
        let [
            opcode,
            result_type,
            lo0,
            lo1,
            hi0,
            hi1,
            a0,
            a1,
            b0,
            b1,
            payload @ ..,
        ] = *record;
        let lo = usize::from(u16::from_le_bytes([lo0, lo1]));
        let hi = usize::from(u16::from_le_bytes([hi0, hi1]));
        if lo >= hi || hi > source_len {
            return Err(error("invalid source span"));
        }
        if (opcode == 6) != (ordinal == count) {
            return Err(error("Yield must occur exactly once as the final record"));
        }

        let operands =
            [u16::from_le_bytes([a0, a1]), u16::from_le_bytes([b0, b1])].map(usize::from);
        let value = i64::from_le_bytes(payload);
        let [binding_lo, binding_hi, reserved @ ..] = payload;
        let binding = usize::from(u16::from_le_bytes([binding_lo, binding_hi]));
        let (op, ty) = match (opcode, result_type) {
            (1, 1) if operands == [0, 0] && profile.fits(value) => (Op::Int(value), Some(Ty::Int)),
            (2, 1) if operands == [0, 0] && reserved == [0; 6] && binding < bindings => {
                (Op::Read(binding), Some(Ty::Int))
            }
            (3 | 4, 1) if value == 0 && values.ends_with(&operands) => {
                values.truncate(values.len() - 2);
                let op = if opcode == 3 { Op::Add } else { Op::Div };
                (op, Some(Ty::Int))
            }
            (5 | 6, 0) if operands[1] == 0 && values.as_slice() == [operands[0]] => {
                let op = match opcode {
                    5 if reserved == [0; 6] && binding == bindings && bindings < MAX_BINDINGS => {
                        bindings += 1;
                        Op::Bind(binding)
                    }
                    6 if value == 0 => Op::Yield,
                    _ => return Err(error("invalid statement payload")),
                };
                values.clear();
                (op, None)
            }
            _ => return Err(error("invalid operation, type, operands, or payload")),
        };
        if ty.is_some() {
            values.push(ordinal);
        }
        code.push(Instruction { op, ty });
        origins.push(Origin {
            span: Span::new(lo, hi),
            related: None,
        });
    }

    let program = Program {
        modules: vec![Module {
            source: "<bootstrap-ir>".into(),
            source_len,
            imports: Vec::new(),
            functions: 0..0,
            records: 0..0,
            literals: 0..0,
            file_capabilities: 0..0,
        }],
        records: Vec::new(),
        signatures: Vec::new(),
        functions: Vec::new(),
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

#[cfg(test)]
mod tests {
    use super::*;

    fn binding_frame(bindings: u16, yield_operand: u16) -> Vec<u8> {
        let mut frame = b"SYLI\x01\x00\x40\x01\x00\x08".to_vec();
        frame.extend((2 * bindings + 2).to_le_bytes());
        let mut record = |op, ty, operand: u16, payload: i64| {
            frame.extend([op, ty, 0, 0, 0, 8]);
            frame.extend(operand.to_le_bytes());
            frame.extend([0, 0]);
            frame.extend(payload.to_le_bytes());
        };
        for id in 0..bindings {
            record(1, 1, 0, 1);
            record(5, 0, 2 * id + 1, i64::from(id));
        }
        record(2, 1, 0, i64::from(bindings - 1));
        record(6, 0, yield_operand, 0);
        frame.extend(b"DONE");
        frame
    }

    #[test]
    fn binding_count_limit_applies_to_well_shaped_frames() {
        assert!(decode(&binding_frame(169, 339)).is_ok());
        assert!(decode(&binding_frame(170, 341)).is_err());
    }

    #[test]
    fn statement_operand_must_identify_the_current_root() {
        assert!(decode(&binding_frame(1, 3)).is_ok());
        assert!(decode(&binding_frame(1, 1)).is_err());
        assert!(decode(&binding_frame(1, 2)).is_err());
    }
}
