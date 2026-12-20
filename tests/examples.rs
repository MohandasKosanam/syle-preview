use std::{
    fs,
    path::Path,
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};
use syle::{Timings, compile, ir::Profile};

#[path = "support/finished_image.rs"]
mod finished_image;

#[test]
fn four_source_files_and_threshold_variants() {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("syle acceptance {} {stamp}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    for right in [5, 3, 2] {
        let mut canonical = None;
        for name in ["english", "symbolic", "mixed", "multiline"] {
            let original = Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("examples")
                .join(format!("{name}.syl"));
            let source = if right == 5 {
                original
            } else {
                let text = fs::read_to_string(original).unwrap();
                let variant = text
                    .replace("right = 5", &format!("right = {right}"))
                    .replace("right be 5", &format!("right be {right}"));
                let file = dir.join(format!("{name}-{right}.syl"));
                fs::write(&file, variant).unwrap();
                file
            };
            let ir = compile(
                &fs::read(&source).unwrap(),
                Profile::P64,
                &mut Timings::default(),
            )
            .unwrap();
            let first = canonical.get_or_insert_with(|| ir.instructions().to_vec());
            assert_eq!(ir.instructions(), first);
            let exe = dir.join(format!("{name}-{right}.exe"));
            let built = Command::new(env!("CARGO_BIN_EXE_syle"))
                .arg("build")
                .arg(source)
                .arg("-o")
                .arg(&exe)
                .output()
                .unwrap();
            assert!(
                built.status.success(),
                "{}",
                String::from_utf8_lossy(&built.stderr)
            );
            let pe = fs::read(&exe).unwrap();
            let offset = u32::from_le_bytes(pe[0x3c..0x40].try_into().unwrap()) as usize;
            assert_eq!(&pe[offset..offset + 6], b"PE\0\0\x64\x86");
            let run = Command::new(&exe).output().unwrap();
            assert_eq!(run.status.code(), Some(0));
            assert!(run.stderr.is_empty());
            assert_eq!(
                run.stdout,
                if right == 5 {
                    b"12\n".as_slice()
                } else {
                    b"0\n"
                }
            );
            finished_image::remove_finished_image(&exe).unwrap();
        }
    }
    fs::remove_dir_all(dir).unwrap();
}
