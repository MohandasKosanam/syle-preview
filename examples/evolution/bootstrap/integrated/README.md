# SYL-044 integrated compiler profile

This development profile carries existing Evolution owned alternatives and typed console input through the Syle-authored compiler. ADR-0019 governs owned alternatives. ADR-0028 governs input and its recoverable application errors. The profile uses the expanded scanner, vocabulary and phrase modules from SYL-043 and the established page helpers. Stage the complete source closure with the original basenames. The accepted SYL-043 profile retains its own source files and transport versions.

## Transport contract

The scanner retains SYET v5. Source and parsed project envelopes retain SYMS v5 and SYMP v5. Each parsed frame uses SYEP v8. The resolved project and frames use SYGR and SYER v10. Canonical typed project and frames use SYGI and SYEI v14. Rows retain their 18-byte layout and existing positions. Artifacts use the established source, frame, module and project capacities. A stage accepts only its designated input revision.

| Extension | Representation |
| --- | --- |
| Owned alternative signature and value types | 20 for `Option<Text>`, 21 for `Result<Text>`. Existing scalar types retain tags 16–19. |
| Payload kind | 1 Int, 2 Bool, 7 Text. Text constructors reuse opcodes 89–91. Present constructors retain family word 1 for Option or 2 for Result. None and Failure retain the payload-kind word. |
| Owned alternative access | Consume through Move opcode 59. Scalar copy and Text inspection keep their existing opcodes and type restrictions. |
| Match | Opcodes 92–94 and the existing family, binder, branch and join fields. The selected Text binder owns the active payload. A continuing arm can transfer that Text into an ordinary Text match result. |
| Recoverable read | Opcode 96, payload kind in word 0, other payload words zero. Resolved result tag 18, 19 or 21. |
| Required read | Opcode 97 with the same payload layout, resolved result tag 1, 2 or 7. The following ordinary Bind initializes a fresh slot after a successful read. |
| Legacy Int read | Parsed opcode 98 carries the target identifier origin. Resolution places the binding ID in word 0 and selects opcode 98 for an ordinary slot or 99 for a mutable traversal element. Both use type zero. |

Read rows carry the full expression or statement span and no related origin. Parsed rows use type zero and the payload kind. A required read includes the terminal type word and the Bind carries only the identifier origin. The recoverable expression includes the closing `End read`. Both typed reads are existing console-input effects. The new source-free reader validates the exact version and structured ownership through the shared typed Program validator. It provides observation only.

ADR-0044 exercised one exact Windows P64 generation and two intake applications, with independent pre-emission and final reviews. Both one-time claims were consumed. Each additional generation requires separate scoped authorization. Exact acceptance

## Reproduce semantic tests

Use the repository root and an empty local evidence directory. Set `CARGO_TARGET_DIR` to a task-local directory outside the synced checkout. Run the named harness tests with the locked offline dependencies.

```powershell
$env:SYLE_INTEGRATED_EVIDENCE = 'C:\path\to\empty\evidence'
cargo test --release --lib --locked --offline integrated_ -- --nocapture
```

Set `SYLE_INTEGRATED_SELF_WIDTH` to `32` or `64` for complete compiler-source replay. For capacity replay, set `SYLE_INTEGRATED_CAPACITY_WIDTH` and supply the retained SYL-043 exact source-pack directory in `SYLE_INTEGRATED_CAPACITY_FIXTURES` and its matching width's canonical output directory in `SYLE_INTEGRATED_CAPACITY_BASELINE`. Use a fresh evidence directory per run. The six-image Windows P64 acceptance is tied to the exact manifest and independent observations. Manifest · Engineering report
