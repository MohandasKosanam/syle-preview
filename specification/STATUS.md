# Design status

**SYL-006 · GENESIS_VERTICAL_SLICE_VERIFIED.** The [final founder decisions](../docs/decisions/ADR-0003-genesis-final-decisions.md), [frozen specification](genesis/GENESIS-v0.0.1.md) and [active ledger](../tests/specification/GENESIS-CONFORMANCE-BASELINE.md) govern Genesis. [ADR-0004](../docs/decisions/ADR-0004-production-compiler.md) records authorization for the Windows x86-64 production proof. Earlier dockets preserve their historical status.

## Reading the register

- **Confirmed** means the founder required the property or direction.
- **Proposed** means a candidate solution or release boundary awaits a decision.
- **Unresolved** means an observable rule or engineering choice still needs a decision or evidence.
- **Deferred** means delivery lies beyond the proposed first-release boundary. Its requirement remains in force.
- **Implemented** requires an identifiable capability in an implementation.
- **Verified** requires recorded results against the applicable requirement and configuration.

A design commitment and delivery evidence answer different questions. The register can therefore show a confirmed requirement alongside a deferred implementation. Release assignments in the [roadmap](../ROADMAP.md) are approved. Detailed evidence gates remain proposed.

| Area and requirement IDs | Confirmed direction | Proposed, unresolved or deferred |
|---|---|---|
| Identity and formal meaning · SYL-LANG-001, SYL-LANG-002, SYL-LANG-003, SYL-LANG-004, SYL-LANG-005 | Syle, `.syl`, human-first formal English, mathematical and traditional forms, shared meanings, line/paragraph/block structures, English-only executable human-language grammar | Paragraph support, same-line statements and multiline statements required in the proof. One trailing period is optional per statement. Evolution adds explicitly terminated conditional and loop blocks and supports Unicode Text as application data. Tooling localization remains future work. |
| Core independence · SYL-AI-001, SYL-AI-002 | Deterministic offline core. Any future AI service uses an optional standardized extension interface. | AI integration deferred and conditional. |
| Grammar and scope · SYL-GRAM-001, SYL-GRAM-002, SYL-GRAM-003, SYL-GRAM-004 | Stable core, deterministic use of context and types, conflict detection, explicit module and extension scopes | Earlier explicit references and implicit creation in binding contexts required. Closed proof grammar. The frozen aliases and fresh-only policy apply. Future extension conflicts remain open. |
| Compiler · SYL-COMP-001, SYL-COMP-002, SYL-COMP-003, SYL-COMP-004, SYL-COMP-005, SYL-COMP-006 | Rust bootstrap, independent IR, established backend, Cranelift evaluation, proportional cost, multiple targets and adaptive builds | The scalar proof uses Syle-owned structured typed IR and Cranelift 0.138.0 on Windows x86-64. Additional targets, caching, incremental and parallel builds deferred. |
| Performance · SYL-PERF-001, SYL-PERF-002, SYL-PERF-003 | Fast startup and processing, efficient native execution, low memory, reproducible stage measurements and an equivalent-work CPython investigation | Workloads and budgets unresolved. Initial source-to-executable measurements are recorded in the implementation report. Production budgets and comparisons remain open. |
| Types and memory · SYL-MEM-001, SYL-MEM-002 | Deterministic static inference, optional annotations, sound ownership and borrowing with optional explicit control | Default integers must follow the target. Signed P32/P64 profiles, checked arithmetic and truncation toward zero are frozen. Evolution development covers scoped ownership and borrowing. General lifetimes and stable generic and tagged type interfaces remain open. |
| Execution · SYL-EXEC-001, SYL-EXEC-002 | Sequential semantics and a path to dependency-driven, reactive and event-driven execution | Left-to-right order, strict Bool guards, static checking of both arms and selective execution approved. Successful Genesis result uses decimal ASCII plus LF, empty stderr and exit 0. Faults use empty stdout, a stable code plus LF on stderr and exit 1. Advanced models deferred. |
| Security · SYL-SEC-001, SYL-SEC-002 | Capability-based permissions, resource boundaries and explicit trust or unsafe operations including the FFI | Host authority and enforcement mechanism unresolved. General host access and foreign trust modes deferred. |
| Interoperability · SYL-INTEROP-001, SYL-INTEROP-002 | External libraries, modules, explicit embedding, a standardized FFI, adapters and optional foreign tools | ABI, ownership contracts, isolation and failure handling unresolved. Delivery deferred. |
| Compatibility and library · SYL-STD-001, SYL-STD-002, SYL-STD-003, SYL-STD-004 | Publicly implementable and vendor-independent specification, stable core, minimal library, optional modules, versioned editions/extensions, compatibility suite | Development edition selection uses an explicit CLI option. The core library boundary and future default-edition policy remain open. Extended ecosystem deferred. |
| Long-term stewardship · SYL-STD-005, SYL-STD-006 | Self-hosting, independent implementations and an open standardization path | Delivery deferred to Universal. External adoption remains an ambition. |
| Engineering candidates · SYL-PROP-001, SYL-PROP-002, SYL-PROP-003 | The founder requires evaluating Cranelift and delivering a small coherent first release. | Cranelift 0.138.0 is adopted for the first Windows x64 backend. The proof grammar and original-byte spans are specified. General extension-origin policy remains open. The scalar proof is v0.0.1. |

