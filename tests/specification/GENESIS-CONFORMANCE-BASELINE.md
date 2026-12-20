# Genesis v0.0.1 · Conformance baseline

**Specification dispositions only.** This ledger carries forward all 128 SYL-004 cases and adds the PF cases for the punctuation-free freeze under the [current profile](../../specification/genesis/GENESIS-v0.0.1.md). Take the exact original inputs and wrapper conventions from the [53 Genesis cases](GENESIS-TEST-CASES.md) and [48 semantic cases](SEMANTIC-CONFORMANCE-CASES.md). A bare numeric result means compile successfully and emit the decimal plus LF, empty stderr, exit 0. G codes are static rejections. R codes are successful compilations with a reached runtime fault; the exact five ASCII bytes on stderr are R001 or R002 followed by LF, with empty stdout and exit 1. In the P64 column “same” repeats the P32 oracle. Paired results appear in source order. P32 and P64 are the adopted signed target profiles, independent of the compiler host.

For **all** prior typed projections, substitute Int(target) for I32, retain literal mathematical values, checked operations, binder ordinals and evaluation order. In old expected notation H/L represented the literal endpoints of **I32**. When the original source contains those digits, keep their numeric values fixed on P64. For example, in SC-028 the divisor is 1 and the dividend stays −2147483648; it is not the P64 minimum. Never substitute each target's extrema into an unchanged source fixture. The new cases below exercise the P64 extrema explicitly.

**ACTIVE** specifies a frozen expectation. **DEFERRED** preserves an out-of-scope case. **BLOCKED_PENDING_DECISION** marks a future rule requiring a decision. These are specification dispositions. Experiments and their actual coverage are recorded in the engineering report. FD-005-01 governs layout, FD-005-02 freshness, FD-005-03 numbers and evaluation, FD-005-04 unit shape, and FD-005-05 observation. The historical decision IDs in the rows retain traceability.

## Genesis source catalog

