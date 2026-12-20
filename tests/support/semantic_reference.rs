//! Wire projection of the production Genesis typechecked program.
use syle::{
    Timings, compile,
    ir::{Op, Profile, Ty},
    source::Diagnostic,
};

pub fn resolved(source: &[u8], target: Profile) -> Result<Vec<u8>, Diagnostic> {
    let program = compile(source, target, &mut Timings::default())?;
    let word = |size: usize| u16::try_from(size).unwrap().to_le_bytes();
    let mut bytes = b"SYLR\x01\x00".to_vec();
    bytes.extend([if target == Profile::P32 { 32 } else { 64 }, 1]);
    bytes.extend(word(source.len()));
    bytes.extend(word(program.instructions().len()));
    bytes.extend_from_slice(source);

    let mut roots = Vec::new();
    for (index, (instruction, origin)) in program
        .instructions()
        .iter()
        .zip(program.origins())
        .enumerate()
    {
        let (kind, left, right, binding, literal) = match instruction.op {
            Op::Int(value) => (1, 0, 0, u16::MAX, value),
            Op::Read(id) => (2, 0, 0, u16::try_from(id).unwrap(), 0),
            Op::Add | Op::Div => {
                let right = roots.pop().expect("right operand");
                let left = roots.pop().expect("left operand");
                (
                    if instruction.op == Op::Add { 3 } else { 4 },
                    left,
                    right,
                    u16::MAX,
                    0,
                )
            }
            Op::Bind(_) | Op::Yield => {
                let child = roots.pop().expect("statement expression");
                assert!(roots.is_empty());
                match instruction.op {
                    Op::Bind(id) => (5, child, 0, u16::try_from(id).unwrap(), 0),
                    _ => (6, child, 0, u16::MAX, 0),
                }
            }
            ref other => {
                panic!("production accepted operation outside the shared profile: {other:?}")
            }
        };
        if kind <= 4 {
            assert_eq!(instruction.ty, Some(Ty::Int));
            roots.push(index + 1);
        }
        bytes.extend([kind, 1]);
        bytes.extend(word(origin.span.start));
        bytes.extend(word(origin.span.end));
        bytes.extend(word(left));
        bytes.extend(word(right));
        bytes.extend(binding.to_le_bytes());
        bytes.extend(literal.to_le_bytes());
    }
    assert!(roots.is_empty());
    bytes.extend(b"DONE");
    Ok(bytes)
}

pub fn diagnostic(error: &Diagnostic) -> String {
    let (first, last) = error
        .related
        .map_or((65535, 65535), |(span, _)| (span.start, span.end));
    format!(
        "{} {} {} {first} {last}",
        error.code, error.span.start, error.span.end
    )
}
