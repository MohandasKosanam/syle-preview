# ADR-0006 · Strategic language evolution

## A · Founder direction

English is the sole natural-language grammar. Mathematical, conventional and hybrid notation share one deterministic semantic core. This supersedes the multilingual executable portion of SYL-LANG-005 and earlier planning records. International text, future Unicode string data, translations and localized tools remain compatible. Grammar admission requires a bounded production, types, evaluation rule, stable diagnostics and an independently checkable benefit. Ambiguous or undefined quantities are errors. Future explicitly scoped extensions must preserve core meaning and resolve conflicts by specified rules or reject them.

Prioritize production language development. Preserve versioned open specifications, conformance, independent implementations, common IR, hardware independence, ownership safety as a design obligation, and eventual self-hosting. Longevity is an ambition. Bound complexity per increment.

## B · Scoped development conventions

[Edition specification](../../specification/evolution/EVOLUTION-v0.0.2.md). Default Genesis stays frozen. Opt-in Evolution reserves a small vocabulary, admits explicit scalar updates and normalizes one spelling per useful operation. Reuse typed conditional control flow for short circuiting. Preserve source byte ranges outside canonical instruction equality. Separate binding identities and update events let a later edition enforce declaration permissions before lowering.

A discount applied to a running total needs an update; a second declaration would conceal accidental duplicates. Integer remainder and ordered comparisons enable ordinary bounded calculations. Reject more synonyms, implicit assignment, guessing references, separate surface compilers, multilingual parser layers, new dependencies and an optimization framework. Each adds behavior or maintenance without a current acceptance requirement.

## C · Proposals and sequencing

Immutable defaults and explicit mutable declarations require edition migration. Optional types, typed Result, generics, structs and composition can extend the type model. Ownership and lifetime inference require alias and control-flow analysis before references. Structured concurrency needs resource and effect rules; contracts need specified failure behavior. No such facilities are implemented here. A formatter can re-lex original source alongside spans to preserve spellings, future comments, effects and identities. A lossless tooling tree can follow a concrete need.

Proposed foreign integration sequence is C ABI, Rust wrappers, C++ wrappers, Python bridges, WebAssembly, JavaScript/TypeScript, then demand-led adapters. Explicit module, ownership, trust and resource boundaries will contain external toolchains. Auditable business rules, algorithms, CLI automation, education and AI-generated human-reviewed code are adoption hypotheses. Specific adapters, packaging and formatter styles remain proposals. Defer major optimization, alternate linkers, incremental compilation, additional backends, distribution and independent-host qualification.
