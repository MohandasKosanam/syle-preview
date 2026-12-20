//! Project production Genesis instructions to the bounded SYLI interchange.
use syle::{
    Timings, compile,
    ir::{Op, Profile, Ty},
    source::Diagnostic,
};

pub fn export(source: &[u8], profile: Profile) -> Result<Vec<u8>, Diagnostic> {
    let program = compile(source, profile, &mut Timings::default())?;
    let word = |n: usize| u16::try_from(n).unwrap().to_le_bytes();
    let mut bytes = b"SYLI\x01\x00".to_vec();
    bytes.extend([if profile == Profile::P32 { 32 } else { 64 }, 1]);
    bytes.extend(word(source.len()));
    bytes.extend(word(program.instructions().len()));
    let mut values = Vec::new();
    for (offset, (instruction, origin)) in program
        .instructions()
        .iter()
        .zip(program.origins())
        .enumerate()
    {
        assert!(origin.related.is_none());
        let (op, left, right, payload) = match instruction.op {
            Op::Int(value) => (1, 0, 0, value.to_le_bytes()),
            Op::Read(binding) => (2, 0, 0, (binding as u64).to_le_bytes()),
            Op::Add | Op::Div => {
                let right = values.pop().unwrap();
                let left = values.pop().unwrap();
                (
                    if instruction.op == Op::Add { 3 } else { 4 },
                    left,
                    right,
                    [0; 8],
                )
            }
            Op::Bind(_) | Op::Yield => {
                let root = values.pop().unwrap();
                assert!(values.is_empty());
                match instruction.op {
                    Op::Bind(binding) => (5, root, 0, (binding as u64).to_le_bytes()),
                    _ => (6, root, 0, [0; 8]),
                }
            }
            ref unsupported => panic!("production emitted {unsupported:?} outside the profile"),
        };
        let ty = match instruction.ty {
            Some(Ty::Int) => {
                assert!(op < 5);
                values.push(offset + 1);
                1
            }
            None => {
                assert!(op >= 5);
                0
            }
            ty => panic!("unexpected production type {ty:?}"),
        };
        bytes.extend([op, ty]);
        for n in [origin.span.start, origin.span.end, left, right] {
            bytes.extend(word(n));
        }
        bytes.extend(payload);
    }
    assert!(values.is_empty());
    bytes.extend(b"DONE");
    Ok(bytes)
}
