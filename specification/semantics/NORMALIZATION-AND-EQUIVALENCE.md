# DRAFT · Normalization and equivalence

Under D-03 through D-10, define a conformance relation on two independently valid, closed proof units. Number local binders in declaration order. Resolve uses to their identities, construct operations, attach types, and retain child order, branch boundaries, checked failure policy, ordered initializers and final yield. Erase only spelling and location metadata for the structural comparison. Equality of the two resulting typed sequences is the proposed normalization criterion. The criterion is sufficient for identical specified execution on functioning hosts. It is intentionally narrower than mathematical or observational equivalence of arbitrary programs. SYL-LANG-002, SYL-LANG-003, SYL-COMP-002 and SYL-EXEC-001 motivate this boundary.

## Worked normalization steps

| Source fragments under the same profile | Parse and resolve | Common checked meaning |
|---|---|---|
| `Let gross be 9.` and `Let gross = 9.` | Both are declaration productions. Check the initializer in the old scope, allocate fresh b0, infer I32. | Bind(b0,I(9)). A later gross reads Ref(b0) in either form. |
| `a plus (b + 1)` and `a + (b plus 1)` | Resolve a→b0 and b→b1, both I32. Parse the inner addition first in both forms. Select AddChecked for each alias. | AddChecked(Ref(b0),AddChecked(Ref(b1),I(1))). |
| `if a exceeds b then a else b` and `if a > b then a else b` | Resolve both names; both orderings produce a Bool test. Keep the arms ordered and lazy. | If(Gt(Ref(b0),Ref(b1)),Ref(b0),Ref(b1)). |
| `Let q = -0.` and `Let n be 0.` followed by Yield of the respective name | Fold each literal to mathematical zero. Give both binders ordinal b0 within their own closed units. Resolve both uses to b0. | Seq([Bind(b0,I(0))],Yield(Ref(b0))). This does not rename a public export or a free variable. |
| `(20 / 2) / 5` and `20 / 2 / 5` | Left associativity puts the first division in the left child of the second in both trees. Validate three I32 literals. | DivChecked(DivChecked(I(20),I(2)),I(5)). |
| `if (true == false) then 2 else 3` and `if true == false then 2 else 3` | Parse the same condition. Eq compares two Bool operands. Discard parentheses after grouping, retain both arms. | If(Eq(B(true),B(false)),I(2),I(3)). |

For the complete Genesis programs the delimiter substitutions create the same three binding identities, the two addition spellings produce the same checked addition, and the two ordering spellings produce the same Gt condition. Both then yield the chosen I32. Use the [acceptance projection](../GENESIS-ACCEPTANCE.md) as the four-step witness. The [new paired cases](../../tests/specification/SEMANTIC-CONFORMANCE-CASES.md) give the respective normalization steps and expected observations for each additional example.

## Counterexamples and metadata

- Replacing (H + 1) + (−1) with H + (1 + (−1)) changes the first observable outcome from R001 to H. H denotes maximum I32 in this explanation.
- Exchanging the operands in an addition can exchange the first failure even if addition of two already-computed integers is commutative.
- Yield of literal 3 and Yield of 1 plus 2 have identical output but different typed operations. Constant folding is a later optimization and supplies no alias rule.
- In a closed unit with two equal-valued binders, referencing the first versus the second changes binding identity. Renaming only the use can therefore change the projection even if it prints the same digit.
- Eagerly computing both arms of a conditional may turn a skipped division by zero into a failure. Both branches remain statically checked.

Keep an occurrence-to-origin relation alongside the typed sequence. Preserve the enclosing expression, operand spans, use sites and declaration locations where applicable, including the spelling of an operator that was normalized away. Different occurrences of one binder or constant keep separate original spans. A correct diagnostic for a rejected alias can have different coordinates while pointing to the same offending role. Two rejected programs sharing G005 provide diagnostic consistency evidence only. They have no validated typed projection to compare.

Supporting checks include SYL-PROP-003 for source origins and SYL-STD-004 for independent conformance. This draft creates no obligation to persist an internal tree or expose a compiler-specific object layout.
