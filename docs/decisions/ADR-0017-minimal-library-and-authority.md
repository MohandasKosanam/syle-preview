# ADR-0017 · Minimal library candidate and authority boundary

**Decision scope** — The founder's SYL-020 brief authorizes optional source modules as a development candidate. This applies SYL-STD-002, SYL-SEC-001, SYL-MEM-002, SYL-EXEC-001, SYL-COMP-002 and SYL-AI-001 within existing Evolution semantics. Genesis remains frozen and the default edition. Promotion to a supported public API requires a founder decision on compatibility, distribution and scope. [Requirements](../../REQUIREMENTS.md) · [Edition and compatibility questions](../../specification/OPEN-QUESTIONS.md#q-10)

## Library form and composition

Use ordinary `.syl` sources for the 22 functions in `math`, `arrays` and `text`. Stamp the canonical sources `0.0.1-candidate` and stage the same version and source bytes beneath the demo entry sources. Projects may pin a local copy and use the existing explicit downward import rule. Preserve lexical module visibility, type checking, runtime access modes and the production IR/native pipeline. The version stamp is distribution metadata. This choice avoids implicit dependencies, compiler-provided library names and a separate runtime ABI. [API contracts](../library/API.md) · Module decision

## Arithmetic and resources

Use existing checked target-width Int operations and their fault ordering. Euclidean remainder followed by magnitude gives a nonnegative `gcd`. `lcm` checks for zero first, divides before multiplying and returns a nonnegative magnitude. An unrepresentable magnitude uses R001. Normalize the two `clamp` bounds as inclusive endpoints. Sum arrays in ascending order, checking each projection and intermediate addition as it executes. In-place mutations use scoped exclusive loans and return the retained length. Text composition uses at most two existing `concat` operations on shared Text and returns a new owner. These contracts reuse R005, R006 and R008 where applicable and existing controlled cleanup. [Evolution development rules](../../specification/evolution/EVOLUTION-v0.0.2.md#optional-source-library-candidate)

## Authority decision

Review reachable operations starting from each candidate export and following resolved calls through all helper bodies. Restrict candidate math and collection implementations to scalar work, borrowed access and the two documented array mutations. Text queries borrow their inputs and `join3` may allocate and transfer its result. Controlled failure and cleanup retain the existing runtime behavior. Compilation may read authorized local sources and use the trusted native toolchain under its own documented boundary. Future typed effects and explicit grants require a separate proposal and approval. [Authority inventory and audit](../library/AUTHORITY.md)

## Qualifications and deferred decisions

Record observed local behavior separately from independent-host results. Candidate evidence supports ordinary source composition and the operations exercised. Decisions on public API promotion, distribution licensing, release packaging, general resource permissions and wider interoperability remain separate. SYL-020 report · Conformance results · Engineering record · [Second-host qualification](../library/QUALIFICATION.md)
