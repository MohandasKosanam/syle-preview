# DRAFT · Context and name resolution

SYL-GRAM-001, SYL-GRAM-002 and SYL-GRAM-003 require deterministic interpretation under explicit scope. D-03, D-04 and D-08 restrict the proof to one ordered scope and a closed grammar. D-13 defers rules for combining grammar extensions.

## Resolution inputs and rule

The proof inputs are the source bytes, the selected proof profile, the current scope and earlier declarations. A symbol table is a finite mapping from a name to a binder identity. Treat it as a mathematical map; internal order and hash seed cannot influence a choice. Bindings are introduced only after their initializers have been checked. A reference is resolved by exact name. Renaming a declaration and every bound use consistently preserves their binding relationships inside a closed unit.

For a candidate expression, apply the declared grammar and precedence, resolve names, normalize recognized aliases, then apply type constraints in the enclosing context. Retain the distinct fully resolved typed meanings. Zero valid meanings requires a diagnostic explaining the failed rule. One distinct meaning permits acceptance if all other program checks pass. More than one distinct valid meaning requires an ambiguity diagnostic. Collapsing duplicate readings is sound only if their normalization agrees in operation, types, binders, order and effects. Distinct source origins remain available for explanation.

The closed grammar has disjoint statement starts, reserved conditional delimiters, explicit parentheses and non-chainable comparisons. For admitted words and tokens it does not require speculative search. A name's inferred type can validate an operand, but cannot make an invisible name visible. No AI, global repository search, most-recent-value rule, model confidence, registration order or undocumented tie-breaker participates.

## Distinctions that affect diagnostics

| Situation | Evidence | Proposed handling |
|---|---|---|
| Unsupported syntax | No admitted production recognizes a statement such as `Set x to 2.` | G002 for this unsupported start. Other malformed expressions use the appropriate parsing category. Never try free English paraphrases. |
| Syntactic ambiguity | More than one parse tree for the same tokens before resolution | Apply only specified precedence/grouping rules. If all remaining trees have one typed meaning they may converge. Distinct valid meanings require G003 when such contexts are admitted. |
| Name ambiguity | Multiple visible binders for one use under a future import policy | A duplicate local declaration is already G009. For imported candidates, await explicit visibility and qualification rules. Reject unresolved plurality. Never choose the most recently discovered file. |
| Semantic ambiguity | Two well-typed operations have different meanings for the same source under the same context | For a future overlapping phrase denoting either Gt(a,b) or Gt(b,a), retain both until formal constraints eliminate one. If both survive at use, proposed G003. |
| Type ambiguity | Several admissible type assignments remain for the same construct and imply distinct typed meanings | Future overloads may use an approved expected type or an explicit annotation. Otherwise reject. Genesis literals always determine their type. A wrong operand type is the existing G005. |
| Forbidden implicit reference | `it` is expressly reserved and has no value, even with one visible local | Reject with G012. There is no set of valid antecedents to rank. |

These distinctions identify the cause. D-13 remains open on when an extension conflict invalidates an entire import. A future candidate list must be scoped and bounded; its work and memory should be measured separately from the fixed grammar. When two hypothetical rules have different results but both fail the enclosing type constraint, there are zero well-typed interpretations. That is an error, but cannot establish a successful use-site ambiguity test.

The [normalization rules](NORMALIZATION-AND-EQUIVALENCE.md) define the equality used above. The [diagnostic contract](SEMANTIC-DIAGNOSTICS.md) keeps rejected instructions separate from runtime faults.
