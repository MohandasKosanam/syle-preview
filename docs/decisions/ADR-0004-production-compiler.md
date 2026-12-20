# ADR-0004 · First production compiler and backend

Accepted in SYL-006 by founder authorization. Genesis v0.0.1 targets Windows x86-64 MSVC with Cranelift 0.138.0. This implements SYL-COMP-001, SYL-COMP-002, SYL-COMP-003 and SYL-PROP-001. Other implementations and later targets may choose a different backend.

One Rust package contains a library and the syle driver. A span-preserving lexer and predictive parser produce ordered surface operations. Resolution assigns source-order binder IDs. Type validation uses the explicit P32 or P64 profile. Structured, typed Syle IR retains checked operations, ordered operands, lazy branches and original origins. A validator guards the native boundary. Only the backend imports Cranelift. A small compiled Windows adapter observes results and faults. The driver publishes a fully linked executable without overwriting existing files.

The root workspace excludes the historical experiments. Build and verification artifacts belong in a task-local temporary target directory. Frozen language authority remains [ADR-0003](ADR-0003-genesis-final-decisions.md).

## IR contract

Each program carries a target profile. Int uses its signed width and Bool is distinct. Each instruction carries its result type when it produces a stack value. A parallel origin array retains occurrence spans and related conditional ranges. Compare the profile and instruction sequence for typed equivalence. Source names and spans belong to the individual source.

The parser records expression operands in left-to-right postorder with explicit conditional delimiters. Operator aliases normalize at the point they are recognized. Each Bind consumes exactly one initializer and introduces the next ordinal. Every Read addresses an earlier ordinal. No binding occurs inside an expression. Checked Add and Div have implicit terminal R001/R002 failure edges. Branch consumes Bool, Else separates the two arms and Join merges one like-typed value from each. An arm cannot consume values below its entry stack depth. Exactly one final Yield consumes the sole integer result. Resolving both arms and validating their types precedes native lowering.

The independent IR boundary check replays typed stack effects, scope ordinals, bracketed branches, literal ranges, instruction annotations and final stack shape. Native lowering represents the join with a block parameter, materializes guard and failure edges, and evaluates only the selected arm. No source-level constant evaluator participates in production. The P32 observer lives exclusively in the conformance test.

The runtime adapter is compiled once during the Rust build and embedded as an object. Native linking requires the x64 MSVC linker and SDK import library at the discovered absolute paths. Target executables import Windows system services for stream writes and process exit. The driver stages into a unique output-volume directory, then publishes through a non-replacing hard link. This requires hard-link support on the output volume. An existing output is always preserved.
