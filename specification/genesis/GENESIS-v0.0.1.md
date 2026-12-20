# Genesis v0.0.1 · Current implementation specification

**Frozen Genesis language profile.** [ADR-0003](../../docs/decisions/ADR-0003-genesis-final-decisions.md) integrates the final founder answers with ADR-0002. This specification governs v0.0.1. Exact scanner spellings, optional punctuation and failure codes are scoped engineering conventions. Production backend adoption remains pending founder review.

## Milestone and release gates

**Approved** under FD-004-01: v0.0.1 is the end-to-end native compiler proof. v0.0.2 adds core constructs, v0.0.3 expands human-level expression, v0.0.4 introduces composition and v0.1.0 is the initial usable product. Core compilation and execution remain deterministic and offline, with no AI dependency. The Rust frontend must own the language semantics and lower to a backend-independent IR. No backend has been selected. See SYL-AI-001, SYL-COMP-001, SYL-COMP-002 and SYL-COMP-003.

**Proof gate, proposed evidence.** Compile and run the acceptance forms below and both threshold variants on a declared, provisioned native target. Inspect typed meanings and source origins before optimization. Check exact output bytes, channels, termination and phase of failure. Document the selected profile and backend evaluation, run all applicable approved cases offline, and account for every deferred or blocked future case. A 32-bit oracle can be specified without claiming a runnable 32-bit backend. The initial product has a separate gate for documented, tested, offline multi-module programs using core constructs, functions, collections and essential services.

## Source and scope

**Approved** under FD-004-02, FD-004-03, FD-004-07 and FD-004-09: supported statements may span physical lines, share a line and appear in free-form paragraphs. A formally defined binding context can create a name without a declaration keyword. Reading a name requires a visible earlier binding. No automatic value, pronoun resolution or open-ended English interpretation is permitted. The v0.0.1 grammar is closed.

**Current rules (FD-005-01, FD-005-02, FD-005-04).** Use the [EBNF](GRAMMAR.ebnf) and [lexical contract](LEXICAL-SPECIFICATION.md). The unit contains zero or more fresh bindings and one final integer Yield. After a complete binding expression, another binding or Yield can start immediately at a token boundary. One optional period may follow a complete statement. No separator can complete an unfinished operand or conditional. Equality is == inside expressions. A bare identifier in binding position must be followed by =. There are no standalone expression statements.

| Genesis source fragment | Name and state transition |
|---|---|
| `x = 10. Yield x.` | Resolve the initializer with an empty scope, infer target Int, introduce b0 named x, then read b0. Result 10. |
| `x = 10. x = 20. Yield x.` | Second binding conflicts with the first. G009. No write occurs. |
| `x = x + 1. Yield x.` | Initializer sees only the prior scope. Static G001 on the right-hand x. No uninitialized read. |
| `x = y + 1. Yield x.` | Missing y is a static error. Neither y nor a usable x is created. |
| `Let x be 10. Yield x.` | Same typed Bind and Ref as the successful bare form. Let x = 10. is a second explicit spelling. |
| `x = 1. Yield if x == 1 then x else 0.` | First equals introduces x. Double equals compares its value with 1 and returns Bool. |
| `x = 1. Let x be 2.` | Prefix of a unit with duplicate declaration. With a final Yield, the duplicate case is G009. A blank paragraph cannot shadow x. |

Resolve all reads and type-check the initializer in the prior scope. Publish a fresh binder identity only on successful static validation. In execution, append its value to the environment only after the initializer succeeds. Never use the stored value as the binder's identity. Every repeated binder is rejected. Mutation remains future work. A misspelled read fails. A fresh, valid left-hand identifier intentionally denotes a new binding; spelling similarity alone cannot distinguish a typo there. Future overlapping scopes, mutation and assignments need separate rules. Traces include SYL-GRAM-002, SYL-GRAM-003, SYL-MEM-001 and SYL-MEM-002.

## Target description and integer behavior

**Approved** under FD-004-04 and FD-004-05: choose the default integer for the compilation **target**. Reject an out-of-range source literal at compile time, even in an unselected branch. Arithmetic faults must occur only when evaluated. No silent wrap or automatic arbitrary-precision promotion is allowed.

**Target descriptor (FD-005-03).** For a supported target record its identity/ABI, pointer width, default integer width W and signedness, plus lowering information independently. The host runs the compiler. The target runs the emitted program. Pointer width describes address representation. The language's default integer width specifies its allowed values. Backend types/instructions implement that value set. ABI layout governs representation at external boundaries. None of these fields should be inferred from the host process's word size. A cross-build on a 64-bit Windows host for profile P32 uses P32 bounds throughout. Refuse an unspecified or unsupported target descriptor before validating literals; never silently fall back to the host.

For the two adopted profiles, explicitly map conventional 32-bit targets to signed W=32 (P32), conventional 64-bit targets to signed W=64 (P64). Pointer and integer widths happen to match in those two profiles. A target with unusual pointer width, ABI model or backend representation needs its own validated mapping. No target database, memory layout or ABI is frozen.

| Profile | L = −2^(W−1) | H = 2^(W−1)−1 | First rejected positive literal |
|---|---:|---:|---:|
| P32 | −2147483648 | 2147483647 | 2147483648 |
| P64 | −9223372036854775808 | 9223372036854775807 | 9223372036854775808 |

