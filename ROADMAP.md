# Roadmap

Genesis, Evolution and Universal are the founder's stages. FD-004-01 establishes the five Genesis release assignments. Detailed exit criteria remain proposed. An exit criterion describes evidence to collect. Current compiler evidence is tracked in the [status register](specification/STATUS.md). Mission Sankranti records a separate engineering target.

## Genesis foundation

**Deliverable.** A working language foundation begins with a reviewable definition of its obligations. SYL-001 supplies that baseline. Before authorizing implementation, the founder can review the requirements, the proposed subset, the choices requiring approval and the verification plan.

**Exit gate.** Deliver all ten foundation documents. Give each requirement a stable ID, phase, status and verification method. Track each significant unresolved decision with alternatives, a recommendation and an approval owner. Record the founder's review before advancing to the next task.

## Genesis releases

- **v0.0.1 · Compiler proof.** One offline native pipeline must admit paragraph and multiline programs, explicit and implicit bindings, explicit reads and target-dependent integers. Compare the frozen [acceptance programs](specification/genesis/GENESIS-v0.0.1.md) by typed meaning, fault order and output bytes. Use the [case ledger](tests/specification/GENESIS-CONFORMANCE-BASELINE.md) for target-specific gates.
- **v0.0.2 · Core programming constructs.** Add core variables, types, arithmetic/logic, conditions and loops under approved mutation and scope rules. Exercise zero, one and multiple iterations.
- **v0.0.3 · Expanded human-level expressions.** Extend formal English and mathematical surfaces. Demonstrate equal typed meanings and deterministic rejection where meaning is unresolved.
- **v0.0.4 · Program composition.** Integrate functions, basic collections, modules and essential services. Verify visibility, bounds, ownership and failure paths for a two-module example.

<a id="genesis-v010"></a>
## Genesis v0.1.0 · Initial usable product

Publish a small, documented, tested and offline-capable language incorporating the preceding milestones. Demonstrate a clean build and run of a multi-module program with a function, collection and loop. Publish conformance results, supported targets, limits and separate performance baselines. These gates extend beyond the scalar compiler proof. See the [release decision](docs/decisions/ADR-0002-genesis-founder-decisions.md).

## Evolution

**Deliverable.** Expand the working core in reviewable increments. Plan for all three source structures, versioned and explicitly scoped grammar extensions, modules, an ownership and borrowing model for resource-bearing values, and explicit interoperability. Add compilation strategies and targets where measured benefits support them. Establish edition and extension-version rules before distributing extensions. Advanced execution models have separate semantic approval gates.

**Proposed exit criteria**

1. Publish and pass scope and conflict cases for line, paragraph and block structures, modules and at least two coexisting grammar extensions. Include an intentional conflict and demonstrate that unrelated scope edits preserve the original meaning.
2. Demonstrate inferred and explicit ownership and borrowing on a resource-bearing type. Pass both safe-use and rejected lifetime or aliasing cases. Exercise grant and denial for each exposed resource class.
3. Demonstrate external library calls, a foreign module and explicit embedding with specified trust and failure behavior. Exercise an external compiler and an interpreter as optional dependencies. Run the core corpus with both absent.
4. Compare sequential full builds with cached, incremental and parallel results over a fixed edit sequence, including imported grammar changes. Record performance and memory by stage. Run a documented equivalent-work CPython investigation, publishing its comparability limits and any inconclusive result.
5. Run a portable corpus on a second target and an older-edition corpus under its declared rules. Publish initial standardized compatibility cases and optional-module contracts. For each advanced execution model admitted to this stage, approve ordering and effects first, then pass replayable event, dependency and conflict cases. Track the remainder explicitly as deferred.

## Universal

**Deliverable.** Self-hosting, a mature ecosystem with standardized optional modules, independent implementations and an open path to international standardization. Pursue translated documentation, localized tooling, international text data and portable semantics across vendors and hardware.

**Proposed exit criteria**

