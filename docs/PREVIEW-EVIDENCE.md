# Development Preview evidence

The public compiler source covers the Genesis and Evolution language profiles through SYL-046, with browser compilation, canonical formatting, Windows desktop VS Code tooling, adaptive compilation sessions and SYL-051 offline packages. The public command-line interface includes check, build and run, including scoped file and optional trusted-object interoperability support. Private bootstrap publication drivers and authorization records stay in the engineering environment. The corresponding public commands fail closed. Semantic bootstrap validation and supported source replays remain in the public source.

| Capability | Evidence |
| --- | --- |
| Genesis | Frozen specification, source forms, byte-span diagnostics and native Windows x64 execution. |
| Evolution | Opt-in functions, flow control, Text and collections, modules, checked ownership and supported interoperability. The typed Rust pipeline is the reference for its documented development profile. |
| SYL-045 | G0 → G1 → G2 → G3 built and ran on Windows x64 in the historical authorized scope. The complete G3 compiler IR reproduced at P32 and P64 semantic widths. |
| SYL-046 | The bounded compiler expression cohort reproduced all eight compiler images across P32/P64. An independently reviewed historical Windows P64 generation matched 22 native application observations. Ten historical Mission fixtures also passed. |
| SYL-047 | The engineering checkpoint matched 504 parser comparisons, 904 V23 observations, and 1,280 seeded Decimal v1 arithmetic observations. It also checked 88 V23 semantic ownership artifacts. At P32 and P64, all four compiler stages reproduced their typed IR byte for byte across successive rebuilds, and the 2 MiB source and 8 MiB project limits passed exact checks. At P64, all 17 Decimal application images reproduced byte for byte. All six final offline gates passed, with 306 tests each in debug and release. All ten Mission fixtures and the read-only native preflight passed. SYL-047 closed as engineering verified. Native Decimal and V23 ownership acceptance are deferred to SYL-047N. Independent host qualification and a separately authored implementation remain open. |

The approved conditional M09 release scope keeps Genesis as the default and retains the existing opt-in Evolution edition. Decimal v1 may be offered as a separate opt-in after qualification. M09 qualification remains open.