Source decimals denote mathematical integers. Genesis syntax allows an adjacent ASCII minus, no plus sign and no leading zero except zero. Interpret −0 as zero. Validate against [L,H] before narrowing, e.g. compare sign-specific digit strings or accumulate negatively with checks. Do not construct abs(L) in the signed target type. Int denotes Int(target) throughout the unit. A binding infers the type of its initializer. Bool has two values, distinct from integers. Equality takes like-typed scalars, ordering requires two Int values. No implicit conversion. Later explicitly sized types can use distinct type identities alongside the default type.

| Operation | Genesis numeric and execution rule |
|---|---|
| AddChecked(a,b) | Evaluate operands left to right. Compute the mathematical sum and return it when in [L,H]; otherwise signal runtime overflow R001, including a sum below L. |
| DivChecked(a,b) | Evaluate operands left to right. Zero divisor signals R002; L divided by −1 signals R001. Otherwise return signed quotient truncated toward zero. Guard exceptional inputs before native division. |
| Comparison and choice | Gt uses signed ordering. Eq compares equal-typed values. Under FD-004-06 both branches are statically checked, the guard must be Bool, and only the selected branch executes. Both branches must have the same type. |
| Program failure | Stop at the first evaluated fault, preserving FD-004-10. Runtime failure delivers no yield, empty stdout, ASCII R001 or R002 followed by LF on stderr, and status 1 (FD-005-05). Static rejection gives a failing compile with no new executable for that input. Host launch/write failure is distinct. |

For literal source 2147483648, P32 rejects at compilation and P64 admits the value. For 2147483647 + 1, P32 compiles then faults if reached; P64 yields 2147483648. For −2147483648 / −1, P32 faults and P64 yields 2147483648. For −9223372036854775808 / −1, P32 rejects the literal statically; P64 accepts the literal and faults only if the operation executes. A valid unchosen arithmetic fault is suppressed, but a statically invalid literal or branch type is still rejected. These differences belong to the declared target. IR, diagnostics, cache keys and performance comparisons must carry that target through the pipeline.

## Frozen acceptance sources

English paragraph:

~~~text
Let left be 7 Let right be 5 Let total be left plus right Yield if total exceeds 10 then total else 0
~~~

Symbolic paragraph:

~~~text
left = 7 right = 5 total = left + right Yield if total > 10 then total else 0
~~~

Multiline form:

~~~text
Let left be 7
Let right be 5

Let total be left
plus right

Yield if total exceeds 10
then total else 0
~~~

Mixed optional punctuation:

~~~text
Let left be 7. right = 5
total = left plus right
Yield if total > 10 then total else 0.
~~~

For each program, discard trivia only after mapping its original positions. Parse complete declarations and expression groups, resolve the same three fresh binders in order and validate the same target types. Canonical notation below is illustrative, before optimization.

~~~text
Bind(b0 : Int(T), Lit(7 : Int(T)))
Bind(b1 : Int(T), Lit(5 : Int(T)))
Bind(b2 : Int(T), AddChecked(Ref(b0), Ref(b1)))
Yield(If(Gt(Ref(b2), Lit(10 : Int(T))) : Bool, Ref(b2), Lit(0 : Int(T))))
~~~

Under each adopted target the sum is representable and strictly greater than 10. The semantic result is 12. Under FD-004-08 the executable adapter emits stdout bytes 31 32 0A (hex), zero stderr bytes and status 0, including on Windows. With right set to 3 or 2 the sum is 10 or 9, the comparison is false and stdout is 30 0A. The program result is independent of the decimal encoder. FD-004-11 uses provisional Yield for result delivery; general printing, generators and function returns remain separate future questions. Compare binders, operand types/order, branch structure, first faults, and host observations. Source spans legitimately differ between forms.

## Production architecture and freeze boundary

| Stage | Owned inputs and outputs |
|---|---|
| Source, lexer | The driver owns immutable bytes, a source ID and a line map. Tokens carry kinds and half-open byte ranges back into those bytes. |
| Parser | A deterministic token cursor builds grouped surface statements/expressions and occurrence spans. Only the grammar decides boundaries. No binder is created here. |
| Name resolution | A per-unit map assigns stable local binder IDs in declaration order. Resolve initializer reads before assigning the fresh binder to later statements. These IDs are provisional until the unit validates. Retain use/declaration origins. |
| Canonical meaning | Erase optional layout, binding introducer and operator aliases. Preserve ordered Bind, Ref, checked arithmetic, comparison kinds, conditional arms and final result. The next stage attaches validated types. |
| Target-aware validation | The selected target determines Int width. Validate literal magnitudes, operand/branch types, all scopes and scalar ownership constraints, even in unselected arms. Keep types distinct from source positions. |
| Syle IR | Lower validated operations to target-width integer instructions, explicit failure edges, control flow and the narrow result boundary. Keep observable evaluation order and first fault. No backend handles are stored upstream. |
| Native backend, object, linker | The backend owns ISA-specific values and object data. The linker consumes the object and runtime adapter for the declared ABI. The resulting executable implements the byte protocol without AI or networking. |

The proof needs neither a general constraint engine nor a public plugin host. Future resource-bearing values need ownership checks before lowering. Grammar extensions need edition-scoped activation before parsing, foreign adapters need explicit capabilities and lifetimes, and alternate targets need independent ABI lowering. None changes source ownership or the identity of existing binders. Include target/profile and edition in any later cache key.

The [conformance ledger](../../tests/specification/GENESIS-CONFORMANCE-BASELINE.md) is current. Experimental recognizer evidence and manually constructed backend input are recorded separately in the engineering report. Native backend adoption and production implementation require founder review. The v0.1.0 usable product retains its distinct release gate.
