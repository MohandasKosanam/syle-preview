# Windows source build

The Syle Development Preview ships as source. The supported development configuration is Windows x64 with Rust and Cargo for x86_64-pc-windows-msvc, Microsoft Visual Studio x64 C++ tools and a Windows SDK. Cranelift 0.138.0 requires Rust 1.97.0 or newer. The preview's own toolchain and test results are recorded in the [evidence summary](../PREVIEW-EVIDENCE.md).

The [README](../../README.md#build-on-windows-x64) gives the locked dependency provisioning, offline build, tests, and first program commands. Set Cargo's target directory outside any synchronization directory. A native build needs a fresh destination file. The CLI reports diagnostics with byte positions for supported editions. P32 is a source-checking and semantic-observation profile. The native target is Windows P64.

Keep the source and Cargo.lock together. Build and test in an offline environment after dependencies have been provisioned. Delete the chosen build output directory when it is no longer needed. The preview has no system installer or background service.

The published source snapshot has no redistributed compiler binary, Windows tooling, or packaged registry dependencies. Independent Windows host qualification, release package contents and binary notices require separate verification before a qualified release.