1. Bootstrap a Syle-written compiler from a documented seed. Use the resulting compiler to rebuild itself and pass the same public compatibility corpus at both stages.
2. Obtain conformance results from at least one independently implemented compiler. Show cross-target results and edition compatibility using the public specification and suite.
3. Demonstrate approved controlled English, mathematical and conventional forms against the shared semantic cases. Publish versioning, lifecycle and conformance rules for optional modules and extensions, with an independently usable example.
4. Account for every deferred mandatory capability in the [requirements](REQUIREMENTS.md) with approved semantics and verification evidence or a founder-recorded disposition. Publish a governance and change process, evidence from independent implementers and a route to an appropriate standards body. Formal recognition and worldwide adoption depend on external decisions.

SYL-030 introduced a Syle-authored decimal-run counter over validated Text. SYL-031 adds capability-secured byte I/O and a Syle-authored lexical subset scanner that preserves byte spans across chunk boundaries. SYL-032 links a Syle-authored scanner and bounded parser through a versioned token tape and emits normalized trees for the Genesis arithmetic subset. SYL-033 adds protected single-source snapshots, Syle-authored deterministic name resolution and P32/P64 literal-range checks for that subset. The versioned resolved output carries the exact source bytes, ordered binding IDs and normalized integer values. Bootstrap plan · Capability matrix · SYL-033 verification

SYL-034 lowers the resolved arithmetic profile to canonical typed IR in Syle. The founder approved the scoped Windows x64 P64 path through the existing backend and trusted linker. Local native acceptance ran ten focused programs through the full path and emitted and ran 64 seeded programs from verified Syle IR. P32 covers IR validation and semantic observation. The proposed Track A path to self-compilation starts with immutable project intake and compiler-scale storage, then brings the compiler's own Evolution sources through parsing, type and ownership analysis, canonical IR and approved native emission. Two successive self-rebuilds and independent replay establish bootstrap reproduction. Complete language coverage includes advanced controlled English, mathematics and scoped grammar extensions. January 10, 2027 and the Sankranti fallback remain aspirational. Boundary decision · SYL-034 verification · Critical path

The Genesis proof language profile is frozen. The engineering report records the backend recommendation awaiting founder review.

SYL-035 advances self-compilation with four Syle-authored Evolution stages for typed scalar functions, bindings, calls, checked arithmetic, comparisons and lazy expressions. The approved source-free SYEI path executed the original scanner's `isDigit` and `isWordStart` helpers with a root witness on Windows P64. The complete scanner exceeds the scalar profile's 2,048-byte cap. SYL-035 evidence · Authorized emission

SYL-036 uses segmented storage and a version 2 interchange to process the original 8,347-byte scanner through all four Syle stages. The decoded IR matches production operations and origins at P32 and P64. Under ADR-0035, the Windows x64 P64 scanner emitted from that source-free IR matched a separate Stage-0 build in 85 paired native cases and served as the scanner in the historical arithmetic bootstrap. The original parser, analyzer and lowerer require further intake and construct coverage before the successor builds and independent-host replay. SYL-036 evidence · Source capability inventory · Emission decision

SYL-037 extends the auxiliary Syle-authored compiler pipeline to capture 36,855 source bytes and scan 4,096 token rows under wire version 3. The original scanner and its full-capacity padded fixture lower to matching P32 and P64 typed operations and origins. The original parser, analyzer and lowerer now reach the second record declaration in the bootstrap parser. Multiple nominal records and their typed uses are the first shared dependency of the three rebuilds. Version 3 is used for development and observation. Native scanner emission continues under the approved v2 boundary. SYL-037 evidence · Component dependencies

SYL-038 closed the measured dependencies of the unchanged original parser, analyzer and lowerer. The Syle-authored pipeline produced independently validated P32 and P64 IR. ADR-0037 enabled the three exact Windows P64 rebuilds. All four original compiler components ran together natively and matched the production arithmetic reference. At that checkpoint, successor generations still needed wider intake and module coverage. Full Evolution parity and independent-host qualification retain separate gates. SYL-038 evidence · Approved native authority

