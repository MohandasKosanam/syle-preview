# Conceptual compiler architecture

Syle owns the meaning of a program. The Rust compiler will translate approved `.syl` constructs to a backend-independent intermediate representation (IR) and use an established backend for initial native code generation. The diagram assigns responsibilities. It does not prescribe Rust modules, the number of passes, a parser algorithm or an ABI. For the Genesis proof, the [frozen specification](specification/genesis/GENESIS-v0.0.1.md) defines the stages, semantic contracts and ownership boundaries. The [backend evaluation](specification/genesis/BACKEND-EVALUATION.md) records the evaluation preceding adoption in [ADR-0004](docs/decisions/ADR-0004-production-compiler.md).

~~~mermaid
flowchart TD
    S[".syl source and declared edition"] --> L["Source text, spans and lexical analysis"]
    G["Core grammar and declared scope"] --> R["Resolve active grammar"]
    X["Future scoped grammar extensions"] -.-> R
    L --> P["Parse surface structures"]
    R --> P
    P --> A["Surface syntax with source locations"]
    A --> T["Name resolution, static typing and meaning"]
    C["Declared module context"] --> T
    T --> O["Ownership, effects and authority checks"]
    O --> I["Canonical, backend-independent IR"]
    I --> V["Validate IR and apply justified optimizations"]
    V --> B["Backend integration"]
    B --> N["Target artifact"]
    N --> H["Required runtime services"]
    F["Future explicit foreign adapter"] -.-> O
    F -.-> H
    P -.-> D["Diagnostics with source evidence"]
    T -.-> D
    O -.-> D
    V -.-> D
~~~

## From source to meaning

