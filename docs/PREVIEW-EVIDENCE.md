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
