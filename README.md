# Syle — Development Preview

Syle is a deterministic programming language for controlled English, mathematical expressions and conventional notation. The compiler checks formally defined source forms, resolves names, verifies types and ownership, and emits native Windows x64 code through a validated intermediate representation. Core compilation and execution run offline and require no AI service.

[Get started](https://mohandaskosanam.github.io/syle-preview/get-started/) · [Playground](https://mohandaskosanam.github.io/syle-preview/playground/) · [Language](specification/STATUS.md) · [Architecture](ARCHITECTURE.md) · [Roadmap](ROADMAP.md) · [VS Code tooling](docs/DEVELOPER-TOOLING.md) · [Preview scope](docs/PREVIEW-EVIDENCE.md)

~~~syle
Let left be 7
Let right be 5
Let total be left plus right
Yield if total exceeds 10 then total else 0
~~~

The program prints 12 followed by a newline. Genesis v0.0.1 is the default edition. Evolution v0.0.2 is opt-in and adds structured control flow, typed functions, Text, arrays, records, modules and further checked ownership operations. The Development Preview includes the native compiler source and a browser playground for Genesis and a bounded single-file Evolution profile. See the [website build guide](website/README.md) and [preview evidence](docs/PREVIEW-EVIDENCE.md#browser-playground) for the scope and checks. Production qualification and a native binary release remain pending.

## Build on Windows x64

Use Rust and Cargo with the x86_64-pc-windows-msvc host toolchain, the Visual Studio x64 C++ build tools, and a Windows SDK. From the checkout in PowerShell:

~~~powershell
$env:CARGO_TARGET_DIR = Join-Path $env:TEMP 'syle-preview-cargo'
cargo fetch --locked --target x86_64-pc-windows-msvc
cargo build --workspace --release --locked --offline
cargo test --workspace --locked --offline
$syle = Join-Path $env:CARGO_TARGET_DIR 'release\syle.exe'
& $syle check examples/mixed.syl
$exe = Join-Path $env:TEMP ('syle-' + [guid]::NewGuid() + '.exe')
& $syle build examples/mixed.syl -o $exe
if ($LASTEXITCODE -eq 0) { & $exe }
~~~

The fetch command provisions dependencies. An already provisioned workspace can start with the locked offline build. P32 supports semantic checking. Native generation uses Windows x64 P64. See the [Windows development guide](docs/distribution/GENESIS-DISTRIBUTION.md) and [compiler test suite](tests).

## Format source

Use `syle fmt program.syl` to format a source file, or `syle fmt --check program.syl` to check its layout. Select Evolution explicitly with `--edition evolution`. The [browser Playground](https://mohandaskosanam.github.io/syle-preview/playground/) offers the same formatter. [Formatting contract](docs/FORMATTER.md)

## Edit in VS Code

On Windows, the source extension provides compiler diagnostics, navigation, semantic highlighting and Format Document, plus explicit native check and build commands in trusted workspaces. [Install and verify from source](docs/DEVELOPER-TOOLING.md)

## Compile repeatedly in one process

On Windows x64, the optional `syle compile-session` command supports full, incremental, cached and parallel modes for Genesis and Evolution. It rereads sources on each request and can reuse parsed source within the session. [Session protocol and examples](docs/ADAPTIVE-COMPILATION.md)

## Use offline packages

For an explicit Evolution package project on Windows x64, use `syle package lock`, `syle package check` and `syle package build`. Dependencies are vendored locally and pinned by exact version and content. Dependency console access requires an explicit grant. [Manifest, lock and authority guide](docs/OFFLINE-PACKAGES.md)

## Development status

The Syle-authored compiler stages cover a bounded bootstrap profile. The Rust reference compiler and trusted native backend remain part of the development pipeline. See the historical [bootstrap evidence summary](docs/PREVIEW-EVIDENCE.md) for the verified scope. Decimal is under development in SYL-047 and awaits its native qualification. The first release contract, independent conformance, packaging and clean-host qualification remain open.

The original [vision](VISION.md) and [requirements](REQUIREMENTS.md) guide development toward near-human-level, general-purpose programming with compatible editions, extensibility and independent implementations.

## Contribute and report vulnerabilities

Use [GitHub Issues](https://github.com/MohandasKosanam/syle-preview/issues) for language and compiler feedback. Include the edition, profile and a small reproducible program. Follow [SECURITY.md](SECURITY.md) to report a suspected vulnerability privately.

Project-owned code and documentation use [Apache-2.0](LICENSE). [Third-party terms](THIRD-PARTY.md) and the separately governed Syle name, logo and brand identity remain in effect.