The attached [language specifications](../specification/STATUS.md) identify approved forms and research directions. See the [Progress page](https://mohandaskosanam.github.io/syle-preview/progress/) for the evidence-based readiness summary.

## Browser playground

The playground uses the Rust frontend and executes admitted typed instructions in a browser worker backed by WebAssembly. It uses P64 signed integers and supports frozen Genesis and a bounded, single-file Evolution profile. The Evolution profile covers control flow, typed functions and recursion, Text, Int and Bool arrays with read-only traversal, required Int, Bool and Text input, legacy integer `Read`, and console output. File access, imports, foreign functions, records, generic and tagged types (including recoverable `ReadLine`), Decimal and place mutation are outside this profile. The playground loads static site assets. Compilation and execution use the local browser and require no AI or remote execution service.

The browser admits up to 32 KiB of source, 64 KiB of stdin, 4,096 compiled instructions and 64 functions. Each run has a budget of 100,000 fuel units for instructions and data-dependent work, up to 64 KiB of stdout, 2 MiB of live value payload and 16,384 runtime slots across active calls. The WebAssembly module has a 64 MiB memory maximum and the worker has a 10-second compilation/execution timeout after initialization. Initial loading has a separate 45-second bound.

Local verification passed 36 WebAssembly fixtures, including 26 comparisons against the Windows P64 reference. Separate local checks in Chrome 159 and Edge 159 on Windows exercised compiled examples and mobile viewport and touch emulation. These results cover the tested browser profile. Physical mobile devices and Safari have not been tested. Full native parity, SYL-047N native acceptance and M09 qualification remain open. See the [website verification commands](../website/README.md).

## Canonical formatter

SYL-048 adds `syle fmt` and `syle fmt --check` for frozen Genesis and opt-in Evolution, and a Format action in the executable browser playground. The production lexer and parser preserve token spelling, order, structurally significant gaps, quoted text, paragraph breaks and continuation structure. Before accepting a validated transformation, the tooling compiles both sources and compares canonical typed meaning and effect metadata. The approved grammar has no comment productions. See the [formatting contract](FORMATTER.md).

The [transformation ledger](../tests/specification/FORMATTER-CORPUS.tsv) records SHA-256 identities for 1,642 source and formatted pairs. The retained corpus checks compare 565 accepted and 101 rejected example profile observations, plus 3,010 historical fixture/width observations (1,886 accepted, 1,124 rejected). Native before/after tests exercise arithmetic, control flow, output, input, ownership, faults and a module import case. The repeated corpus export reproduced all 3,284 input/output files byte for byte.

The local browser build passed 36 execution cases and 14 formatting cases, including 26 and 11 respective Windows P64 comparisons. Chrome and Edge on Windows each passed 30 route/viewport combinations and 26 interactive groups, including responsive desktop and mobile emulation. Independent review verified the shared formatting contract, protected native staging, bounded Worker behavior and the exact local Wasm's import-free interface. The native filesystem operation requires a trusted, stable local parent. See the [verification commands](../website/README.md).

All six locked offline Cargo gates passed on the exact public compiler candidate, with 249 tests in debug and 249 in release, including formatter and protected-staging regression tests. All ten historical Mission fixtures passed against the fresh ordinary Windows P64 reference. Under the original progress rubric, V41 earned its one Vision point. Product and provisional Mission scores and all remaining qualification obligations are unchanged.

## Desktop VS Code tooling

SYL-049 provides a source extension for Windows desktop VS Code, backed by the compiler's Genesis and opt-in Evolution analysis and canonical formatter. It supplies source-range diagnostics, Go to Definition, document symbols and semantic highlighting. It also offers explicit native Check Source and P64 Build Executable commands in a trusted local workspace. Decimal v1 and Marketplace distribution are outside the preview scope. [Setup and reproduction](DEVELOPER-TOOLING.md)

Local development checks in desktop VS Code 1.151.1 on Windows passed in normal and Restricted Mode profiles. The normal profile exercised Genesis definition lookup, semantic tokens and formatting, and Evolution diagnostics, lexical resolution, scoped vocabulary navigation, import and qualified export navigation. An invalid imported private call produced a diagnostic with a related source location and withheld definition results. Navigation returned after the source was corrected. The native command checks covered Check Source, P32 build refusal, successful P64 emission to a new local path and refusal to replace the resulting executable. Restricted Mode kept navigation and native Check Source inactive. [Desktop integration cases](../editor/vscode/test/host.cjs)

P08 library qualification remains open. The product gate requires approval of the exact artifact's minimal library and essential services and verification of core-only behavior and every shipped export on that artifact. [Library API](library/API.md) · [Progress methodology](progress/SYLE-PROGRESS-METHODOLOGY.md)

All six final locked offline Cargo gates passed on the exact public compiler inputs, with 251 tests per configuration. Both semantic widths passed compiler and editor diagnostic comparisons. Ten historical Mission fixtures passed, and the browser continued to pass 36 execution and 14 format cases. V42 earned its existing one-point credit under the original rubric. P08 remains open for approval and exact product-artifact verification.

## Adaptive compilation sessions

SYL-050 adds the opt-in local Windows x64 `compile-session` command for Genesis and Evolution checks at P32 and P64 and native P64 builds. Full mode checks each request from source, incremental and cached modes reuse successful parses within a process, and parallel mode checks resolved function bodies with deterministic result and diagnostic ordering. Every compilation request reopens and revalidates its source inputs and project. The one-shot CLI and browser follow their existing workflows. [Session guide](ADAPTIVE-COMPILATION.md)

The [audit](../tests/audit/adaptive-compilation.cjs) compares the modes with one-shot compilation across edits, dependency and vocabulary changes, first diagnostics, and Windows P64 program output and faults. The [benchmark](../benchmarks/adaptive-compilation.cjs) reports check and build request timing, separate process timing and Windows peak working set for a pinned fixture run. P08 requires its own approval and replay on the exact product artifact.

### Windows measurements

Seven trials replayed an Evolution P64 project with eight imported modules and 392 functions on Windows x64. The table shows median compiler request time and median session peak working set. Every native test program matched its expected output.

| Mode | Cold check | Unchanged check | Entry edit | Imported vocabulary edit | Native build | Peak working set |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Full | 18.24 ms | 8.35 ms | 8.58 ms | 8.83 ms | 139.00 ms | 9.27 MiB |
| Incremental | 17.61 ms | 6.96 ms | 7.39 ms | 7.50 ms | 137.78 ms | 10.07 MiB |
| Cached | 17.06 ms | 7.39 ms | 8.17 ms | 7.50 ms | 139.12 ms | 10.05 MiB |
| Parallel | 18.43 ms | 8.34 ms | 10.62 ms | 9.32 ms | 143.50 ms | 9.75 MiB |

A cold check starts with an empty session cache. The operating system file cache was unmanaged. Request times exclude process startup and edits. Working set covers the compiler session and excludes linker children. These observations describe one local workload, with variation among trials and no general performance or release-budget claim. [Benchmark reproduction](ADAPTIVE-COMPILATION.md#reproduce-on-windows)

The corrected public compiler passed all six locked offline Cargo gates with 255 tests in each configuration, all ten historical Mission fixtures, and the 16-case four-mode edit audit. The audit reproduced seven native outcomes, four denied native builds and 16 concurrent requests. Independent review confirmed exact-source reuse, the source-size guard and ordered diagnostics. The original V05 gate earns one Vision point. P08 awaits approval and verification on the exact product artifact.

## Offline packages

SYL-051 verifies exact-pin Evolution package projects with local vendoring, canonical locks and explicit default-deny console grants on Windows x64. Check supports P32 and P64. Build uses the validated typed IR and the existing Windows P64 backend. All four session modes revalidate declared manifests, lock and source bytes before applying parse reuse. [Offline package guide](OFFLINE-PACKAGES.md)

The 50-case [qualification corpus](../tests/audit/package-qualification.cjs) compared exact locks and byte-identical native executables across relocated copies, checked declared dependency and private helper behavior, and exercised refusal of altered sources, inaccessible imports, missing console grants and invalid locks. The two relocated executables printed the same four lines, `c`, `13`, `20` and `45`, with empty stderr and exit status 0. A separate test compares complete typed IR and source spans at both widths and exact P64 object bytes. Independent review verified the sealed Windows snapshot and native emission boundaries.

The founder approved the exact 22-export library selection. P08 still requires the exact approved product artifact, service and authority inventory, and replay of core-only behavior and every shipped export on that artifact. Qualification of package v1 for a first public release remains a product-scope decision.

The public candidate passed all six locked offline Cargo gates with 262 tests per configuration and all ten historical Mission fixtures. Local Wasm and desktop editor regressions passed. V33 earns its original two Vision points. Product and provisional Mission readiness retain their existing scores.

## Integrated reference workflow

The SYL-052 rehearsal uses a manifest-pinned Windows x64 reference built from the published SYL-051 compiler source. A separately authored replay on the development Windows host passed 68 installation, programming, diagnostic, formatting and package checks, plus the staged VS Code extension checks. The library replay covered all 22 approved exports, with 184 native program executions. The staged CLI matched 374 Genesis, 7,800 other Evolution and 374 library frontend observations across both widths. Four library observations check compilation of cases whose allocation faults require a separate instrumented runner. [Versioned Windows reference guide](distribution/SYL-052-REFERENCE-GUIDE.md)

M09 approval and the exact product artifact remain open. P08, P09, P11 and P17 retain their original acceptance requirements. The site publishes the reference guide and existing source preview. [Project progress](progress/SYLE-PROJECT-PROGRESS.md)
