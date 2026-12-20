# Development Preview evidence

The public compiler source covers Genesis and Evolution through SYL-046. The public command-line interface includes check, build and run, including scoped file and optional trusted-object interoperability support. Private bootstrap publication drivers and authorization records stay in the engineering environment. The corresponding public commands fail closed. Semantic bootstrap validation and supported source replays remain in the public source.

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
