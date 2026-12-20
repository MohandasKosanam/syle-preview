# ADR-0001 — Syle project foundation

**Scope** — Project direction established in the founder's SYL-001 brief. The brief confirms the constraints below. The resulting documents and new proposals await founder review. This ADR grants no implementation authorization.

## Context

Syle aims to express computation through readable English, mathematics, conventional programming constructs and explicit foreign-language integration. A reader must be able to determine meaning through public, deterministic rules. A small founding implementation must be feasible on the founder's development machine while preserving a path to multiple targets, implementations and editions.

## Confirmed direction

- Use the name **Syle**, the `.syl` extension, project codename **Genesis** and initial target **v0.1.0**. The category is **Near-Human-Level Programming Language**. The motto is *Human Expression. Machine Precision.* **Universal Computing Communication Standard** expresses the founder's long-term ambition.
- Define Syle's own grammar, formal semantics, type system, IR and execution model. Multiple approved surfaces may express the same computation. Require explicit scopes, deterministic resolution and diagnostics for unresolved ambiguity. Core programs must compile and execute offline without AI. See SYL-LANG-002, SYL-LANG-003, SYL-AI-001 and SYL-GRAM-002.
- Implement the initial compiler in Rust. Require a backend-independent IR, use an established initial backend and evaluate Cranelift. Preserve integration paths for other backends and targets. See SYL-COMP-001 through SYL-COMP-003 and SYL-COMP-005.
- Require static type inference, optional type annotations, ownership-based safety with sound inference and optional explicit control, predictable effects and capability-based resource boundaries. Retain sequential, dependency-driven, reactive and event-driven execution as design obligations. See SYL-MEM-001, SYL-MEM-002, SYL-EXEC-001, SYL-EXEC-002 and SYL-SEC-001.
- Preserve explicit, optional foreign integration and a minimal core library. Pursue open specification, editions, conformance, independent implementations, self-hosting and open international standardization. Performance and compatibility claims require evidence. See the [full requirements register](../../REQUIREMENTS.md).
- Apply correctness, simplicity, performance, extensibility and long-term compatibility in that order. Keep required machinery proportionate to the problem and avoid unnecessary dependencies.

## Proposals reserved for later decisions

The working recommendations are a single-module sequential scalar release, evaluation of Cranelift against an alternative for the initial host, and source-linked diagnostics through normalization. See SYL-PROP-001, SYL-PROP-002 and SYL-PROP-003. Exact syntax, numeric behavior, parser algorithm, IR shape, ownership rules, runtime contracts, ABI, target triple, cache design and extension protocol remain open. The [decision docket](../../specification/OPEN-QUESTIONS.md) records alternatives and who must approve them.

## Consequences

The project can review the obligations and verification plan before committing to a grammar or toolchain. Scoped extensions and context-sensitive meaning complicate early parsing and cache invalidation. Safety at a native foreign boundary may require explicit trust or isolation. Supporting several targets requires a common account of effects and numeric behavior. These costs justify staging advanced features after a small, fully specified core.

Independent compilation, reproducible performance comparisons and eventual self-hosting will each require their own evidence. This decision creates a documentation baseline. Compiler capabilities, performance results and standardization milestones remain future work. A subsequent ADR must identify affected requirements, record the founder's decision on semantic changes and state which earlier decisions it supersedes.
