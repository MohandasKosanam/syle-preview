use std::{fs, process::Command};
const CLI: &str = env!("CARGO_BIN_EXE_syle");

#[test]
fn development_preview_refuses_private_bootstrap_publication_commands() {
    for command in [
        "emit-bootstrap",
        "emit-bootstrap-evolution",
        "emit-bootstrap-scanner",
        "emit-bootstrap-component",
    ] {
        let output = Command::new(CLI).arg(command).output().unwrap();
        assert_eq!(output.status.code(), Some(2));
        assert!(output.stdout.is_empty());
        assert_eq!(
            std::str::from_utf8(&output.stderr).unwrap(),
            "B107: bootstrap publication is unavailable in this Development Preview\n"
        );
    }
}
#[test]
fn files_statuses_and_publication() {
    let dir = std::env::temp_dir().join(format!("syle reliability {}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let source = dir.join("user input.syl");
    let target = dir.join("user output.exe");
    let build = || {
        Command::new(CLI)
            .arg("build")
            .arg(&source)
            .arg("-o")
            .arg(&target)
            .output()
            .unwrap()
    };
    assert_eq!(build().status.code(), Some(1));
    assert!(!target.exists());
    fs::write(&source, b"Yield 1.5.").unwrap();
    fs::write(&target, b"keep").unwrap();
    assert!(!build().status.success());
    assert_eq!(fs::read(&target).unwrap(), b"keep");
    fs::write(
        &source,
        b"leftover = -9 / 2 Yield if leftover == -4 then 456 else 8",
    )
    .unwrap();
    assert!(!build().status.success());
    assert_eq!(fs::read(&target).unwrap(), b"keep");
    fs::remove_file(&target).unwrap();
    let command = || {
        Command::new(CLI)
            .arg("build")
            .arg(&source)
            .arg("-o")
            .arg(&target)
            .spawn()
            .unwrap()
    };
    let mut a = command();
    let mut b = command();
    let mut codes = [a.wait().unwrap().code(), b.wait().unwrap().code()];
    codes.sort();
    assert_eq!(codes, [Some(0), Some(1)]);
    let result = Command::new(&target).output().unwrap();
    assert_eq!(result.status.code(), Some(0));
    assert_eq!(result.stdout, b"456\n");
    assert!(result.stderr.is_empty());
    assert!(fs::read_dir(&dir).unwrap().all(|x| {
        !x.unwrap()
            .file_name()
            .to_string_lossy()
            .starts_with(".syle-build-")
    }));
    let out = Command::new(CLI)
        .arg("build")
        .arg(&source)
        .arg("-o")
        .arg(dir.join("no-parent/a.exe"))
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    for args in [["--target", "p32"], ["--target", "wasm"]] {
        let out = Command::new(CLI)
            .arg("build")
            .arg(&source)
            .arg("-o")
            .arg(&target)
            .args(args)
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(2));
    }
    fs::write(&source, b"Yield 2147483648").unwrap();
    assert!(
        !Command::new(CLI)
            .arg("check")
            .arg(&source)
            .args(["--target", "p32"])
            .output()
            .unwrap()
            .status
            .success()
    );
    for opt in ["--help", "--version"] {
        assert!(
            Command::new(CLI)
                .arg(opt)
                .output()
                .unwrap()
                .status
                .success()
        );
    }
    let invalid = dir.join("invalid-object.exe");
    let error = syle::link::executable(b"invalid COFF", &invalid).unwrap_err();
    assert!(error.to_string().starts_with("TC007:"), "{error}");
    assert!(!invalid.exists());
    assert!(fs::read_dir(&dir).unwrap().all(|entry| {
        !entry
            .unwrap()
            .file_name()
            .to_string_lossy()
            .starts_with(".syle-build-")
    }));
    assert!(!invalid.exists());
    assert!(fs::read_dir(&dir).unwrap().all(|e| {
        !e.unwrap()
            .file_name()
            .to_string_lossy()
            .starts_with(".syle-build-")
    }));
    fs::remove_dir_all(dir).unwrap();
}
