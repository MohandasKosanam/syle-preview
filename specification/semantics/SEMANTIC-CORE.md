# DRAFT · Genesis semantic core

For founder review under SYL-003. All rules and examples below are conditional on the [decision package](../decisions/SYL-003-founder-decisions.md). The proof targets one closed scalar source unit. SYL-LANG-002, SYL-COMP-002 and SYL-EXEC-001 require independently specified meaning, portable lowering and sequential observation.

## Nine boundaries

| Layer | Input → output | Responsibility and invariant |
|---|---|---|
| 1. Source representation | File bytes → decoded unit and location map | Validate encoding, preserve original byte spans and physical boundaries. |
| 2. Surface syntax | Decoded unit → admitted tokens/forms | Choose the declared profile. Identify keywords, operators, punctuation and lines under its rules. |
| 3. Parsed syntax | Surface tokens → source-oriented structures | Determine grouping, conditional nesting and declaration forms. Preserve the source occurrences. |
| 4. Name and context resolution | Parsed structures + declared scope → resolved references | Attach each use to a visible binder. Retain distinct legal readings only when needed. |
| 5. Canonical semantics | Resolved structures → candidate operations | Map aliases to a small ordered term language. Preserve operand order, lazy arms, effects and origins. |
| 6. Type validation | Candidate operations + type environment → typed meaning or error | Infer/check every operand and both branches. Only well-typed distinct readings are eligible for final selection. |
| 7. Ownership and safety validation | Typed meaning → safe program under this profile | Verify only by-value scalars, no storage addresses, transfers or arbitrary host services. Checked arithmetic remains an execution obligation. |
| 8. Compiler IR | Validated meaning → backend-independent lowering | Represent necessary control flow, values, checks and adapter calls. Validate lowering against meaning. A graph layout, SSA convention and serialization are engineering choices. |
| 9. Backend execution | IR → native artifact → observations | Preserve checked arithmetic, first failure, conditional control flow and exact result protocol on the selected host. Backend choice is open. |

These are logical contracts. A frontend may fuse passes or filter candidates with type constraints as long as the accepted meaning and required diagnostics agree. An untyped candidate does not establish equivalence. The review notation below describes behavior, independent of compiler IR layout.

## Judgments and operations

In the notation below Γ maps binder identities to types, and ρ maps initialized binder identities to values. Γ ⊢ e : T means e has type T. Evaluation of a well-typed expression yields a value or the first fault it encounters. I32 and Bool are distinct. For binary operations evaluate the left operand first, propagate a fault immediately, then evaluate the right. All operations inherit failure from evaluated children. Static invalidity precludes code generation even in unreachable arms. Symbols and operation names in this table are **formal notation**.

