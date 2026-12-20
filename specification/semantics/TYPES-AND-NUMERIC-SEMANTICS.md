# DRAFT · Types and numeric semantics

D-05 through D-07 and D-10 define the candidate proof profile. SYL-MEM-001 calls for deterministic static inference and ultimately optional annotations. SYL-EXEC-001 and SYL-STD-001 require behavior portable across execution strategies and targets.

## Values and typing judgments

Let L = −2³¹ and H = 2³¹−1. I32 is the mathematical interval [L,H]. Bool has exactly two values. Layout, endianness and machine representation are private until a future ABI is specified. Integer and boolean literals have one type each. If Γ(b) = T, Ref(b) has T. For Bind(b,e), infer e in the preceding Γ, then extend Γ with b of that type. Both arms of If are validated in the same Γ. See the [operation contracts](SEMANTIC-CORE.md).

| Construct | Operand constraints | Inferred type |
|---|---|---|
| Checked addition, signed division | I32 and I32 | I32 |
| Greater-than | I32 and I32 | Bool |
| Equality | Both I32 or both Bool | Bool |
| Conditional | Bool condition and two arms of one type T | T |
| Top-level yield | I32 | Program completion with that I32 |

There is no truthiness, numeric promotion, implicit Bool conversion or general logical operator. The proof grammar has no type annotation. The proposed v0.0.2 step introduces explicit annotations after their spelling and compatibility rules are approved. A likely invariant is that an annotation agrees with the inferred type or generates a diagnostic. No annotation spelling is reserved by this document.

## Arithmetic, grouped evaluation and fault stage

Accept decimal digits with an optional adjacent ASCII minus. Only zero itself may start with 0. The sign is part of the literal, allowing L even though its positive magnitude exceeds H. Normalize negative zero to 0. A too-large magnitude, malformed literal, or invalid type is a static rejection. A scanner can range-check without allocating arbitrary precision by comparing length and digits against sign-specific limits. This technique has no language-visible effect.

For mathematical integers a and b, AddChecked returns a+b if L ≤ a+b ≤ H, otherwise R001. DivChecked first requires b ≠ 0, otherwise R002. For nonzero b the magnitude of the quotient is floor(|a|/|b|), with the sign determined by a and b. Return the quotient if in range, otherwise R001. Compute this rule in mathematics; a backend must avoid overflowing a machine-width absolute value on L. Arithmetic below L is the same R001 class as arithmetic above H. A quotient truncated to zero is an ordinary valid zero.

Parentheses fix grouping. Next come division, addition and a single comparison in decreasing precedence. Repeated division/addition at their respective levels fold left. A conditional has the lowest precedence at expression entry. Its condition is a comparison-level expression and its arms are expressions. The grammar requires else in every conditional. Nested conditionals in operands or conditions can be parenthesized. Every evaluated binary operation reads left then right. Checked failure of either operand suppresses evaluation of remaining work. An optimizer may precompute a trap but must deliver it only if and when the source evaluation reaches it.

| Example expression in the proposed surface | Derivation |
|---|---|
| `-2147483648 + -1` | L−1 is below L. Valid literals, runtime R001. |
| `-2147483648 / 1` | Exact quotient L, within range. |
| `-2147483648 / -1` | Mathematical +2147483648 exceeds H, runtime R001. |
| `-1 / 2` | Truncation toward zero gives 0. |
| `60 / 5 / 3` vs `60 / (5 / 3)` | (60/5)/3 = 4. The parenthesized divisor truncates to 1, yielding 60. |
| `if false then 1 / 0 else 8` | Both arms have I32. Runtime chooses 8. Replacing the right operand of the division with true would give a static G005. |

## Alternatives and commitments

Fixed signed width bounds storage and makes boundary tests portable, but requires checks. Arbitrary precision changes overflow semantics and introduces variable allocation cost. Native-width integers simplify access to host operations but vary between targets. Wrapping fixed-width arithmetic is inexpensive and predictable when explicitly specified, but silently changes results for readers expecting exact arithmetic. Recommend checked I32 provisionally for one scalar proof. The stable public numeric model is a founder decision. Changing it later affects parsing of literals, canonical operation types, optimization legality, diagnostic stages and conformance cases. See the [decision package](../decisions/SYL-003-founder-decisions.md).
