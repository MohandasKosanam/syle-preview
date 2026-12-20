#[path = "src/msvc.rs"]
mod msvc;

use std::{env, path::PathBuf, process::Command};

fn main() {
    if env::var("CARGO_CFG_TARGET_ARCH").as_deref() == Ok("wasm32") {
        return;
    }
    println!("cargo:rerun-if-changed=runtime/windows.c");
    println!("cargo:rerun-if-changed=src/msvc.rs");
    for name in [
        "VCToolsInstallDir",
        "VSINSTALLDIR",
        "ProgramFiles",
        "ProgramFiles(x86)",
    ] {
        println!("cargo:rerun-if-env-changed={name}");
    }
    let bin = msvc::tool_dir("cl.exe").expect("locate the x64 MSVC C compiler");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let mut compiler = Command::new(bin.join("cl.exe"));
    println!("cargo:rerun-if-env-changed=SYLE_DISTRIBUTION_BUILD");
    if env::var_os("SYLE_DISTRIBUTION_BUILD").as_deref() == Some(std::ffi::OsStr::new("1")) {
        // MSVC also records the absolute object filename inside COFF debug metadata.
        compiler.arg("/experimental:deterministic").arg(format!(
            "/pathmap:{}=syle-runtime",
            out.display().to_string().replace('/', "\\")
        ));
    }
    let status = compiler
        .args(["/nologo", "/c", "/O1", "/GS", "/Zl", "/W4", "/WX"])
        .arg(format!("/Fo{}", out.join("runtime.obj").display()))
        .arg("runtime/windows.c")
        .env_remove("CL")
        .env_remove("_CL_")
        .status()
        .expect("compile Windows observation adapter");
    assert!(
        status.success(),
        "MSVC could not compile the Windows adapter"
    );
}
