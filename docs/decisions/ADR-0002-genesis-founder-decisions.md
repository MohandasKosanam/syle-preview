# ADR-0002 · Genesis v0.0.1 founder decisions

**Decision authority:** the 13 explicit founder answers in SYL-004. **Integration status:** DRAFT_COMPLETE_PENDING_TARGETED_APPROVAL. The approved decisions below take effect now. The candidate grammar and target profiles specify how the remaining choices would work if adopted. They confer no implementation authorization.

## Precedence and scope

For Genesis use this ADR, the [current specification](../../specification/genesis/GENESIS-v0.0.1.md) and its linked grammar, lexical rules and [conformance baseline](../../tests/specification/GENESIS-CONFORMANCE-BASELINE.md). Founder decisions govern conflicts; the register retains all compatible long-term obligations. SYL-001 through SYL-003 reviews, questions, semantics, decision questionnaires and source/test catalogs are historical inputs for this milestone. An earlier line rule, prohibition on bare bindings or universal I32 example has no independent implementation authority. Where this package says **candidate**, keep the decision open. Changes to approved semantics require a subsequent founder decision.

## Founder answers → repository decisions

| Founder ID | Approved direction | Existing decisions affected |
|---|---|---|
| FD-004-01 | v0.0.1 proof, v0.0.2 core constructs, v0.0.3 expanded expressions, v0.0.4 composition, v0.1.0 usable product. | D-12 |
| FD-004-02 | Free-form paragraphs in the proof, multiple statements per line and multiline statements. Exact boundaries remain open. | D-01, D-02, D-12 |
| FD-004-03 | Create variables implicitly in defined binding contexts. Reads cannot create variables. Mutation and repeated binding need a separate policy. | D-03, D-04, D-08 |
| FD-004-04 | Default integer depends on the compilation target. Width mapping and signedness remain proposals. | D-05, D-06, D-09 |
| FD-004-05 | Reject out-of-range literals statically. Signal reached arithmetic faults at runtime. Preserve failure phase through optimization. | D-05, D-06, D-10 |
| FD-004-06 | Strict Boolean condition, validate both branches, execute only the selected branch. | D-07, D-10 |
| FD-004-07 | Explicit references to earlier bindings. Never guess missing values or pronoun antecedents. | D-03, D-04, D-08 |
| FD-004-08 | Success exposes the specified integer as decimal ASCII plus one LF on stdout, empty stderr, exit 0, including on Windows. | D-09, D-10 |
| FD-004-09 | Closed proof grammar, architecturally open to later scoped extensions. | D-08, D-13 |
| FD-004-10 | Evaluate left to right. Preserve selected effects and first failure through optimization. | D-06, D-07, D-10 |
| FD-004-11 | Provisional Yield denotes the Genesis result. Its spelling and role can evolve. | D-09 |
| FD-004-12 | Reserved it gives G012 in value position and G013 in binder position. In `1.5.` G008 spans `1.5` and excludes the terminator. Use a Boolean guard for genuine competing Boolean readings; preserve the zero-surviving-readings example. | D-03, D-05, D-07, D-08, D-11, D-13 |
| FD-004-13 | Restrictions are edition-specific. Preserve evolution and scoped extensions. | D-01, D-02, D-03, D-05, D-08, D-12, D-13 |

## Existing decision dispositions

These IDs retain the scope assigned in the [original docket](../../specification/decisions/SYL-002-decision-docket.md). SUPERSEDED replaces a prior recommendation; it does not approve every detail of its replacement.

| Existing ID | Disposition | Closed and residual scope |
|---|---|---|
| D-01 | PARTIALLY_RESOLVED | Physical layout must admit paragraphs. UTF-8, ASCII repertoire, BOM handling and exact trivia remain candidate profile details. |
| D-02 | SUPERSEDED | Withdraw the mandatory physical-line boundary. Candidate period termination works anywhere; final punctuation, comments and recovery await review. |
| D-03 | PARTIALLY_RESOLVED | Reserved it and contextual role diagnostics are settled. Identifier alphabet, case and other reserved words remain candidates. |
| D-04 | PARTIALLY_RESOLVED | Implicit binding and earlier-only references are required. Fresh-only bindings, mutation, scope extent and duplicate handling need confirmation. |
| D-05 | SUPERSEDED | Withdraw permanent I32. Target selection and static range rejection are settled. Signed profiles, literal repertoire and portable future type spellings remain open. |
| D-06 | PARTIALLY_RESOLVED | Checked faults and left-to-right evaluation are required. Concrete operator set, grouping and quotient rounding remain candidates. |
| D-07 | PARTIALLY_RESOLVED | Strict Bool, static validation and selective execution are settled. Concrete comparison signatures, equal branch types and future logic syntax are separate. |
| D-08 | PARTIALLY_RESOLVED | Explicit references and closed grammar are required. Exact equivalent spellings and their admission remain candidates. |
| D-09 | PARTIALLY_RESOLVED | Successful result transport and provisional Yield are settled. Candidate entry, single final Yield and target-Int result type complete the proposed unit contract. |
| D-10 | PARTIALLY_RESOLVED | Static/running failure boundary, first-fault order and success channels are settled. Exact runtime error bytes and nonzero status remain proposals. |
| D-11 | PARTIALLY_RESOLVED | Three diagnostic refinements are accepted. General code stability, span convention and multiple-error ordering were not answered in full. |
| D-12 | APPROVED | The five release assignments and distinction between proof and product are adopted. Individual feature spellings and proposed acceptance procedures retain their own status. |
| D-13 | PARTIALLY_RESOLVED | Closed Genesis grammar is settled. Extension overlap timing, scope qualification and activation contracts are deferred. |

The focused approval items are listed in the [current specification](../../specification/genesis/GENESIS-v0.0.1.md). Parser strategy and internal storage are engineering recommendations; Cranelift remains an evaluation candidate.