SYL-039 rebuilt all four current compiler projects through G0 → G1 → G2 → G3 on Windows x64 P64. Rust seeded G0. Each preceding generation supplied the Syle frontend for the next four native images. G3 then processed the same sources again. All four generations produced identical IR bytes for each project at each target width. The scope remains the frozen compiler profile. Keep extending deterministic computational explanations, reusable English expressions, mathematical notation and general-purpose data structures alongside bootstrap work. Every approved production feature still needs self-hosted parity. Current evidence · Parity inventory · Approved emission scope

SYL-040 adds approved English arithmetic and comparisons, typed Compute snapshots and read-only indexed Int traversal to the Syle-authored toolchain. The four fresh Windows P64 components processed their own sources at both semantic widths. The three approved Windows applications matched fresh production references. The bounded ADR-0039 scope covers one compiler generation and the three applications. The next dependency groups in the parity inventory cover scalar collection operations, mathematical expression regions, runtime Text and typed alternatives. SYL-040 evidence · Candidate manifest

SYL-041 extends the Syle-authored compiler to Count and checked Sum over named read-only Int arrays, including filtered, nested and contextual expressions. The complete composition sources and the practical application cases replay at both semantic widths. One exact Windows P64 generation and all three approved applications passed native acceptance under ADR-0040. Keep scope-bounded vocabulary parity and collection ownership on the next implementation dependency path. Composition evidence · Candidate manifest

SYL-042 verifies move-only `Array<Int>` and filtered Int `Collect` at P32 and P64. The four fresh Windows P64 compiler tools processed their complete sources at both semantic widths. Five approved application executables matched fresh production references and independent review passed for all nine executables under ADR-0041 Section A. Bool arrays, typed alternatives, generics, owned Text and vocabulary activation remain on the parity path. Ownership evidence · Native acceptance decision

SYL-043 passed local Windows x64 P64 acceptance under ADR-0042 Section A and ADR-0043. The integrated v13 generation reproduced its four complete compiler projects at P32 and P64 semantic widths and both exact reports before native emission. Both reports matched fresh production references. Independent review verified all six integrated executables, directional grants, malformed-artifact rejection and the 2 MiB source-unit and 8 MiB project capacity replays. Broader semantic coverage includes scalar `Option` and `Result`, bounded Int/Bool generics, owned Text and nine ordinary Text intrinsics. Owned tagged Text, typed Text input, successive integrated rebuilds, full language parity and independent qualification remain open. Current evidence · Integrated acceptance decision

SYL-044 integrates legacy and typed input, owned tagged Text and scoped-vocabulary composition in the Syle-authored v14 pipeline. The complete compiler sources, paired applications and 64 fixed-seed programs have both-width semantic evidence. The four updated P64 images reproduced their canonical bytes in the observer. ADR-0044 verified one Windows P64 generation and both intake applications. The native seed reproduces the four next-generation typed inputs for both target widths. Additional generations require separate authorization. The scope of further Evolution work is recorded in the parity inventory. Engineering evidence · Native acceptance

SYL-045 verified one v14 native G0 to G1 successor on Windows x64 P64. G1 reproduced the complete compiler closures and both capacity cases targeting both semantic widths, and independent review passed. The exact G1-derived G2 manifest awaits fresh authorization. G3 is separately dependent on the actual G2 producers. Required Text and other expanded input cases have semantic evidence and remain separate native application qualification. Rebuild protocol · G2 decision request

## Current implementation priority