| ID | Previous oracle | Revised P32 | Revised P64 | Disposition | Reason and decision |
|---|---|---|---|---|---|
| T-001 | OK 12 · acceptance projection | OK 12 | same | ACTIVE | Same ordered three binders and selected Int(T) arm. Numeric literals fit both profiles. FD-004-02, FD-004-03, FD-004-04, FD-004-06, FD-004-07, FD-004-08, FD-004-10, FD-004-11 |
| T-002 | OK 10 · Bind then Ref | OK 10 | same | ACTIVE | The explicit forms still introduce fresh identities; a bare form is now also admissible. FD-004-03, FD-004-07 |
| T-003 | OK 7 · AddChecked(I(3),I(4)) | OK 7 | same | ACTIVE | Use checked target Int; grouping and operand order survive alias normalization. FD-004-04, FD-004-05, FD-004-10 |
| T-004 | OK 9 · If with Gt | OK 9 | same | ACTIVE | Type-check both arms, preserve operand order and execute only the selected arm on either profile. FD-004-04, FD-004-06, FD-004-10 |
| T-005 | OK 4 · DivChecked of the grouped sum | OK 4 | same | ACTIVE | Use checked target Int; grouping and operand order survive alias normalization. FD-004-04, FD-004-05, FD-004-10 |
| T-006 | OK 3 · If with unevaluated DivChecked | OK 3 | same | ACTIVE | Type-check both arms, preserve operand order and execute only the selected arm on either profile. FD-004-04, FD-004-06, FD-004-10 |
| T-007 | RUN R001 · checked addition | RUN R001 | OK 2147483648 | ACTIVE | The fixed literal is the P32 maximum only. FD-004-04, FD-004-05, FD-004-10 |
| T-008 | OK 5 | OK 5 | same | ACTIVE | Literals fit both widths; signed arithmetic and truncation preserve these values. FD-004-04, FD-004-05, FD-004-10 |
| T-009 | OK 1 | OK 1 | same | ACTIVE | Literals fit both widths; signed arithmetic and truncation preserve these values. FD-004-04, FD-004-05, FD-004-10 |
| T-010 | OK -3 | OK -3 | same | ACTIVE | Literals fit both widths; signed arithmetic and truncation preserve these values. FD-004-04, FD-004-05, FD-004-10 |
| T-011 | OK -2147483648 | OK -2147483648 | same | ACTIVE | Use the original decimal operands on both targets. Their P32 boundary roles do not transfer to P64. FD-004-04, FD-004-05 |
| T-012 | OK 2147483647 | OK 2147483647 | same | ACTIVE | Use the original decimal operands on both targets. Their P32 boundary roles do not transfer to P64. FD-004-04, FD-004-05 |
| T-013 | OK 0 | OK 0 | same | ACTIVE | Literals fit both widths; signed arithmetic and truncation preserve these values. FD-004-04, FD-004-05, FD-004-10 |
| T-014 | OK 6 | OK 6 | same | ACTIVE | Inference uses target Int or Bool; comparisons keep their original operand types within each target. FD-004-04, FD-004-06, FD-004-07 |
| T-015 | OK 4 | OK 4 | same | ACTIVE | Case is significant. The scanner matches whole words before lookup. FD-004-03, FD-004-07, FD-004-12 |
| T-016 | OK 1 | OK 1 | same | ACTIVE | LF/CRLF, tabs and blank lines are trivia. Binding order and identity survive layout changes. FD-004-02, FD-004-03 |
| T-017 | OK 7 | OK 7 | same | ACTIVE | LF/CRLF, tabs and blank lines are trivia. Binding order and identity survive layout changes. FD-004-02, FD-004-03 |
| T-018 | OK 7 | OK 7 | same | ACTIVE | LF/CRLF, tabs and blank lines are trivia. Binding order and identity survive layout changes. FD-004-02, FD-004-03 |
| T-019 | OK 5 on each of three fresh offline compilations | OK 5 each run | same | ACTIVE | Repeat three fresh offline builds at the same declared target; compare typed operations, observations and origins. FD-004-02, FD-004-04, FD-004-07, FD-004-09, FD-004-10 |
| T-020 | OK 3 | OK 3 | same | ACTIVE | Type-check both arms, preserve operand order and execute only the selected arm on either profile. FD-004-04, FD-004-06, FD-004-10 |
| T-021 | OK 2 | OK 2 | same | ACTIVE | Inference uses target Int or Bool; comparisons keep their original operand types within each target. FD-004-04, FD-004-06, FD-004-07 |
| T-022 | STATIC G001 | STATIC G001 | same | ACTIVE | Only earlier binders are visible, including in initializers and statically checked unselected arms. FD-004-03, FD-004-06, FD-004-07 |
| T-023 | STATIC G001 | STATIC G001 | same | ACTIVE | Only earlier binders are visible, including in initializers and statically checked unselected arms. FD-004-03, FD-004-06, FD-004-07 |
| T-024 | STATIC G001 | STATIC G001 | same | ACTIVE | Only earlier binders are visible, including in initializers and statically checked unselected arms. FD-004-03, FD-004-06, FD-004-07 |
| T-025 | STATIC G009 | STATIC G009 | same | ACTIVE | Neither layout nor rebinding creates a nested scope; G009 rejects the repeated binder under FD-005-02. FD-004-02, FD-004-03, FD-004-07 |
| T-026 | STATIC G008 | STATIC G008 | same | ACTIVE | The decimal spelling rejects malformed input independent of the selected width. FD-004-04, FD-004-05, FD-004-12 |
| T-027 | STATIC G008 | STATIC G008 | same | ACTIVE | The decimal spelling rejects malformed input independent of the selected width. FD-004-04, FD-004-05, FD-004-12 |
| T-028 | STATIC G008 | STATIC G008 | OK 2147483648 | ACTIVE | The positive literal is representable on P64. FD-004-04, FD-004-05 |
| T-029 | STATIC G008 | STATIC G008 | OK -2147483649 | ACTIVE | The negative literal is representable on P64. FD-004-04, FD-004-05 |
| T-030 | STATIC G008 | STATIC G008 | OK 1 | ACTIVE | Both arms must validate. The P64 true-arm literal fits; the selected false arm returns 1. FD-004-04, FD-004-05, FD-004-06 |
| T-031 | STATIC G005 | STATIC G005 | same | ACTIVE | Use target Int in the signature. Strict Bool is required; the frozen operation signatures govern both arms. FD-004-04, FD-004-06, FD-004-11 |
| T-032 | STATIC G005 | STATIC G005 | same | ACTIVE | Use target Int in the signature. Strict Bool is required; the frozen operation signatures govern both arms. FD-004-04, FD-004-06, FD-004-11 |
| T-033 | STATIC G005 | STATIC G005 | same | ACTIVE | Use target Int in the signature. Strict Bool is required; the frozen operation signatures govern both arms. FD-004-04, FD-004-06, FD-004-11 |
| T-034 | STATIC G005 | STATIC G005 | same | ACTIVE | Use target Int in the signature. Strict Bool is required; the frozen operation signatures govern both arms. FD-004-04, FD-004-06, FD-004-11 |
| T-035 | STATIC G002 | STATIC G002 | same | ACTIVE | Display followed by 7 is neither an admitted instruction nor IDENT followed by the binding introducer. FD-004-02, FD-004-03, FD-004-09 |
| T-036 | STATIC G004 | STATIC G004 | same | ACTIVE | Expression grammar still needs a right operand, valid grouped content and at most one comparison. FD-004-02, FD-004-09 |
| T-037 | STATIC G012 | STATIC G012 | same | ACTIVE | Reserved it in value position gives G012. The complete source/fixture wrapper uses the Genesis spellings. FD-004-03, FD-004-07, FD-004-12 |
| T-038 | STATIC G010 | OK 1 | same | ACTIVE | Replace the old line-boundary oracle. A grammatical period separates the two statements on one line. FD-004-02 |
| T-039 | STATIC G010 | OK 1 | same | ACTIVE | The final Yield may end at EOF without punctuation. Exactly one final result is required. FD-004-02, FD-004-11 |
| T-040 | STATIC G011 | STATIC G011 | same | ACTIVE | The final Yield may end at EOF without punctuation. Exactly one final result is required. FD-004-02, FD-004-11 |
| T-041 | STATIC G007 | STATIC G007 | same | ACTIVE | Byte validation, bare CR, Unicode repertoire and BOM policy follow the frozen lexical profile. FD-004-02, FD-004-13 |
| T-042 | STATIC G007 | STATIC G007 | same | ACTIVE | Byte validation, bare CR, Unicode repertoire and BOM policy follow the frozen lexical profile. FD-004-02, FD-004-13 |
| T-043 | STATIC G013 | STATIC G013 | same | ACTIVE | Reserved binder diagnostics apply in declaration context. Exact reserved set and wrappers depend on the surface profile. FD-004-03, FD-004-12 |
| T-044 | STATIC G006 | STATIC G006 | same | ACTIVE | Expression grammar still needs a right operand, valid grouped content and at most one comparison. FD-004-02, FD-004-09 |
| T-045 | STATIC G002 | STATIC G009 | same | ACTIVE | Bare name plus equals is now a binding context. Fresh-only binding replaces unsupported-statement rejection. FD-004-02, FD-004-03, FD-004-07 |
| T-046 | STATIC G001 | STATIC G001 | same | ACTIVE | Only earlier binders are visible, including in initializers and statically checked unselected arms. FD-004-03, FD-004-06, FD-004-07 |
| T-047 | RUN R002 | RUN R002 | same | ACTIVE | Reached zero divisor faults on both targets. Emit ASCII R002 plus LF on stderr, empty stdout, exit 1. FD-004-05, FD-004-10 |
| T-048 | RUN R001 | RUN R001 | OK 2147483648 | ACTIVE | The division overflows only at 32 bits. FD-004-04, FD-004-05 |
| T-049 | RUN R002 | RUN R002 | same | ACTIVE | The left zero-divisor fault wins on both profiles even though the right addition no longer overflows on P64. FD-004-04, FD-004-05, FD-004-10 |
| T-050 | RUN R001 | RUN R001 | OK 0 | ACTIVE | Unused initializer is evaluated; its sum fits P64 before the final zero yield. FD-004-04, FD-004-05, FD-004-10 |
| T-051 | STATIC G003 under the future use-site fixture below | STATIC G006 (closed) | same | DEFERRED | Future overlap fixture only. Under the closed grammar the guard contains an unexpected near token. FD-004-09, FD-004-12, FD-004-13 |
| T-052 | OK 0 · both complete programs at the threshold | OK 0 | same | ACTIVE | Same ordered three binders and selected Int(T) arm. Numeric literals fit both profiles. FD-004-02, FD-004-03, FD-004-04, FD-004-06, FD-004-07, FD-004-08, FD-004-10, FD-004-11 |
| T-053 | OK 0 · both complete programs below the threshold | OK 0 | same | ACTIVE | Same ordered three binders and selected Int(T) arm. Numeric literals fit both profiles. FD-004-02, FD-004-03, FD-004-04, FD-004-06, FD-004-07, FD-004-08, FD-004-10, FD-004-11 |

