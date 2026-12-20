# ADR-0003 · Genesis final semantic decisions

**Effective for v0.0.1.** The five founder answers below override incompatible recommendations in [ADR-0002](ADR-0002-genesis-founder-decisions.md). Its compatible decisions and the original requirements remain in force. The [current specification](../../specification/genesis/GENESIS-v0.0.1.md), token grammar, lexical rules and revised case ledger define the edition. Historical questionnaires and verification reports preserve their original dates and scope.

| Authority | Existing docket | Binding decision |
|---|---|---|
| FD-005-01 | D-01, D-02, D-03, D-08, D-12 | English-like and symbolic bindings can form a single punctuation-free paragraph. Neither newline, indentation nor a terminator is required to supply a grammatical boundary. |
| FD-005-02 | D-03, D-04, D-08 | Both binding forms introduce fresh identities. Reject duplicates, self-reference and undefined reads. Check the initializer in the preceding scope. |
| FD-005-03 | D-05, D-06, D-07, D-09, D-10 | Adopt signed target P32/P64, static literal ranges, checked operations, signed division toward zero, prior precedence/signatures, strict Bool, left-to-right order, static checks in both branches and selective execution. |
| FD-005-04 | D-02, D-04, D-09 | Zero or more fresh bindings followed by exactly one final integer Yield. Yield keeps its provisional surface role. |
| FD-005-05 | D-09, D-10, D-11 | Successful result has decimal ASCII plus LF, empty stderr and status 0. Arithmetic failure has empty stdout, a stable stderr diagnostic and stable nonzero status. Retain the approved G008, G012 and G013 refinements. |

**Engineering conventions selected within the authorized edition scope.** Retain the earlier exact-case ASCII spellings, strict UTF-8 repertoire, decimal forms and spans. Permit one optional period after each complete statement. No connector word or implicit pronoun. Use runtime ASCII `R001\n` for overflow and `R002\n` for division by zero; both exit 1. These byte and spelling choices implement the founder's contracts. They are versioned conventions, not claims that every individual byte or keyword was separately selected by the founder.

D-01 through D-11 now have a usable proof profile under those decisions and conventions. D-12's release progression remains approved. D-13's closed proof grammar remains approved while future extension activation and conflict timing remain deferred. Neither this ADR nor the backend experiment permanently adopts a backend. That decision and authorization of production work remain with the founder.
