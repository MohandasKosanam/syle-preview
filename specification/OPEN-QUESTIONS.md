# Open design questions

Each entry is open. Recommendations are inputs for founder review. A change to fundamental language semantics requires founder approval. An engineering experiment requires authorization for the task in which it runs.

<a id="q-01"></a>
## Q-01 · What is the smallest useful Genesis program?

**Problem.** Readable English, formulas, conventional constructs and three kinds of grouping can yield a much larger first grammar than one compiler can fully specify. Character encoding, token boundaries, punctuation and the treatment of newlines are observable choices. A native program also needs an agreed way to report its result. A process exit status may represent fewer values than a Syle scalar.

**Alternatives and trade-offs.** A line-based, single-module subset gives each statement a visible boundary. Paragraph and nested block forms can improve readability for larger programs but introduce questions about continuation, indentation and nesting. An exit status is simple for bounded fixtures. A host-callable entry point preserves wider scalar results and needs an ABI. Standard output adds formatting and resource authority.

**Recommendation.** Review the [acceptance program](../ROADMAP.md#genesis-v010) alongside positive and negative examples before selecting spellings. Specify a source encoding, identifier and symbol policy, line handling and a result interface whose range covers the approved examples. Defer broader grouping until its boundaries can be stated precisely.

**Approval.** Founder approval required for scope, syntax and observable result semantics. Affects SYL-LANG-001, SYL-LANG-003, SYL-LANG-004 and SYL-PROP-002.

<a id="q-02"></a>
## Q-02 · When do two readings conflict?

**Problem.** A sentence may admit several structural readings even when type or scope rules leave only one valid meaning. Two active grammar extensions may also overlap. Searching arbitrary project text or resolving by import order would make unrelated edits significant.

**Alternatives and trade-offs.** A narrowly restricted grammar can reject overlapping rules at activation time, which makes conflicts predictable but limits extensions. A parser can preserve candidate readings and use explicitly specified type and scope checks at the use site, which admits useful forms but can multiply work. Explicit qualification can let a programmer resolve a tie, at the cost of extra syntax.

**Recommendation.** Specify a bounded grammar-extension model and a test for conflicts. Define the unit of comparison for canonical meanings. Document which conflicts invalidate an import and which can be decided at use sites. Require a diagnostic when multiple meanings survive. Test equal candidates, distinct candidates and edits outside the declared scope.

**Approval.** Founder approval required for resolution, conflict and visibility rules. Parser choice can follow those rules and measurements. Affects SYL-GRAM-001 through SYL-GRAM-004 and SYL-PROP-003.

<a id="q-03"></a>
## Q-03 · Which scalar and inference rules are portable?

**Problem.** Integer width, overflow, conversions, literal defaults and operand evaluation order affect results. Sparse annotations can leave several consistent types. A backend's defaults could give different answers on different targets.

**Alternatives and trade-offs.** Fixed-width checked arithmetic makes boundary behavior testable but adds checks. Defined wrapping has a different meaning at the boundary. Arbitrary precision avoids fixed-width overflow at a variable resource cost. For underconstrained types, a specified default reduces annotations while a diagnostic exposes the choice.

**Recommendation.** Evaluate one specified integer width with checked arithmetic, a boolean type and a small explicit set of conversions. Compare the candidate rules against boundary examples. Require either a documented unique default or a request for an annotation. Decide evaluation order for every accepted construct.

**Approval.** Founder approval required before these choices become semantic rules. Affects SYL-LANG-002, SYL-MEM-001, SYL-EXEC-001 and SYL-COMP-002.

<a id="q-04"></a>
## Q-04 · Where can ownership and borrowing be inferred safely?

**Problem.** Convenient implicit moves, copies and borrows can have different consequences for later uses and resource cleanup. Scalar-only programs cannot establish that a general borrowing design is sound.

**Alternatives and trade-offs.** A restricted value subset keeps the first safety argument small. Explicit transfer and borrow markers make resource-bearing code easier to analyze but add ceremony. Broader inference needs approved aliasing, escape, mutation and destruction rules, plus a way to resolve uncertainty.

**Recommendation.** Document value lifetimes for the scalar subset. Before admitting owned resources, specify invariants, release on all supported exits, when inference is unique, when explicit control is available and which uses must be rejected. Review safe and unsafe examples independently of the Rust implementation.

**Approval.** Founder approval required for language-visible memory semantics. Affects SYL-MEM-002, SYL-SEC-002 and SYL-PROP-002.

<a id="q-05"></a>
## Q-05 · Which backend and IR boundary fit the first target?

**Problem.** The initial integration must run on an approved host and preserve Syle's numeric, control-flow and error semantics. Host linker requirements, installation size and code-generation cost have not been established.

**Alternatives and trade-offs.** Evaluate Cranelift first. LLVM provides an alternative established backend to assess against the same fixtures. A thin Syle IR limits initial work but can accidentally expose backend semantics. A richer IR can isolate targets at a higher implementation and validation cost. WebAssembly is a potential later output target.

**Recommendation.** Specify only the IR operations the approved subset needs. Compare lowering correctness, host artifact creation and execution, toolchain requirements, build footprint and cold code-generation time. Record missing evidence and choose a backend in a separate ADR. No candidate has been tested in SYL-001.

**Approval.** Founder review required for backend adoption and initial supported host. Internal IR details can be selected in authorized engineering work if they preserve the approved semantics. Affects SYL-COMP-001, SYL-COMP-002, SYL-COMP-003, SYL-COMP-005 and SYL-PROP-001.

<a id="q-06"></a>
## Q-06 · Who grants authority to a running program?

**Problem.** File, network, process and output access have different effects. The specification must identify who grants authority, which operations require it, how denial is reported and what the runtime actually enforces.

**Alternatives and trade-offs.** A scalar computation with a narrowly defined result boundary minimizes ambient authority. A host-provided capability interface allows explicit grants and denial but needs a contract. OS or process isolation can enforce a stronger boundary with more platform-specific machinery.

**Recommendation.** Inventory every observable host interaction in the first release, including how the result is returned. Keep general resource access deferred until grant, denial, propagation and enforcement are specified. Define the threat model before making any containment claim.

**Approval.** Founder approval required for the authority model and observable errors. Affects SYL-SEC-001, SYL-EXEC-001 and SYL-STD-002.

<a id="q-07"></a>
## Q-07 · What evidence would establish a performance advantage?

**Problem.** Very fast startup, low memory and efficient native execution lack thresholds. CPython's source-to-bytecode work and Syle's proposed source-to-native work have different endpoints. Runtime speed cannot answer a question about compiler throughput.

**Alternatives and trade-offs.** Compare matched front-end tasks with equivalent inputs and outputs when instrumentation permits. End-to-end timings are useful for user experience but combine different stages. Fixed budgets enable regression gates but can mislead before representative workloads exist.

**Recommendation.** Establish baselines on the founder's machine with small, medium and error-producing fixtures. Define cold compiler and cache state, the incremental edit, startup boundaries, repetitions, spread and memory units. Record tool versions and optimization settings. For CPython, perform a matched comparison only when equivalence can be demonstrated. Otherwise publish the distinct endpoints and leave the superiority question open.

**Approval.** Measurement design is engineering work. Founder approval is needed for binding release budgets or a change to performance goals. Affects SYL-PERF-001, SYL-PERF-002, SYL-PERF-003 and SYL-COMP-004.

<a id="q-08"></a>
## Q-08 · When is a single pass or cached result sound?

**Problem.** Forward references, imported grammar and type-dependent meaning can require information unavailable during a first scan. Stale caches or unordered parallel diagnostics can make build history affect the result.

**Alternatives and trade-offs.** Full builds are simple to validate. Stage fusion saves intermediate work where inputs are known. Dependency-tracked incremental builds and parallel work can reduce latency at the cost of invalidation logic, memory and disk space.

**Recommendation.** Start with a full-build reference. Identify stages whose inputs are known before fusing them. Compare clean and incremental results under source, scope, edition, grammar-version and target changes. Set parallelism and cache bounds from measurements on the development machine.

**Approval.** Engineering choice within an authorized task. Founder approval required if a strategy would change visibility, diagnostic guarantees or observable semantics. Affects SYL-COMP-004, SYL-COMP-006 and SYL-GRAM-003.

<a id="q-09"></a>
## Q-09 · Which execution orders and effects are observable?

**Problem.** Dependency-driven updates and simultaneous events can read or modify shared state in different orders. Cycles, reentrancy and errors during an update need defined outcomes.

**Alternatives and trade-offs.** Sequential ordering is a tractable reference. A deterministic event queue needs tie and reentrancy rules. Reactive dependency propagation can avoid redundant work but needs a cycle policy and rules for when effects become visible.

**Recommendation.** Specify sequential evaluation first. For each later model, write small traces covering simultaneous inputs, cycles, mutation, effects, failures and their interaction with ownership. Approve the permitted outcomes before implementing the scheduler.

**Approval.** Founder approval required for all observable ordering, state and effect rules. Affects SYL-EXEC-001, SYL-EXEC-002 and SYL-MEM-002.

<a id="q-10"></a>
## Q-10 · How will independent implementations agree across editions?

**Problem.** Grammar extensions, localized vocabulary and optional modules can drift independently of the stable core. A compiler release number alone cannot identify the meaning of every project.

**Alternatives and trade-offs.** An explicit project edition and pinned extension versions improve reproducibility but require migration decisions. Implicit defaults shorten a small program but can change meaning after a tool update. Portable behavioral conformance cases allow different compiler internals but require explicit expected outcomes.

**Recommendation.** Keep canonical operations independent of English spelling and vendor or hardware choices. Propose edition selection and migration rules, define a minimal core library and test old programs under declared versions. Publish portable conformance cases. Leave the standards venue, licensing terms and governance process for explicit decisions.

**Approval.** Founder approval required for editions, compatibility promises, language surfaces, library boundaries and governance. Affects SYL-LANG-005, SYL-STD-001 through SYL-STD-006 and SYL-GRAM-004.

<a id="q-11"></a>
## Q-11 · What can cross a foreign boundary safely?

**Problem.** A foreign component may retain a pointer, throw across a call boundary or access a resource outside Syle's authority model. Embedding source also raises questions about how a compiler or interpreter is selected and invoked.

**Alternatives and trade-offs.** A narrow in-process ABI can reduce call overhead but relies on a trusted library honoring its contract. Copying plain data through an isolated process can reduce shared-memory risks but adds conversion and execution cost. Each language-specific adapter introduces another toolchain and failure model.

**Recommendation.** Begin the later interop design with a small set of representable values. Specify lifetime, ownership transfer, data layout, failures and capabilities before permitting calls. Distinguish trusted native code from enforceably isolated execution. Require explicit declaration of an embedded language and report a missing tool only to programs that request it.

**Approval.** Founder approval required for trust, failure and language-visible FFI semantics. Adapter implementation follows the approved contract. Affects SYL-INTEROP-001, SYL-INTEROP-002, SYL-SEC-001, SYL-SEC-002 and SYL-MEM-002.
