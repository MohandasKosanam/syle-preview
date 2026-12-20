# Glossary

Terms describe the design vocabulary. Inclusion here does not give a construct an approved syntax or indicate that it has been implemented.

- **Abstract syntax tree (AST).** A structured representation of a parsed program. A surface AST may retain distinctions that disappear when multiple forms acquire the same formal meaning.
- **Backend.** The part of a compiler that lowers IR to a target representation. Cranelift is the initial candidate to evaluate. LLVM is another possible integration. WebAssembly is a possible compilation target.
- **Borrow.** A permitted use of a value or resource without transferring ownership. The rules for duration, aliasing and mutation require approval.
- **Canonical meaning.** The formal computation shared by equivalent source expressions, including observable results, evaluation order and effects.
- **Capability.** Authority to perform a specified operation on a particular resource. A capability system defines how that authority is obtained, used and restricted.
- **Codename and release.** Genesis is Syle's project codename and first development stage. v0.1.0 is the initial release target. Evolution and Universal are the later development stages.
- **Conformance test.** A case that compares an implementation's observable behavior with the specification. It can require a rejection or diagnostic as well as a successful result.
- **Contextual resolution.** Determining a construct's meaning using formally available scope, names, types and other declared context.
- **Core grammar.** The stable common rules for constructing Syle programs. An edition identifies the applicable version of language rules.
- **Dependency-driven execution.** Work becomes eligible when its declared dependencies are satisfied. This describes program execution. A compiler may also use dependencies internally when building a program.
- **Determinism.** Given the same source and specified context, formal rules yield the same meaning or required rejection. Observable runtime results also depend on specified inputs and permitted effects.
- **Edition.** A versioned set of language rules under which a program is interpreted. An edition and a compiler release may evolve on different schedules.
- **Effect.** An observable interaction beyond producing a value, such as changing state or accessing a host resource.
- **Event-driven execution.** Events trigger handlers. Rules must define event ordering and the effect of conflicting state changes.
- **Foreign-function interface (FFI).** The contract for calls and data crossing between Syle and foreign code. An application binary interface (ABI) defines lower-level calling and representation conventions on a target.
- **Grammar extension.** An explicitly scoped, versioned contribution to permitted surface forms. Its activation, conflicts and mapping to core meaning need specification.
- **Intermediate representation (IR).** The compiler's internal representation of computations between analysis and target lowering. Syle requires a backend-independent IR.
- **Language adapter.** A component that connects Syle's specified foreign boundary to a particular language or toolchain.
- **Ownership.** Rules governing responsibility for the lifetime and release of a value or resource. Some uses may transfer ownership and others may borrow.
- **Reactive execution.** Changes to inputs or dependencies cause affected computations to update under defined propagation and ordering rules.
- **Runtime.** Services used while a compiled program executes, such as startup or approved resource operations.
- **Scope.** The region or declared context in which a name or grammar rule applies. A module boundary governs what is visible across source units.
- **Self-hosting.** The ability to build a Syle compiler written in Syle, starting from a documented bootstrap compiler.
- **Sequential execution.** Execution whose observable operations follow the language's specified evaluation and statement order.
- **Source span.** A location range in the original source that can connect a diagnostic to the expression that caused it.
- **Static type inference.** Deriving types before execution from formal constraints. Explicit annotations may supply or confirm information.
- **Surface syntax.** The words, symbols and structural boundaries a programmer writes. Equivalence between forms requires a rule connecting them to the same meaning.
- **Trusted and unsafe operations.** A trusted component is relied upon to uphold a guarantee. An unsafe operation requires an obligation the safe language cannot itself check.

The [status register](specification/STATUS.md) defines the lifecycle terms confirmed, proposed, unresolved, deferred, implemented and verified.