The permanent founder directive governs accelerated work across milestones. Bounded bootstrap stages advance a complete, deterministic, general-purpose Syle with advanced human-language expressiveness, offline native compilation and genuine self-rebuild. [Permanent founder directive](REQUIREMENTS.md#permanent-founder-directive)

The founder prioritizes **Track A**, which covers language implementation, advanced human-language expressiveness, compiler engineering and general-purpose computation. Aim for about **85% Track A and 15% Track B** across engineering work, with adjustments for actual dependencies. Track B prepares specification approvals, packaging and independent-host qualification. It can advance in parallel while authorized Track A increments continue. Use the full language vision to guide development and keep the scope of each product candidate explicit. Founder work priorities

The [Evolution development edition](specification/evolution/EVOLUTION-v0.0.2.md) includes scalars, structured control flow, console I/O and typed functions with bounded recursion. Owned Text supports automatic transfer and deterministic cleanup. Read-only Text parameters support shared access and forwarding for the duration of a call. General borrowing and lifetime inference remain open.

Text operations and fixed-length scalar arrays give Evolution its first collection algorithms and read-only collection parameters. SYL-016 adds checked runtime-sized arrays and scoped exclusive mutation. SYL-017 adds read-only traversal and checked summation. SYL-018 adds optional index bindings and scalar records. SYL-019 adds offline local source imports, explicit exports and integrated multi-file compilation in Evolution. Resizing, slices and owned elements need their own lifetime and cleanup decisions. Advanced language proposals · [Project progress](docs/progress/SYLE-PROJECT-PROGRESS.md)

The proposed v0.0.2 gate remains an independent compatibility and release-readiness review of the core constructs. Permanent scope policy and edition promotion require founder decisions. Further module interfaces, collections, runtime services and documentation remain staged toward a useful offline v0.1.0. Formatter styles, a language server, highlighting, diagnostic explanations, test tooling, documentation generation and package management are later tooling work.

SYL-020 adds an optional, versioned source library candidate for checked integer math, scalar arrays and byte-based Text composition. Its applications use the existing opt-in Evolution module system. A stable public library, release packaging and explicit typed effects and grants remain future decisions. [Library decision](docs/decisions/ADR-0017-minimal-library-and-authority.md) · Local evidence · [Independent-host procedure](docs/library/QUALIFICATION.md)

Retain independent Windows host qualification, packaging and public distribution as separate gates. Major speed work, incremental compilation, alternate linkers and additional backends follow demonstrated demand. [Strategic decision](docs/decisions/ADR-0006-strategic-language-evolution.md)

SYL-021 scopes copyable optional values, recoverable Int application codes and exhaustive matches to the opt-in Evolution edition. SYL-022 extends that development edition with bounded Int and Bool generics and move-only Text alternatives across explicit module boundaries. Scalar tagged type decision · Scoped generic and owned alternatives decision · SYL-022 evidence

Permanent generic syntax and optional and result representation remain founder decisions. Product release also requires a decision on the 22-function library candidate and the authority boundary, independent clean-host qualification, and licensing and public-release authorization. Decision and release gates

## Mission Sankranti

The founder's aspirational engineering target for Production-Grade Advanced Human-Language Syle is January 10, 2027, with Sankranti as the fallback qualification target. Qualification requires passing the language acceptance gates for deterministic execution, static typing, ownership safety and offline native compilation. Website and web application work follows those gates.

SYL-023 adds scalar-aware Text, exact first-occurrence search and palindrome testing in opt-in Evolution. Controlled-English palindrome and search expressions share canonical typed operations with their conventional calls. The native examples cover Unicode Text, optional results and local module composition. Decision · [Native examples](examples/evolution/advanced-text/) · SYL-023 evidence

SYL-024 adds bounded scalar collection construction and conditional counting to the Evolution development scope. Its Mission fixture combines these operations with Text, checked math, records, imported functions and tagged error handling. Local Windows P64 acceptance passed with the recorded output. Independent package qualification remains open. Engineering evidence · Decision · [Archived fixture](examples/evolution/declarative/mission/main.syl)

SYL-025 scopes six English comparison phrases, checked named Int updates and counted repetition to opt-in Evolution. The extended Mission fixture uses the new forms to compute a total from the established marks example. Local P64 acceptance and P32 semantic checks passed. Engineering evidence Decision · [Extended fixture](examples/evolution/declarative/mission/controlled-english.syl)

SYL-026 scopes deterministic contextual references to opt-in Evolution. The candidate resolves Compute snapshots and traversal binders through lexical frames and validated typed IR. The new Mission fixture composes the references with imported rules, comparisons and an indexed sum. Local Windows P64 and P32 semantic qualification passed. Engineering evidence Decision · [Contextual fixture](examples/evolution/declarative/mission/contextual.syl) · [Proposed founder decisions](docs/progress/MISSION-SANKRANTI.md#founder-decision-brief)

SYL-027 scopes structured early returns to opt-in Evolution. The increment combines typed functions and existing contextual computations with return statements in conditionals and loops, while requiring a final outermost Return and statically checking every source statement. The Mission adds a fixture for the new composition and retains all three earlier fixtures for candidate replay. The approved product artifact and independent Windows replay are still pending. Decision · [Structured returns fixture](examples/evolution/declarative/mission/structured-returns.syl) · [Qualification preflight](docs/progress/MISSION-SANKRANTI.md#package-and-independent-host-preflight)

SYL-028 scopes structured Exit and Continue to opt-in Evolution statement loops. The Mission adds a fifth fixture for compositional loop transfers and retains the four earlier fixtures for replay of the approved package. Track B extends the existing founder decision brief and independent Windows host procedure with transfer-specific compatibility and resource receipts. Permanent approval and both package and independent-host qualification remain open. Decision · [Loop control fixture](examples/evolution/declarative/mission/loop-control.syl) · [Qualification preflight](docs/progress/MISSION-SANKRANTI.md#package-and-independent-host-preflight)

SYL-028A scopes in-place mutable traversal to Int and Bool arrays in opt-in Evolution. The sixth Mission fixture adds an in-place computation and keeps the earlier five in the replay set. The qualification checklist calls for edition compatibility, exact outputs, exclusive access and cleanup receipts. Mutable traversal decision · [Qualification preflight](docs/progress/MISSION-SANKRANTI.md#package-and-independent-host-preflight)

SYL-029 scopes deterministic expression extensions to explicitly activated versions within opt-in Evolution sources. Programmer-defined phrases use ordinary typed calls, including direct exported targets. Extension decision · [Mission source](examples/evolution/declarative/mission/grammar-extensions.syl)

SYL-029A scopes required and recoverable Int, Bool and Text input and streamed multi-operand Display to opt-in Evolution. The eighth Mission fixture combines typed console records and ordered output with imported rules, contextual expressions and mutable traversal. Provisional Mission readiness remains 60/100 pending founder approval. Permanent specification approval, candidate package replay and independent Windows host qualification remain open. Interactive I/O decision · [Mission fixture](docs/progress/MISSION-SANKRANTI.md#interactive-io-fixture) · [Qualification preflight](docs/progress/MISSION-SANKRANTI.md#package-and-independent-host-preflight) · [Proposed Mission measurements](docs/progress/MISSION-SANKRANTI-PROPOSED-METRICS.md)

SYL-030 scopes trusted native interoperability to opt-in Evolution Windows x64 P64 builds with explicitly authorized relocatable C adapter objects. The ninth Mission fixture combines the bounded integer ABI with typed input, imported Syle rules and a scoped expression extension. The earlier eight fixtures retain their existing build paths without adapter grants. Founder approval of permanent foreign authority and supported product scope, candidate package replay and independent Windows host qualification remain open. [Native interoperability fixture](docs/progress/MISSION-SANKRANTI.md#native-interoperability-fixture) · [Qualification preflight](docs/progress/MISSION-SANKRANTI.md#package-and-independent-host-preflight)

SYL-031 scopes module-local byte reads, writes and Boolean assertions to opt-in Evolution. The tenth Mission fixture loads a threshold from a host-authorized binary policy, writes an exact copy to a create-new transcript and combines the threshold with typed console input and imported rules. The tenth fixture passed on the local Windows P64 host. Permanent byte authority approval, candidate package replay and independent Windows host qualification remain pending. Byte I/O decision · [Capability-secured byte I/O fixture](docs/progress/MISSION-SANKRANTI.md#capability-secured-byte-io-fixture)

Advanced contextual references remain a Track A priority and require checked semantics and compatibility evidence.

The existing 128 KiB mapped search-table cost affects both editions. Resident memory measurements and a product performance envelope remain open. Mapped image measurements

The proposed Mission checklist tracks acceptance separately from original-vision coverage and v0.1.0 readiness. Permanent specification approval, library and authority approval, independent clean-host qualification, licensing and public-release authorization each retain their own gates. [Mission checklist](docs/progress/MISSION-SANKRANTI.md) · [Project progress](docs/progress/SYLE-PROJECT-PROGRESS.md)