| Operation and purpose | Inputs → output, validity and failure | Order, effects, relations and example | Trace |
|---|---|---|---|
| I(n) · integer literal | Valid signed decimal of mathematical value n in range → I32 n. Reject malformed/out-of-range source with G008. | Pure, no runtime fault. I(-3) supplies an operand to AddChecked. | SYL-MEM-001 · D-05 |
| B(v) · boolean literal | true or false → Bool v. Other identifiers undergo name resolution. No implicit numeric Bool. | Pure, no runtime fault. B(false) can select an If arm. | SYL-MEM-001 · D-07 |
| Ref(b) · read | Previously introduced b in Γ → ρ(b) of type Γ(b). Unresolved source name gives G001. | Pure scalar copy. A missing store entry for a validated binder would be an implementation defect. Ref(b0) reads the value of the first Bind. | SYL-GRAM-003, SYL-MEM-002 · D-03, D-04 |
| Bind(b,e) · declaration | Fresh b and typed e → extended Γ and, on evaluation success, extended ρ. Duplicate source name gives G009. | Evaluate e using the prior environment. On failure stop without introducing b. No external effect. Bind(b0,I(3)) makes 3 available to later Ref(b0). | SYL-MEM-001, SYL-EXEC-001 · D-04 |
| AddChecked(a,b) · addition | I32 × I32 → I32 when the mathematical sum fits. Invalid operands G005. Otherwise runtime overflow R001. | Pure apart from failure. AddChecked(I(-2),I(3)) yields 1. | SYL-MEM-001, SYL-EXEC-001 · D-05, D-06 |
| DivChecked(a,b) · quotient | I32 × I32 → I32, truncating toward zero. Invalid operands G005. Zero divisor R002. Out-of-range quotient R001. | Pure apart from failure. DivChecked(I(5),I(-2)) yields −2. Guard both exceptional inputs before any unsafe target instruction. | SYL-MEM-001, SYL-EXEC-001 · D-06, D-10 |
| Gt(a,b) · signed ordering | I32 × I32 → Bool. Any Bool operand gives G005. | Pure after evaluating operands. Gt(I(-1),I(-2)) yields true. | SYL-LANG-003, SYL-MEM-001 · D-07, D-08 |
| Eq(a,b) · equality | T × T → Bool for T in {I32, Bool}. Mixed types give G005. | Pure after evaluating operands. Eq(B(false),B(false)) yields true. | SYL-MEM-001 · D-07 |
| If(c,t,f) · selection | Bool condition and equally typed arms → common type. Validate all three expressions. Invalid types give G005. | Evaluate c once, then only t if true, otherwise f. If(B(true),I(4),DivChecked(I(1),I(0))) yields 4. | SYL-EXEC-001, SYL-MEM-001 · D-07, D-10 |
| Seq(bindings, yield) · program | Zero or more ordered Bind operations followed by one final Yield. Missing, extra or nonfinal Yield gives G011 for otherwise well-formed lines. | Begin with empty environments. Evaluate all initializers, even unused ones, then Yield. Stop at first fault. Seq([],Yield(I(0))) completes with zero. | SYL-GRAM-001, SYL-EXEC-001 · D-02, D-04, D-09 |
| Yield(e) · completion | Final e must be I32. Bool result gives G005. On success return its value to the executable adapter, on fault return the fault. | No source I/O. The adapter alone emits bytes. Yield(I(-7)) leads to stdout bytes 2D 37 0A, empty stderr and status 0. | SYL-EXEC-001, SYL-SEC-001 · D-09, D-10 |

For any valid Γ and matching ρ, structural induction gives a unique value of the inferred type or a specified fault: literal/ref cases are determined, binary rules fix operand order, If picks one arm, and Seq extends the environment only after successful evaluation. This argument applies to finite well-formed scalar programs with adequate host resources. It establishes no general termination or resource-safety result for future loops, recursion or foreign code.

## Extension constraints and costly commitments

| Future obligation | Constraint to preserve now |
|---|---|
| Ownership, inferred borrowing, explicit control, collections | Scalar reads copy by value. Generalize reads by type before adding owned collections. Specify moves, borrows, bounds, cleanup and escape before exposing resource-bearing values. SYL-MEM-002. |
| Functions, recursion and modules | Identities are scoped to their unit. Add frames, parameter modes, export identities and visibility rules before interpreting a reference across calls or units. SYL-GRAM-003. |
| Grammar extensions, multilingual surfaces | Keep word spellings in the surface profile. Version the vocabulary and import set. Multiple forms map to the same language operations only under formal rules. SYL-GRAM-004, SYL-LANG-005, SYL-STD-003. |
| FFI and capabilities | Keep the result adapter a narrow host boundary. Foreign code needs representation, lifetime, failure and trust contracts. Native calls may require explicit trust or isolation. SYL-INTEROP-001, SYL-INTEROP-002, SYL-SEC-001, SYL-SEC-002. |
| Dependency-driven, reactive and event-driven execution | Keep semantic data dependencies and visible effects distinguishable. A scheduler must gain explicit rules for ordering, mutation and failure before it may reorder work. SYL-EXEC-002. |
| Multiple backends, self-hosting and independent compilers | Public operations and conformance observations must suffice to reproduce a computation without Rust-specific behavior. Keep the bootstrap seed, IR choice and target ABI independent of source editions. SYL-COMP-005, SYL-STD-001, SYL-STD-004, SYL-STD-005. |
| Optional AI interfaces | Keep extension services optional, explicit and outside core resolution. Compilation and execution of core programs must work offline with no model. SYL-AI-001, SYL-AI-002. |

Numeric overflow, conditional strictness, observable ordering, public names, keyword reservations and output bytes are expensive to change once programs rely on them. Binder storage, parser choice and IR layout remain replaceable. See the [normalization relation](NORMALIZATION-AND-EQUIVALENCE.md) and [semantic cases](../../tests/specification/SEMANTIC-CONFORMANCE-CASES.md).
