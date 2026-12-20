//! Process-local discovery tests. Simulated files in these rejection cases never run.
use std::{
    fs,
    os::windows::fs::OpenOptionsExt,
    path::Path,
    process::{Command, Output},
};
const CLI: &str = env!("CARGO_BIN_EXE_syle");

fn run(command: &mut Command) -> Output {
    command.output().expect("launch relocated compiler")
}
fn rejects(output: Output, code: &str) {
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    let message = String::from_utf8(output.stderr).unwrap();
    assert!(message.contains(&format!(": {code}:")), "{message}");
}
#[test]
fn relocated_frontend_and_discovery_errors() {
    let root = std::env::temp_dir().join(format!("syle portability 雪 {}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let cwd = root.join("client cwd");
    let bin = root.join("compiler home");
    fs::create_dir(&cwd).unwrap();
    fs::create_dir(&bin).unwrap();
    let compiler = bin.join("syle.exe");
    fs::copy(CLI, &compiler).unwrap();
    let src = "entrée.syl";
    let destination = "new output.exe";
    fs::write(cwd.join(src), b"x=4 Yield x").unwrap();
    let command = || {
        let mut c = Command::new(&compiler);
        c.current_dir(&cwd)
            .env("PATH", "")
            .env_remove("SYLE_TIMINGS");
        for name in [
            "SYLE_LINK_EXE",
            "SYLE_KERNEL32_LIB",
            "VCToolsInstallDir",
            "VSINSTALLDIR",
            "WindowsSdkDir",
            "WindowsSDKVersion",
            "VSCMD_ARG_TGT_ARCH",
        ] {
            c.env_remove(name);
        }
        c
    };
    let broken = || {
        let mut c = command();
        c.env("SYLE_LINK_EXE", "relative/link.exe");
        c
    };
    for args in [
        &["--version"][..],
        &["--help"],
        &["check", src, "--target", "p32"],
        &["check", src],
    ] {
        assert!(run(broken().args(args)).status.success());
    }
    let args = ["build", src, "-o", destination];
    rejects(run(broken().args(args)), "TC001");
    rejects(
        run(broken()
            .env("SYLE_KERNEL32_LIB", root.join("kernel32.lib"))
            .args(args)),
        "TC001",
    );
    rejects(
        run(command().env("VSCMD_ARG_TGT_ARCH", "arm64").args(args)),
        "TC004",
    );
    let linker = root.join("link.exe");
    let library = root.join("kernel32.lib");
    let explicit = || {
        let mut c = command();
        c.env("SYLE_LINK_EXE", &linker)
            .env("SYLE_KERNEL32_LIB", &library)
            .env("VSCMD_ARG_TGT_ARCH", "arm64")
            .env("VCToolsInstallDir", "invalid-relative");
        c
    };
    rejects(run(explicit().args(args)), "TC002");
    fs::write(&linker, b"not an executable").unwrap();
    rejects(run(explicit().args(args)), "TC004");
    fs::copy(CLI, &linker).unwrap();
    rejects(run(explicit().args(args)), "TC003");
    fs::write(&library, b"not an import library").unwrap();
    rejects(run(explicit().args(args)), "TC004");
    let locked = fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(&linker)
        .unwrap();
    rejects(run(explicit().args(args)), "TC005");
    drop(locked);
    rejects(
        run(command()
            .env("WindowsSdkDir", &root)
            .env("VCToolsInstallDir", &root)
            .env("WindowsSDKVersion", "../outside")
            .args(args)),
        "TC001",
    );
    let marker = root.join("VC/Auxiliary/Build");
    fs::create_dir_all(&marker).unwrap();
    fs::write(marker.join("Microsoft.VCToolsVersion.default.txt"), "..").unwrap();
    rejects(
        run(command().env("VSINSTALLDIR", &root).args(args)),
        "TC006",
    );
    assert!(!cwd.join(destination).exists());
    assert!(
        fs::read_dir(&cwd)
            .unwrap()
            .all(|p| p.unwrap().path().file_name() == Path::new(src).file_name())
    );
    fs::remove_dir_all(root).unwrap();
}
