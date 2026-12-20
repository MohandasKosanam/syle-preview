# Genesis acceptance proposal

**SYL-002 · PROPOSED · founder decision pending.** Every Syle spelling, semantic rule, milestone assignment and expected observation in this package is a candidate. The confirmed requirements retain their status in the [master register](../REQUIREMENTS.md). The foundation audit lists proposed corrections.

## The v0.0.1 program

Compute a sum once, bind it to a name, compare it with a threshold and choose a result. The true arm reads the sum again. This exercises binding identity and control flow even if a future optimizer folds the entire computation. Neither program reads external inputs.

**Primary .syl source — PROPOSED**

~~~text
Let left be 7.
Let right be 5.
Let total be left plus right.
Yield if total exceeds 10 then total else 0.
~~~

**Equivalent .syl source — PROPOSED**

~~~text
Let left = 7.
Let right = 5.
Let total = left + right.
Yield if total > 10 then total else 0.
~~~

**Expected typed meaning before optimization** (illustrative notation)

~~~text
Bind(b0, I(7))
Bind(b1, I(5))
Bind(b2, AddChecked(Ref(b0), Ref(b1)))
Yield(If(Gt(Ref(b2), I(10)), Ref(b2), I(0)))
~~~

Here b0, b1 and b2 hold I32 values. Gt produces Bool. If evaluates its condition once and only the chosen I32 arm. Each occurrence of Ref resolves to a specific earlier declaration. The two binding delimiters introduce fresh names, and each pair of operator spellings maps to one typed operation with the same order and failure behavior. Only the source spans differ. See the [equivalence rules](SEMANTIC-EQUIVALENCE.md).

**Observation.** 7 + 5 gives 12, and 12 exceeds 10. The semantic yield value is 12. The proposed executable adapter encodes it as stdout bytes `31 32 0A` (hex), with empty stderr and process status 0. Yield completes the top-level program. Functions come later. The only success effect visible to the host is the adapter's result record and successful exit. See the [semantic profile](INITIAL-SEMANTICS.md).

## Evidence required for v0.0.1

1. On a provisioned host with networking disabled and no model or foreign language toolchain required by the source, compile each complete program from .syl through the Rust frontend, typed analysis, backend-independent IR and an established native backend. Record host, compiler build, backend and invocation. A linked executable must run outside the compiler. Backend adoption is a separate decision.
2. Inspect each pre-optimization typed projection against the four operations above. Require identical binding references, types, ordering and branch behavior, with locations mapping back to each file. An identical printed answer alone cannot detect a wrong lowering.
3. Observe the exact output, status and empty stderr for both forms. Repeat with right set to 3 (threshold equality) and 2 (below threshold). Both variants must emit `0\n` and exit 0. Repeat clean compilations with identical inputs and compare meanings and required diagnostics.
4. Run every applicable approved case in the [specification corpus](../tests/specification/GENESIS-TEST-CASES.md), including static rejections and failing native programs. Record outcomes and explain every deferred case. Review the operations admitted by the profile for safety and authority. Record stage baselines using the measurement protocol.

Trace to SYL-LANG-002, SYL-LANG-003, SYL-AI-001, SYL-GRAM-002, SYL-MEM-001, SYL-EXEC-001, SYL-COMP-001, SYL-COMP-002, SYL-COMP-003, SYL-SEC-001 and SYL-PROP-002.

## Proposed Genesis release progression

| Release | Capability | Evidence to exit |
|---|---|---|
| v0.0.1 · Compiler proof | One native target, one source unit, immutable scalars, closed English and symbolic forms, one result channel. | Meet all four gates above. |
| v0.0.2 · Core programming | Variables with explicit mutation, basic types and annotations, arithmetic, logical operations, conditions and loops. | Approve assignment, block, order and loop rules. Run a bounded counter program with zero, one and many iterations, checking its result and rejected type/scope errors. |
| v0.0.3 · Human expression | Expand equivalent sentence structures and mathematical notation. Admit limited context within explicit scope. | Give each new form a typed equivalence pair. Demonstrate unique resolution, unresolved ambiguity and a scope edit that cannot affect the answer. |
| v0.0.4 · Composition | Functions, basic collections, modules and essential runtime services. | Compile a two-module program that passes a collection to a function. Verify result, module visibility, collection bounds, lifetime and cleanup cases, and grants/denials for any new host service. |
| v0.1.0 · Initial usable product | Integrate all preceding capabilities into a documented, tested, offline language. Publish the supported syntax, errors, core services, examples and compatibility boundary. | From a clean provisioned host, follow the published guide offline to build and run a multi-module collection-processing example with a loop, function and equivalent surfaces. Pass the approved cross-milestone corpus, publish limits and stage baselines, and reproduce results from the release inputs. |

The progression is feasible if block and mutation rules precede loops, and the collection ownership contract precedes the first collection API. Introduce explicit, restricted ownership or copying for those collections if approved. Broad borrowing inference, unrestricted extensions, comprehensive FFI, reactive and event scheduling, additional production backends and self-hosting retain their long-term requirements. The edition and compatibility policy needs a decision before publishing stable interfaces. Version assignments and the full product boundary require founder approval in the [decision docket](decisions/SYL-002-decision-docket.md).
