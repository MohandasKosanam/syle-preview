fn main() {
    assert_eq!(
        std::env::var("TARGET").as_deref(),
        Ok("wasm32-unknown-unknown"),
        "the browser bridge requires wasm32-unknown-unknown",
    );
    println!("cargo:rustc-link-arg=--max-memory=67108864");
    println!("cargo:rustc-link-arg=-z");
    println!("cargo:rustc-link-arg=stack-size=2097152");
}