## Semantic catalog

| ID | Previous oracle | Revised P32 | Revised P64 | Disposition | Reason and decision |
|---|---|---|---|---|---|
| SC-001 | 9 | 9 | same | ACTIVE | The explicit forms still introduce fresh identities; a bare form is now also admissible. FD-004-03, FD-004-07 |
| SC-002 | 0 | 0 | same | ACTIVE | Literals fit both widths; signed arithmetic and truncation preserve these values. FD-004-04, FD-004-05, FD-004-10 |
| SC-003 | 2 | 2 | same | ACTIVE | Literals fit both widths; signed arithmetic and truncation preserve these values. FD-004-04, FD-004-05, FD-004-10 |
| SC-004 | 3 | 3 | same | ACTIVE | Type-check both arms, preserve operand order and execute only the selected arm on either profile. FD-004-04, FD-004-06, FD-004-10 |
| SC-005 | 1 | 1 | same | ACTIVE | Type-check both arms, preserve operand order and execute only the selected arm on either profile. FD-004-04, FD-004-06, FD-004-10 |
| SC-006 | 8 | 8 | same | ACTIVE | Use checked target Int; grouping and operand order survive alias normalization. FD-004-04, FD-004-05, FD-004-10 |
| SC-007 | -2 | -2 | same | ACTIVE | Type-check both arms, preserve operand order and execute only the selected arm on either profile. FD-004-04, FD-004-06, FD-004-10 |
| SC-008 | 2 | 2 | same | ACTIVE | The explicit forms still introduce fresh identities; a bare form is now also admissible. FD-004-03, FD-004-07 |
| SC-009 | 7 | 7 | same | ACTIVE | Type-check both arms, preserve operand order and execute only the selected arm on either profile. FD-004-04, FD-004-06, FD-004-10 |
| SC-010 | R001 | R001 | -2147483649 | ACTIVE | The P32 underflow sum is representable on P64. FD-004-04, FD-004-05 |
| SC-011 | 8 | 8 | same | ACTIVE | LF/CRLF, tabs and blank lines are trivia. Binding order and identity survive layout changes. FD-004-02, FD-004-03 |
| SC-012 | 1 | 1 | same | ACTIVE | Use checked target Int; grouping and operand order survive alias normalization. FD-004-04, FD-004-05, FD-004-10 |
| SC-013 | R001 / 2147483647 | R001 / 2147483647 | 2147483647 / 2147483647 | ACTIVE | Keep source literals fixed. Grouping faults only in the P32 left program; distinct typed trees remain. FD-004-04, FD-004-05, FD-004-10 |
| SC-014 | R001 / R002 | R001 / R002 | R002 / R002 | ACTIVE | P64 admits the intermediate sum, so both reach zero division; operation order still differs. FD-004-04, FD-004-05, FD-004-10 |
| SC-015 | 4 / 60 | 4 / 60 | same | ACTIVE | Literals fit both widths; signed arithmetic and truncation preserve these values. FD-004-04, FD-004-05, FD-004-10 |
| SC-016 | 7 / 7 | 7 / 7 | same | ACTIVE | Equal values in different binders still project to different references. FD-004-03, FD-004-07 |
| SC-017 | 4 / R002 | 4 / R002 | same | ACTIVE | Hoisting a failing operation out of the unselected arm makes it run. FD-004-05, FD-004-06, FD-004-10 |
| SC-018 | 1 / 1 | 1 / 1 | same | ACTIVE | Inference uses target Int or Bool; comparisons keep their original operand types within each target. FD-004-04, FD-004-06, FD-004-07 |
| SC-019 | -9 | -9 | same | ACTIVE | Case is significant. The scanner matches whole words before lookup. FD-004-03, FD-004-07, FD-004-12 |
| SC-020 | G013 | G013 | same | ACTIVE | Reserved binder diagnostics apply in declaration context. Exact reserved set and wrappers depend on the surface profile. FD-004-03, FD-004-12 |
| SC-021 | G012 | G012 | same | ACTIVE | Reserved it in value position gives G012. The complete source/fixture wrapper uses the Genesis spellings. FD-004-03, FD-004-07, FD-004-12 |
| SC-022 | G009 | G009 | same | ACTIVE | Neither layout nor rebinding creates a nested scope; G009 rejects the repeated binder under FD-005-02. FD-004-02, FD-004-03, FD-004-07 |
| SC-023 | G009 | G009 | same | ACTIVE | Neither layout nor rebinding creates a nested scope; G009 rejects the repeated binder under FD-005-02. FD-004-02, FD-004-03, FD-004-07 |
| SC-024 | A yields 1; B rejects G001 | A yields 1; B rejects G001 | same | ACTIVE | Independent compilation units share no implicit symbols; the first unit succeeds and the second rejects. FD-004-03, FD-004-07, FD-004-09 |
| SC-025 | G011 | G011 | same | ACTIVE | The final Yield may end at EOF without punctuation. Exactly one final result is required. FD-004-02, FD-004-11 |
| SC-026 | G011 | G011 | same | ACTIVE | The final Yield may end at EOF without punctuation. Exactly one final result is required. FD-004-02, FD-004-11 |
| SC-027 | G011 | G011 | same | ACTIVE | The final Yield may end at EOF without punctuation. Exactly one final result is required. FD-004-02, FD-004-11 |
| SC-028 | -2147483648 | -2147483648 | same | ACTIVE | Use the original decimal operands on both targets. Their P32 boundary roles do not transfer to P64. FD-004-04, FD-004-05 |
| SC-029 | -1 | -1 | same | ACTIVE | Use the original decimal operands on both targets. Their P32 boundary roles do not transfer to P64. FD-004-04, FD-004-05 |
| SC-030 | 0 | 0 | same | ACTIVE | Literals fit both widths; signed arithmetic and truncation preserve these values. FD-004-04, FD-004-05, FD-004-10 |
| SC-031 | 1 | 1 | same | ACTIVE | Use the original decimal operands on both targets. Their P32 boundary roles do not transfer to P64. FD-004-04, FD-004-05 |
| SC-032 | R002 | R002 | same | ACTIVE | Use the original decimal operands on both targets. Their P32 boundary roles do not transfer to P64. FD-004-04, FD-004-05 |
| SC-033 | 0 | 0 | same | ACTIVE | Literals fit both widths; signed arithmetic and truncation preserve these values. FD-004-04, FD-004-05, FD-004-10 |
| SC-034 | G005 | G005 | same | ACTIVE | Use target Int in the signature. Strict Bool is required; the frozen operation signatures govern both arms. FD-004-04, FD-004-06, FD-004-11 |
| SC-035 | G005 | G005 | same | ACTIVE | Use target Int in the signature. Strict Bool is required; the frozen operation signatures govern both arms. FD-004-04, FD-004-06, FD-004-11 |
| SC-036 | G005 | G005 | same | ACTIVE | Use target Int in the signature. Strict Bool is required; the frozen operation signatures govern both arms. FD-004-04, FD-004-06, FD-004-11 |
| SC-037 | G006 | G006 | same | ACTIVE | Expression grammar still needs a right operand, valid grouped content and at most one comparison. FD-004-02, FD-004-09 |
| SC-038 | 6 | 6 | same | ACTIVE | Type-check both arms, preserve operand order and execute only the selected arm on either profile. FD-004-04, FD-004-06, FD-004-10 |
| SC-039 | 12 | 12 | same | ACTIVE | Type-check both arms, preserve operand order and execute only the selected arm on either profile. FD-004-04, FD-004-06, FD-004-10 |
| SC-040 | G001 at [18,19) | G001 at [18,19) | same | ACTIVE | Use original CRLF bytes for the unknown-name span even though CRLF no longer ends a statement. FD-004-02, FD-004-07, FD-004-12 |
| SC-041 | G007 at first invalid byte, offset 6 | G007 at first invalid byte, offset 6 | same | ACTIVE | Byte validation, bare CR, Unicode repertoire and BOM policy follow the frozen lexical profile. FD-004-02, FD-004-13 |
| SC-042 | G007 at offset 0 | G007 at offset 0 | same | ACTIVE | Byte validation, bare CR, Unicode repertoire and BOM policy follow the frozen lexical profile. FD-004-02, FD-004-13 |
| SC-043 | G008 at numeric spelling 1.5 | G008 at numeric spelling 1.5 | same | ACTIVE | Approved lexical rejection over exactly 1.5, excluding the trailing period; independent of target width. FD-004-12 |
| SC-044 | G002 | STATIC G009 | same | ACTIVE | Bare name plus equals is now a binding context. Fresh-only binding replaces unsupported-statement rejection. FD-004-02, FD-004-03, FD-004-07 |
| SC-045 | reject unresolved name ambiguity if such imports can coexist; no fixed code | Outside closed profile | same | DEFERRED | Future import/overlap context cannot be constructed in the closed profile. FD-004-09, FD-004-13 |
| SC-046 | one distinct meaning; value 3 if both rules are active | Outside closed profile | same | DEFERRED | Future import/overlap context cannot be constructed in the closed profile. FD-004-09, FD-004-13 |
| SC-047 | reject for no type-valid complete reading; candidate G005 if rules active | Future fixture only; zero valid readings | same | DEFERRED | Future two-Bool-readings fixture inside an Int result has zero valid complete readings. Guard variant has two. Overlap policy is deferred. FD-004-06, FD-004-09, FD-004-12 |
| SC-048 | reject unresolved type ambiguity; diagnostic code deferred | Outside closed profile | same | BLOCKED_PENDING_DECISION | No unresolved overloaded scalar kinds exist in this proof. Await future type ambiguity policy. FD-004-09, FD-004-13 |

