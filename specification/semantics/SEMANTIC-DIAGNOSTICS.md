# DRAFT · Semantic diagnostics and failures

Use the proposed codes and structured fields from [SYL-002 diagnostics](../DIAGNOSTICS.md). D-08, D-10 and D-11 remain open. SYL-GRAM-002, SYL-MEM-001 and SYL-EXEC-001 require the underlying conditions to be distinguishable.

| Condition | Required phase and candidate category | Example or boundary |
|---|---|---|
| Undefined or forward name | Before generation, resolution G001 | A reference from another unit without an approved import cannot see a local binder. |
| Duplicate binding | Before generation, resolution G009 | Include the second name and a related span for the first. |
| Invalid operands, type mismatch, invalid comparison | Before generation, typing G005 | Reject Bool division, I32 conditions, differing arm types and ordering on Bool. Equality is available only between same-typed scalars. A chained comparison is syntactically invalid (G006). |
| Unsupported construct or forbidden mutation | Before generation, parsing G002 for an unsupported statement start; G006 for an unexpected token in an admitted form | Standalone assignment cannot mutate an immutable binder. If a future grammar admits assignment, a separate mutability check must precede generation. |
| Implicit or ambiguous reference | Before generation, G012 for reserved it in value position. G003 only for surviving distinct valid meanings in an admitted future grammar | Recognize it as an error-specific occurrence for diagnostics. It never denotes a value. A duplicate local is G009. Future import conflicts require D-13. |
| Source, literal and structural errors | Before generation, G007 invalid bytes/characters, G008 malformed or out-of-range integer, G013 reserved declaration name, G004 missing operand, G010 line boundary, G011 invalid whole-unit shape | A lone valid binding without a Yield is G011. Printable tokens in the wrong position are G006. |
| Arithmetic over/underflow | Execution R001 | An evaluated addition outside I32 or L divided by −1. |
| Integer division by zero | Execution R002 | Only when reached. A known zero in a well-typed expression does not trigger a static rejection. |

A static error withholds generation for the rejected unit. Rich errors include phase, code, severity, message, original half-open byte span, file and excerpt. An optional suggestion is advisory. Preserve the first declaration as a related location for a duplicate. Machine consumers can use structured fields while prose evolves. Keep runtime output restricted to the documented error code and LF on stderr, empty stdout, status 1. No source rewriting, partial semantic output or host stack trace belongs in that protocol.

**Draft clarifications for D-11.** Distinguish acceptance grammar from error recognition. G012 for reserved it in value position can be reported even though the grammar excludes it from name and atom. G013 similarly applies in binder position. For malformed numeric spellings propose phase “scanning”, for well-formed but out-of-range literals “static validation”. For a fractional-looking digit run use the source-draft refinement under D-05. Keep G008 in both cases. These refinements require review for the externally visible diagnostic contract.

SYL-002 fixtures isolate primary errors. For a source with multiple independent static errors, this draft specifies successful rejection, with diagnostics grounded in actual errors. It does not require production of every downstream message. Compare stable categories and spans on single-error fixtures. Specify a tie policy before making first-message ordering a public guarantee. Runtime first-failure ordering is already defined by evaluation order under the proposed profile.

For example, in the bytes `Let q = 2.\r\nYield Q.` with escapes decoded, q at [4,5) and Q at [18,19) are different names. The primary record for Q has G001, severity error, phase resolution, line 2 and column 7, with excerpt `Yield Q.`. A repeated spelling in another line cannot substitute for the actual location. For malformed UTF-8 use byte offsets even if a Unicode column cannot be formed. This contract governs evidence recorded by the [semantic cases](../../tests/specification/SEMANTIC-CONFORMANCE-CASES.md).
