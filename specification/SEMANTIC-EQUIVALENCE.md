# Comparing proposed surface forms

**PROPOSED · D-03 through D-10.** Compare a small typed representation after name resolution and before optimization. The purpose is to test specific grammar aliases in the [candidate profile](INITIAL-SEMANTICS.md). It requires no machine learning or general proof of program equivalence. Requirements include SYL-LANG-002, SYL-LANG-003, SYL-GRAM-002, SYL-MEM-001, SYL-COMP-002, SYL-EXEC-001 and SYL-PROP-003.

## Projection used for review

| Review notation | Meaning |
|---|---|
| I(n), B(v) | In-range I32 literal or Bool literal. |
| Bind(b, e), Ref(b) | Introduce a fresh binding with the inferred type of e, or read a specific preceding binding. Number binders in declaration order within the unit. |
| AddChecked(a,b), DivChecked(a,b) | Left-to-right checked I32 arithmetic, including specified failures. |
| Gt(a,b), Eq(a,b) | I32 ordering or same-type equality, producing Bool. Operand types remain part of the comparison. |
| If(c,t,f) | Evaluate Bool c, then exactly one arm. The arms have one common static type. |
| Yield(e) | Complete once with an I32 value observed through the result adapter. |

The ordered Bind sequence and final Yield are the whole representation needed here. A compiler may use blocks and branches internally. The notation specifies a projection reviewers can compare across implementations. It imposes no serialized IR, node layout, optimizer or ABI.

## Worked equivalences and limits

In the same fresh scope, `Let x be 10.` and `Let x = 10.` each check the initializer first, introduce the same binding ordinal, and produce Bind(b0,I(10)). A later `x = 10.` has no grammar production. Repeating either declaration produces a duplicate-name error. Erasing the word Let before checking the declaration context would lose a semantic distinction.

`left plus right` and `left + right` share AddChecked only if the names resolve to the corresponding I32 binders. The same applies to `exceeds` and `>` for Gt. Erase parentheses only after they have determined the tree. Preserve operand order, checked arithmetic and conditional branch boundaries. Two different expressions can both yield 12 while computing differently. Matching output provides one observation, never a proof of identical structure.

## Comparison procedure for a future compiler

1. Fix the source profile, declared scope and input bytes. Parse and statically validate each complete source independently. For each accepted source retain a map from operation and operand occurrences to original source spans. Reject unauthorized aliases and implicit references.
2. Project the typed operations into the sequence above, label binders consistently and compare operations, operand types, referenced binders, order, branch structure and effect boundaries. Exclude formatting and span coordinates from structural equality. Check the span map separately against each original spelling.
3. Lower each program to target-independent IR. Verify that control flow skips the unchosen arm and that overflow and divide-by-zero checks precede use of invalid results. Compare the pre-optimization semantics and the resulting native observations. A compiler may erase an unchosen arm in later optimization if all specified static checks and effects are preserved.
4. Compare stdout and stderr bytes, status and the first runtime failure. For rejected forms compare diagnostic category and the implicated original token, allowing different source coordinates. Re-run with the same contextual inputs to detect unstable resolution. The [case catalog](../tests/specification/GENESIS-TEST-CASES.md) specifies paired inputs and common expectations.

Reordering or reassociating checked additions is outside this equivalence relation. For example, adding one to maximum I32 before adding negative one fails, while grouping the latter two operands first yields maximum I32. Comparing only mathematical sums would miss this distinction.