1. **Source representation and lexical analysis.** Retain each source unit and enough location information to identify the original words or symbols. Lexical analysis recognizes the tokens and boundaries admitted by an approved surface. Encoding, normalization of mathematical symbols, line endings, paragraph breaks, indentation and block delimiters need explicit rules. The first edition can admit a limited repertoire. See [Q-01](specification/OPEN-QUESTIONS.md#q-01).
2. **Grammar resolution.** Determine the core rules and any extensions explicitly in scope for that source. A project-wide view supplies declared module relationships. An unrelated file must not gain influence through discovery order. Check active extensions for rule conflicts. How early conflicts can be detected, and which overlaps can be disambiguated at a use site, remain open. See [Q-02](specification/OPEN-QUESTIONS.md#q-02).
3. **Parsing and abstract syntax.** Recognize permitted sentence, expression and grouping forms. Retain the source form where it explains an error. If two structural readings survive parsing, later formal checks may distinguish them. A single tree, a bounded set of candidates or a narrower grammar are implementation alternatives. SYL-PROP-003 proposes keeping locations through normalization.
4. **Semantic analysis and type checking.** Resolve names within declared scopes, check operator and construct rules, infer static types and check explicit annotations. Map equivalent surfaces to the same canonical operation only when the approved rules justify that mapping. Zero valid meanings yields a diagnostic. More than one distinct valid meaning yields an ambiguity diagnostic. Candidate order, file traversal order and model output cannot settle a tie. Genesis uses signed target integers and checked arithmetic. Broader numeric and inference rules remain [open](specification/OPEN-QUESTIONS.md#q-03).
5. **Ownership and effects.** Check that uses, lifetimes, transfers and borrows satisfy the approved safety model. Infer them where sound and unambiguous. Preserve a path for explicit control. Validate declared resource boundaries for operations that need them. Record operations requiring trusted code or runtime enforcement. The proposed scalar-only subset can omit user-visible allocation and borrowing while still specifying the lifetime and use of every value it accepts. See [Q-04](specification/OPEN-QUESTIONS.md#q-04) and [Q-06](specification/OPEN-QUESTIONS.md#q-06).

For example, suppose the founder approves both a sentence form and a symbolic form for adding two integers. Both would need the same operand types, evaluation order and overflow behavior before they could lower to one typed addition operation. The backend must preserve that behavior even when its native arithmetic differs. This example specifies neither spelling nor overflow policy.

## From checked meaning to execution

The permanent founder directive governs architecture changes and milestone limits. Keep compilation and execution deterministic and offline with no mandatory AI. Use measured evidence for compiler and runtime performance decisions. Preserve a path to native compilation, optional ecosystem integrations, independent implementations and full-language self-hosting. [Permanent founder directive](REQUIREMENTS.md#permanent-founder-directive)

- **Intermediate representation.** Express typed computations, control flow and observable effects independently of the target. Document the validity conditions for each operation. Keep target details such as registers and calling conventions at the boundary. IR layout, control-flow form and serialization remain open. A stable source-language core does not require a stable on-disk compiler IR.
- **Optimization.** Begin with the transformations needed for correct lowering. Any optional optimization must preserve the approved observable result, effects and error behavior. Check unoptimized and optimized paths against the same cases. Add passes when measurement or target correctness warrants them.
- **Backend integration.** Lower supported IR operations to one selected established backend and produce a runnable artifact for an approved host target. Record unsupported operations and host tool requirements during evaluation. LLVM is another possible backend. WebAssembly is a possible output target. The architecture must allow both without requiring either for Genesis. See SYL-COMP-002, SYL-COMP-003 and SYL-COMP-005.
- **Runtime services.** Expose only services the approved subset requires. Value representation, entry and exit, error propagation and any host calls need explicit contracts. Memory management and resource permissions extend into runtime checks where static analysis cannot establish a property. Sequential execution comes first. Dependency-driven, reactive and event-driven execution require agreed scheduling, mutation and side-effect rules before implementation. See [Q-09](specification/OPEN-QUESTIONS.md#q-09).
- **Diagnostics.** All stages may diagnose an error. Distinguish malformed input, unavailable names, type or ownership errors, ambiguity, conflicting extensions, denied resources and backend failures as applicable. Identify the source location and the rule or competing meanings when known. Source spans are proposed. The [Genesis lexical specification](specification/genesis/LEXICAL-SPECIFICATION.md) fixes the initial codes and byte spans.

## Foreign code and extension interfaces

Future foreign modules, embedded foreign code and external libraries enter through explicit language-specific adapters and a standardized foreign-function interface (FFI). Specify data layout and conversion, ownership, error propagation, resource grants and trust before crossing the boundary. An adapter may invoke an external compiler or interpreter. Its absence must leave core-only programs usable. A native library executing inside the process needs an explicit trust decision. An adapter declaration alone cannot enforce containment. See [Q-06](specification/OPEN-QUESTIONS.md#q-06) and [Q-11](specification/OPEN-QUESTIONS.md#q-11).

Grammar extensions contribute scoped rules. Foreign adapters connect toolchains and execution environments. A future AI extension must have a standardized optional interface and cannot participate in defining the core meaning of a program. These boundaries express distinct responsibilities. The proposal introduces no universal plugin host or mandatory service.

## Compilation strategy and measurement

A straightforward full build is the proposed reference for checking later build modes. Fuse work into a single pass where the required inputs are available. Forward references, type constraints or module dependencies may require another pass. For incremental and parallel builds, account for the source, imports, edition, extension versions, target options and relevant compiler inputs before reusing a result. Changes to a dependency must invalidate affected work. Compare meanings, diagnostics and artifacts as appropriate against a clean build. See [Q-08](specification/OPEN-QUESTIONS.md#q-08).

Instrument parsing, semantic analysis and code generation independently from end-to-end compilation. Bound caches on the founder's machine and measure their disk and memory cost alongside time saved. Specific cache keys, parallelism levels, pass structure and performance budgets await evidence. See SYL-COMP-004, SYL-COMP-006 and [Q-07](specification/OPEN-QUESTIONS.md#q-07).

The founder's development budget is a Ryzen 7 7435HS, 24 GB RAM, a 512 GB NVMe SSD with roughly 180 GB available at planning time, and an RTX 4050 with 6 GB VRAM. Evaluate a clean build and an edit on this machine before setting desktop resource budgets. Account for the backend toolchain, build artifacts and cache together. The proposed scalar compiler has no need for GPU computation.

## Evolution scalars and structured control flow

One edition-selected scanner and deterministic parser feed shared binding resolution, static checking, typed IR validation and native lowering. Explicit updates carry a stable binding ID. Each write defines the current value only after evaluating the RHS. Statement-level branches and loop back edges merge outer values through Cranelift frontend variables; the Syle IR retains structured control flow and lexical identities. Lazy Boolean operators reuse typed branches and joins. Source associations remain separate from the canonical instructions. [Development specification](specification/evolution/EVOLUTION-v0.0.2.md)

Ownership checks operate on body-local identities before lowering. Future permissions can use those identities too. ADR-0007 specifies region entry, exit and the availability of bindings. Foreign modules will need explicit ABI, ownership and resource contracts. One controlled English vocabulary keeps these rules independent of surface spelling.

## Evolution ownership

ADR-0010 extends the typed IR with owned creation, transfer and temporary Display inspection. The validator checks availability across control flow. Native scope exits and fault propagation discharge the resulting cleanup obligations. The single-threaded Windows adapter keeps the ownership records with their allocations. Its private representation stays outside language semantics.

## Evolution local module composition

The driver supplies an entry source and bounded local loader. The frontend builds a depth-first graph from explicit imports, assigns module and source identities, and gathers all signatures before resolving bodies. Each unit keeps its own aliases and nominal record types. Qualified calls resolve to a direct dependency's exported function and use the same ownership checks as local calls. [Module rules](specification/evolution/EVOLUTION-v0.0.2.md#offline-local-modules)

The portable IR carries source-relative origins, resolved import edges and declaration ownership. Its validator checks graph integrity, declaration ranges, call visibility, nominal type boundaries and the existing per-body ownership invariants. The Windows driver enforces physical import containment. The Cranelift backend emits one native image from the whole graph, with internal function symbols keyed by resolved identities. Public record interfaces, separate compilation and a stable public ABI require future decisions. ADR-0016