## SYL-004 focused cases

For complete source cells decode the displayed \r and \n escapes as original bytes. GC-001 retains the earlier three period-terminated acceptance programs and three threshold settings. The lexical cases require the named category and original byte span.

| ID | Input | P32 | P64 | Disposition | Rationale and decision |
|---|---|---|---|---|---|
| GC-001 | `fixtures SYL-004-English, SYL-004-symbolic and SYL-004-mixed in fixtures.json, each with right set to 5, 3 and 2` | 12, 0, 0 for each form | same | ACTIVE | Same typed binder identities, checked sum, ordered comparison and chosen arm on each target. FD-004-02, FD-004-03, FD-004-04, FD-004-06, FD-004-08, FD-004-10, FD-004-11 |
| GC-002 | `x = 7.\r\n\r\ny = x\r\n plus 1. Yield y.` | OK 8 | same | ACTIVE | Paragraph and CRLF inside an initializer. FD-004-02, FD-004-03, FD-004-07 |
| GC-003 | `x = 1 y = 2. Yield y.` | OK 2 | same | ACTIVE | Supersedes the SYL-004 G010 oracle. A fresh bare binder after a complete expression establishes its own boundary. FD-004-02, FD-004-03 |
| GC-004 | `x = x + 1. Yield x.` | STATIC G001 at RHS x | same | ACTIVE | First binding cannot see itself. FD-004-03, FD-004-07 |
| GC-005 | `left = 1. total = lefft + 1. Yield total.` | STATIC G001 at lefft | same | ACTIVE | A misspelled read cannot create a variable. FD-004-03, FD-004-07 |
| GC-006 | `x = 10. x = 20. Yield x.` | STATIC G009 at second binder | same | ACTIVE | FD-005-02 rejects repeated binding. No implicit mutation. FD-004-03 |
| GC-007 | `x == 1. Yield 0.` | STATIC G006 at == | same | ACTIVE | Comparison cannot introduce a binding. FD-004-03, FD-004-09 |
| GC-008 | `it = 3. Yield 0.` | STATIC G013 at it | same | ACTIVE | Approved binder diagnostic in implicit-binding syntax. FD-004-03, FD-004-12 |
| GC-009 | `x = 3. Yield it.` | STATIC G012 at it | same | ACTIVE | Approved value diagnostic; one available name does not license a pronoun. FD-004-07, FD-004-12 |
| GC-010 | `x = 2.\r\nYield if\r\n x then 2 else 0.` | STATIC G005 at [19,20); related [14,34) | same | ACTIVE | Multiline conditional retains original bytes; wrong guard type. FD-004-02, FD-004-03, FD-004-06, FD-004-12 |
| GC-011 | `x = 1.5. Yield x.` | STATIC G008 at [4,7) | same | ACTIVE | The invalid numeric token span is approved before binding validation. FD-004-03, FD-004-12 |
| GC-012 | `x = 7.Yield x.` | OK 7 | same | ACTIVE | No whitespace required after a true terminator. FD-004-02, FD-004-03, FD-004-12 |
| GC-013 | `Yield 9223372036854775807.` | STATIC G008 | OK 9223372036854775807 | ACTIVE | P64 upper endpoint. FD-004-04, FD-004-05, FD-004-08 |
| GC-014 | `Yield 9223372036854775808.` | STATIC G008 | STATIC G008 | ACTIVE | One above P64 maximum. FD-004-04, FD-004-05 |
| GC-015 | `Yield -9223372036854775808.` | STATIC G008 | OK -9223372036854775808 | ACTIVE | Accept the P64 minimum directly. FD-004-04, FD-004-05 |
| GC-016 | `Yield -9223372036854775809.` | STATIC G008 | STATIC G008 | ACTIVE | One below P64 minimum. FD-004-04, FD-004-05 |
| GC-017 | `Yield -9223372036854775808 / -1.` | STATIC G008 | RUN R001 | ACTIVE | Literal phase on P32, reached division fault on P64. FD-004-04, FD-004-05, FD-004-10 |
| GC-018 | `Yield 9223372036854775807 + 1.` | STATIC G008 | RUN R001 | ACTIVE | Valid P64 operands can overflow at runtime. FD-004-04, FD-004-05 |
| GC-019 | `Yield if false then -9223372036854775808 / -1 else 4.` | STATIC G008 | OK 4 | ACTIVE | Both arms validated; only P64 can reach the successful result. FD-004-04, FD-004-05, FD-004-06 |
| GC-020 | `Yield -9223372036854775808 + -1.` | STATIC G008 | RUN R001 | ACTIVE | P64 addition below the minimum. FD-004-04, FD-004-05 |
| GC-021 | `Yield if false then 1 / 0 else 12.` | OK 12 | same | ACTIVE | Unevaluated zero divisor has no runtime effect. FD-004-05, FD-004-06, FD-004-08 |
| GC-022 | `Formal adapter input: successful Genesis result 12` | stdout hex 31 32 0A, stderr empty, exit 0 | same | ACTIVE | Exact host bytes, independent of spellings and physical host. FD-004-08 |
| GC-023 | `Formal conditional: Bool false, statically valid faulting true arm, false arm returns 6` | select 6; no true-arm fault | same | ACTIVE | Approved strict and selective observation. FD-004-05, FD-004-06, FD-004-10 |
| GC-024 | `Cross-compile on a P64 host for the chosen target: Yield 2147483648.` | STATIC G008 | OK 2147483648 | ACTIVE | The target descriptor, not the host, governs the literal. FD-004-04, FD-004-05 |
| GC-025 | `x = 7. Yield if x == 7 then x else 0.` | OK 7 | same | ACTIVE | Single equals and double equals have disjoint roles. FD-004-03, FD-004-06, FD-004-07 |
| GC-026 | `Let x be 10. Yield x. versus x = 10. Yield x.` | OK 10 for both; same Bind(b0,10), Ref(b0) | same | ACTIVE | Spelling of the binder changes; identity and stored value do not. FD-004-03, FD-004-07, FD-004-08 |
| GC-027 | `Yield -9223372036854775808 / 1.` | STATIC G008 | OK -9223372036854775808 | ACTIVE | Signed minimum must format and divide safely without taking its signed absolute value. FD-004-04, FD-004-05 |