## Implementation and verification evidence

The Rust CLI checks frozen Genesis source for P32/P64 and builds native Windows x86-64 P64 executables. The implementation report records the environment and limits. The observations ledger distinguishes native executions, compiler rejections, P32 typed-IR observations and future cases. Native P32 and v0.1.0 product delivery remain future work.

## Evolution v0.0.2 development

[ADR-0006](../docs/decisions/ADR-0006-strategic-language-evolution.md) distinguishes confirmed strategy, scoped conventions and future proposals. [Evolution](evolution/EVOLUTION-v0.0.2.md) adds explicit scalar updates, integer operations and comparisons, Boolean logic and lazy evaluation. The engineering report records verification scope. ADR-0007 authorizes conditional statements, precondition loops and lexical child scopes. The control-flow report records native P64 and semantic P32 evidence. Genesis remains the default edition. Packaging and second-host qualification remain deferred.

## Interactive programs

Evolution supports direct UTF-8 literal output, scalar output and signed decimal input into visible Int bindings. Console effects execute in statement order. Failure preserves prior output. [Runtime contract](evolution/EVOLUTION-v0.0.2.md#console-statements) · ADR-0008 · Local verification

## Scalar functions

SYL-012 verifies typed calls and bounded direct and mutual recursion locally in opt-in Evolution. P64 runs natively on Windows x64. P32 uses frontend checks and a test observer. ADR-0009 records scoped conventions and the stack argument. [Current rules](evolution/EVOLUTION-v0.0.2.md#functions-and-calls). Edition promotion, permanent limits, general ownership and external interfaces remain open.

## Owned Text

SYL-013 adds single-owner immutable Text, static move checking and deterministic native cleanup to opt-in Evolution. [Rules](evolution/EVOLUTION-v0.0.2.md#ownership-and-text) and ADR-0010 supersede earlier scalar-only restrictions in this scope. P32 remains semantic only. General borrowing, collections and edition freeze remain open.

## Controlled borrowing

SYL-014 adds signature-directed read-only Text loans, forwarding and static conflict and escape checks to opt-in Evolution. The [borrowing rules](evolution/EVOLUTION-v0.0.2.md#read-only-borrowing), ADR-0011 and local verification define this increment. General lifetime inference, mutable borrowing and edition promotion remain open.

## Text operations and scalar arrays

SYL-015 adds four Text operations and owned Int and Bool arrays to opt-in Evolution. Arrays support bounded literal construction, checked indexing, direct owner mutation, length, moves and read-only borrowing. See the [development rules](evolution/EVOLUTION-v0.0.2.md#text-operations), ADR-0012, and local verification. Collection resizing, owned elements and general references remain open.

### Runtime-sized arrays and exclusive access

SYL-016 adds bounded runtime construction for Int and Bool arrays, including size zero, and call-scoped exclusive array parameters with shared and exclusive reborrowing. The caller retains ownership and can inspect the updated elements on return. [Development rules](evolution/EVOLUTION-v0.0.2.md#runtime-sized-construction) · ADR-0013 · Local verification

### Read-only traversal and summation

SYL-017 adds `For each` and `Sum of` to opt-in Evolution. Both use shared access for bounded traversal of scalar arrays. Summation supports an Int projection, an optional Bool filter and sequential checked arithmetic. [Development rules](evolution/EVOLUTION-v0.0.2.md#scalar-array-traversal) · ADR-0014 · Local verification

### Indexed traversal and scalar records

SYL-018 adds optional index copies in both traversal forms and nominal records with Int and Bool fields. Scalar record arguments, results and assignments use value semantics. [Development rules](evolution/EVOLUTION-v0.0.2.md#indexed-traversal) · ADR-0015 · Local verification

### Offline modules and the library candidate

SYL-019 verifies explicit local imports, function visibility and integrated module compilation. SYL-020 uses that contract for a versioned optional library of ordinary Syle source. The candidate's runtime authority is reviewed separately from compiler-time loading and linking. The public library scope, effect declarations and independent clean-host qualification remain open. Module decision · [Library API](../docs/library/API.md) · [Authority assessment](../docs/library/AUTHORITY.md)

### Optional scalar values and typed results

SYL-021 adds `Option<Int>`, `Option<Bool>`, `Result<Int>` and `Result<Bool>` to opt-in Evolution. These values copy by value and can cross local module boundaries through typed function signatures. Exhaustive match expressions check both arms, evaluate the selector once and run only the selected arm. An application error is an Int value that a program can handle explicitly. [Development rules](evolution/EVOLUTION-v0.0.2.md#optional-values-and-typed-results) · Decision and founder review entries

### Bounded generics and owned alternatives

SYL-022 adds static specialization of one scalar type parameter, including through module exports, and move-only `Option<Text>` and `Result<Text>` in opt-in Evolution. Exhaustive matching can consume a tagged owner, bind its Text payload and transfer a Text result. Permanent generic syntax, permanent optional and result representation, product library and authority approval, independent clean-host evidence, and licensing and public-release authorization remain open. [Development specification](evolution/EVOLUTION-v0.0.2.md#bounded-generic-functions) · Decision · Engineering evidence

### Unicode Text and controlled-English expressions

SYL-023 implements Unicode scalar count, code-point lookup, scalar reversal, first substring occurrence and palindrome testing in opt-in Evolution. Named Text inputs use existing shared loans. Reversal creates an independent owner and the read-only operations allocate no heap storage. `whether word is a palindrome` and `Find first occurrence of pattern in text End find` select the corresponding canonical intrinsics under contextual parsing and same-unit function collision checks. Local Windows P64 executions produced identical `true` and `6` output for the English and conventional examples, with empty stderr and exit 0 in both runs. [Development specification](evolution/EVOLUTION-v0.0.2.md#unicode-scalar-operations) · Decision · Engineering evidence

### Collection comprehensions and conditional counting

SYL-024 specifies `Collect of` and `Count elements for` in opt-in Evolution. Both traverse a named scalar array under shared access. Collect reserves a single allocation before reading an element, filters before projection and publishes the initialized prefix as an owned array. Count uses a checked target-width accumulator and introduces no result allocation. Local production qualification and the integrated native application passed on Windows P64. P32 evidence covers the frontend and independent semantic observer. Integrated evidence [Development specification](evolution/EVOLUTION-v0.0.2.md#collection-comprehensions-and-conditional-counting) · Decision · [Mission checklist](../docs/progress/MISSION-SANKRANTI.md)

### Controlled-English comparisons, integer updates and counted repetition

SYL-025 specifies six comparison phrases with existing typed meanings, checked `Increase` and `Decrease` statements for mutable Int bindings, and `Repeat expression do … End repeat` in opt-in Evolution. Counted repetition evaluates its Int count once, skips the body for nonpositive counts and applies the existing loop ownership rules. Local P64 and semantic P32 qualification and independent safety review passed. Integrated evidence The Mission's permanent specification, product library, authority and capability boundary, clean-host, licensing and release gates remain open. [Development specification](evolution/EVOLUTION-v0.0.2.md#controlled-english-comparisons) · Decision · [Mission checklist](../docs/progress/MISSION-SANKRANTI.md)

### Deterministic contextual references

SYL-026 scopes `Compute expression End compute`, `the result`, `the current element` and `the current index` to opt-in Evolution. The resolver maps the latest lexically visible Compute to an immutable Int or Bool snapshot and maps traversal references to the existing innermost binders. The innermost traversal must declare an explicit index for `the current index`. The candidate preserves E-081's G006 code and primary byte span `10..16` and gives a message about the missing Compute context. Local Windows P64 and P32 semantic qualification and independent safety review passed. Engineering evidence [Development specification](evolution/EVOLUTION-v0.0.2.md#deterministic-contextual-references) · Decision · [Mission checklist](../docs/progress/MISSION-SANKRANTI.md)

### Structured function returns

SYL-027 authorizes early `Return expression` inside statement If, While, Repeat and For each blocks in opt-in Evolution functions. Each function still requires a final outermost Return. The structured typed IR uses the existing return operation, and validation checks the full lexical body. Ownership joins use only continuing paths, and successful return processing closes the returning invocation's active traversal accesses and transfers any result owner before local cleanup. This covers the scoped execution, ownership and typed IR requirements `SYL-EXEC-001`, `SYL-MEM-002` and `SYL-COMP-002`. The integrated local P64, semantic P32 and independent safety checks passed. The supported product edition and package qualification remain pending. Verified evidence [Development specification](evolution/EVOLUTION-v0.0.2.md#structured-function-returns) · Decision · [Mission checklist](../docs/progress/MISSION-SANKRANTI.md#integrated-fixtures)

### Structured loop control

SYL-028 scopes the contextual statements `Exit loop` and `Continue loop` to opt-in Evolution. Both target the nearest lexical statement While, Repeat or For each. The typed tape identifies the exact opener and validates completed statement boundaries. Ownership checking compares continuing edges with the relevant loop entry, joins exits with ordinary completion and checks dormant suffixes without including their state at reachable destinations. Exit ends the target traversal loan where present. Continue preserves the loan and uses the loop's ordinary iteration transition. This serves `SYL-GRAM-002`, `SYL-COMP-002`, `SYL-MEM-002` and `SYL-EXEC-001`. Native P64, semantic P32 and independent safety checks passed. Permanent specification approval, candidate package execution and separate Windows host replay remain pending. Verified evidence · [Development specification](evolution/EVOLUTION-v0.0.2.md#structured-loop-transfers) · Decision · [Mission preflight](../docs/progress/MISSION-SANKRANTI.md#package-and-independent-host-preflight)

### Mutable scalar array traversal

SYL-028A authorizes `For each mutable` in opt-in Evolution for available owned scalar arrays and eligible exclusive borrowed scalar-array parameters. The contextual modifier preserves existing binders named `mutable`. The development contract uses explicit typed element places, a traversal access and one scoped element access per visit, with defined cleanup on ordinary flow, loop transfer, Return and fault. This serves `SYL-GRAM-002`, `SYL-COMP-002`, `SYL-MEM-002` and `SYL-EXEC-001`. Windows P64 native, P32 frontend and observer, and independent safety checks passed locally. Local evidence Permanent approval, candidate package replay and independent Windows host replay remain open. [Development specification](evolution/EVOLUTION-v0.0.2.md#mutable-scalar-array-traversal) · Decision · [Mission preflight](../docs/progress/MISSION-SANKRANTI.md#package-and-independent-host-preflight)

### Versioned expression extensions

SYL-029 adds source-local, version-pinned expression definitions with explicit activation to opt-in Evolution. The bounded frontend checks conflicts before expression parsing and lowers accepted phrases to ordinary calls. Windows P64 native, P32 semantic and independent safety checks passed. Permanent edition approval and package qualification remain open. Engineering evidence [Specification](evolution/EVOLUTION-v0.0.2.md#versioned-expression-extensions) · Decision

SYL-029A adds required and recoverable Int, Bool and owned Text input plus streamed Display operands to opt-in Evolution. Local Windows P64 and P32 semantic verification covers record consumption, strict UTF-8, runtime faults and ownership. Permanent edition and independent package qualification remain open. [Development specification](evolution/EVOLUTION-v0.0.2.md#console-statements) · Decision · Evidence

SYL-030 verifies option-gated Windows P64 signed scalar C calls and trusted COFF snapshots. The implemented adapter contract is bounded to opt-in Evolution and refuses P32. A separate Stage-1 Syle example demonstrates a bounded lexical computation. Decision · Verification · Bootstrap plan

### Capability-secured byte I/O

SYL-031 verifies private directional file claims in opt-in Evolution, scoped host grants, bounded byte reads and writes, and Bool assertions. Native Windows P64 and semantic P32 checks passed with independent audit and native accounting evidence. The Syle-authored scanner reads authorized source bytes in chunks and preserves spans across chunk boundaries. Genesis remains unchanged. Permanent edition and authority approval, candidate package replay and independent qualification remain open. Decision · [Development semantics](evolution/EVOLUTION-v0.0.2.md#capability-secured-file-io) · Verification

### Bounded bootstrap semantic analysis

SYL-033 adds a Syle-authored semantic analyzer for the auxiliary Bootstrap Genesis Arithmetic profile. It assigns earlier-binding IDs, checks P32 and P64 decimal ranges and emits a resolved tree tied to the captured single-source snapshot. Local verification compared Windows P64 and P32 semantic outputs with the production Rust frontend. Canonical IR lowering, native emission and broader frontend behavior remain future bootstrap work. Format · Evidence