The genuine-ambiguity fixture has a Bool guard that admits both readings of a hypothetical near operator. SC-047 separately applies an Int result constraint that removes both readings. FD-004-12 approves this diagnostic distinction; FD-004-09 keeps both extension contexts out of the executable v0.0.1 gate. Specification oracles are independent of the experimental results.

## SYL-005 punctuation-free and arithmetic cases

Quoted fixture names refer to exact source strings in fixtures.json. Other cells contain complete literal source. A G code requires compile-time rejection. The three output channels for OK and RUN are defined above. The common traces are SYL-LANG-003, SYL-GRAM-001, SYL-MEM-001 and SYL-EXEC-001.

| ID | Fixture or complete source | P32 | P64 | Disposition | Governing decision and purpose |
|---|---|---|---|---|---|
| PF-001 | fixture `above-explicit` | OK 12 | same | ACTIVE | FD-005-01, FD-005-04. Punctuation-free English. |
| PF-002 | fixture `above-implicit` | OK 12 | same | ACTIVE | FD-005-01, FD-005-04. Punctuation-free symbolic. |
| PF-003 | fixture `above-layout` | OK 12 | same | ACTIVE | FD-005-01. Expression split across lines. |
| PF-004 | fixture `above-mixed` | OK 12 | same | ACTIVE | FD-005-01. Mixed punctuation and bindings. |
| PF-005 | fixture `CRLF` | OK 12 | same | ACTIVE | FD-005-01. Whitespace and optional punctuation preserve the same computation. |
| PF-006 | fixture `several` | OK 30 | same | ACTIVE | FD-005-01, FD-005-02. Two adjacent fresh bindings introduce distinct identities. |
| PF-007 | fixture `duplicate is syntactic` | G009 [7,8) | same | ACTIVE | FD-005-02. Second x is a duplicate. |
| PF-008 | fixture `self-reference is syntactic` | G001 [4,5) | same | ACTIVE | FD-005-02. Initializer cannot read its own binder. |
| PF-009 | fixture `missing name is syntactic` | G001 [4,8) | same | ACTIVE | FD-005-02. Undefined reference. |
| PF-010 | fixture `nested` | OK 2 | same | ACTIVE | FD-005-01, FD-005-03. Nested else attaches before the subsequent binder. |
| PF-011 | fixture `lazy` | OK 7 | same | ACTIVE | FD-005-03, FD-005-05. Unselected zero division. |
| PF-012 | fixture `decimal` | G008 [4,7) | same | ACTIVE | FD-005-01, FD-005-03. Fractional spelling spans all three bytes. |
| PF-013 | fixture `reserved read` | G012 [13,15) | same | ACTIVE | FD-005-02. Reserved it in value position. |
| PF-014 | fixture `reserved implicit` | G013 [0,2) | same | ACTIVE | FD-005-02. Reserved it in binder position. |
| PF-015 | fixture `connector` | G002 at and | same | ACTIVE | FD-005-01. No connector production or following binding equals. |
| PF-016 | fixture `missing rhs` | G004 at Yield | same | ACTIVE | FD-005-01. Yield cannot supply a binding operand. |
| PF-017 | fixture `operand swallowed` | G006 at second = | same | ACTIVE | FD-005-01. An identifier already consumed as operand cannot start a binder. |
| PF-018 | fixture `negative` | G008 at signed literal | RUN R001 | ACTIVE | FD-005-03, FD-005-05. Signed minimum divided by negative one. |
| PF-019 | `Yield 2147483647 + 1` | RUN R001 | OK 2147483648 | ACTIVE | FD-005-03, FD-005-05. P32 overflow versus P64 representable sum. |
| PF-020 | `Yield 9223372036854775807 + 1` | G008 at literal | RUN R001 | ACTIVE | FD-005-03, FD-005-05. P64 checked addition. |
| PF-021 | `Yield 10 / 0` | RUN R002 | same | ACTIVE | FD-005-03, FD-005-05. Selected integer zero division. |
| PF-022 | `Yield if false then 2147483648 else 1` | G008 at literal | OK 1 | ACTIVE | FD-005-03. Range validation in the unchosen arm. |
| PF-023 | `Yield if true then 7 else false` | G005 at conditional | same | ACTIVE | FD-005-03, FD-005-04. Unchosen branch still participates in type checking. |
| PF-024 | fixture `double period` | G010 at second period | same | ACTIVE | FD-005-01. Only one optional terminator. |
| PF-025 | `Yield = 2 Yield 0` | G013 [0,5) | same | ACTIVE | FD-005-02. Reserved implicit binder at unit start. |
