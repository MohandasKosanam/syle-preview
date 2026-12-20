# Genesis specification cases

**PROPOSED sources and expectations.** Every row is SPECIFIED. CONDITIONAL means the expectation assumes founder adoption of the referenced profile. BLOCKED_PENDING_DECISION identifies a future fixture outside the closed proof grammar. These are specifications for future conformance work.

## Reading a case

Each code span contains a complete UTF-8 source. Decode the displayed escapes \n, \r and \t as LF, CR and tab. The empty code span in T-040 is represented by the label **zero bytes**. Add no implicit newline. All rows inherit D-01 (bytes), D-02 (line grammar), D-09 (entry/result), D-10 (failure channels) and D-11 (diagnostic contract) in addition to their listed decisions.

* **OK n** means compile, run, yield n, emit its decimal ASCII spelling and LF on stdout, emit zero bytes on stderr and exit 0.
* **STATIC code** means compile-time rejection with that primary category and source span, unsuccessful compiler status and no new executable.
* **RUN code** means successful compilation followed by native failure, empty stdout, the given code plus LF on stderr and exit 1.
* T-001 through T-007 and T-052 through T-053 each have two complete sources. Compare their typed projections before optimization, original-source locations separately and complete observations. Both programs must satisfy the stated outcome. The remaining rows are individual cases.

See the [semantic rules](../../specification/INITIAL-SEMANTICS.md), [decision docket](../../specification/decisions/SYL-002-decision-docket.md), [equivalence framework](../../specification/SEMANTIC-EQUIVALENCE.md) and [diagnostic catalog](../../specification/DIAGNOSTICS.md).


## Surface-equivalence pairs

| Case | Source bytes (escaped) | Expected | Requirements | Decisions | Why this case matters | Status / applicability |
|---|---|---|---|---|---|---|
| T-001 | `Let left be 7.\nLet right be 5.\nLet total be left plus right.\nYield if total exceeds 10 then total else 0.` **and** `Let left = 7.\nLet right = 5.\nLet total = left + right.\nYield if total > 10 then total else 0.` | OK 12 · acceptance projection | SYL-LANG-003, SYL-COMP-002, SYL-GRAM-002, SYL-EXEC-001 | D-04, D-06, D-07, D-08, D-09 | Three alias substitutions preserve every typed operation and binding reference. | SPECIFIED / CONDITIONAL |
| T-002 | `Let x be 10.\nYield x.` **and** `Let x = 10.\nYield x.` | OK 10 · Bind then Ref | SYL-LANG-003, SYL-MEM-001 | D-04, D-08 | Both forms introduce a fresh scalar. | SPECIFIED / CONDITIONAL |
| T-003 | `Yield 3 plus 4.` **and** `Yield 3 + 4.` | OK 7 · AddChecked(I(3),I(4)) | SYL-LANG-003, SYL-COMP-002 | D-05, D-06, D-08 | Word and symbol preserve operand order. | SPECIFIED / CONDITIONAL |
| T-004 | `Yield if 2 exceeds 2 then 7 else 9.` **and** `Yield if 2 > 2 then 7 else 9.` | OK 9 · If with Gt | SYL-LANG-003, SYL-EXEC-001 | D-07, D-08 | Equality at the threshold takes the false arm in each form. | SPECIFIED / CONDITIONAL |
| T-005 | `Yield (8 plus 4) / 3.` **and** `Yield (8 + 4) / 3.` | OK 4 · DivChecked of the grouped sum | SYL-LANG-003, SYL-COMP-002 | D-06, D-08 | Normalization must retain the grouping inside the division. | SPECIFIED / CONDITIONAL |
| T-006 | `Yield if true then 1 plus 2 else 1 / 0.` **and** `Yield if true then 1 + 2 else 1 / 0.` | OK 3 · If with unevaluated DivChecked | SYL-LANG-003, SYL-EXEC-001 | D-06, D-07, D-08, D-10 | Branch normalization must preserve the unchosen failing operation. | SPECIFIED / CONDITIONAL |
| T-007 | `Let top be 2147483647.\nYield top plus 1.` **and** `Let top = 2147483647.\nYield top + 1.` | RUN R001 · checked addition | SYL-LANG-003, SYL-EXEC-001 | D-04, D-05, D-06, D-08, D-10 | Both accepted spellings have the same first runtime failure. | SPECIFIED / CONDITIONAL |

## Accepted programs and boundaries

| Case | Source bytes (escaped) | Expected | Requirements | Decisions | Why this case matters | Status / applicability |
|---|---|---|---|---|---|---|
| T-008 | `Yield 2 + 9 / 3.` | OK 5 | SYL-EXEC-001 | D-06 | Division binds tighter than addition. | SPECIFIED / CONDITIONAL |
| T-009 | `Yield 8 / 4 / 2.` | OK 1 | SYL-EXEC-001 | D-06 | Division groups left. | SPECIFIED / CONDITIONAL |
| T-010 | `Yield -7 / 2.` | OK -3 | SYL-EXEC-001 | D-05, D-06 | Signed division truncates toward zero. | SPECIFIED / CONDITIONAL |
| T-011 | `Yield -2147483648.` | OK -2147483648 | SYL-MEM-001, SYL-EXEC-001 | D-05, D-09 | Signed literal includes the minimum endpoint. | SPECIFIED / CONDITIONAL |
| T-012 | `Yield 2147483647.` | OK 2147483647 | SYL-MEM-001, SYL-EXEC-001 | D-05, D-09 | Maximum integer reaches the host intact. | SPECIFIED / CONDITIONAL |
| T-013 | `Yield -0.` | OK 0 | SYL-MEM-001, SYL-EXEC-001 | D-05, D-09 | Negative zero formats as decimal zero. | SPECIFIED / CONDITIONAL |
| T-014 | `Let flag = true == false.\nYield if flag then 8 else 6.` | OK 6 | SYL-MEM-001, SYL-EXEC-001 | D-04, D-07 | Inferred Bool binding and equality. | SPECIFIED / CONDITIONAL |
| T-015 | `Let x = 9.\nLet X = 4.\nYield X.` | OK 4 | SYL-GRAM-003, SYL-GRAM-002 | D-03, D-04 | Case-distinct names resolve independently. | SPECIFIED / CONDITIONAL |
| T-016 | `\tLet  x\tbe 1. \n\n Yield x.\t` | OK 1 | SYL-GRAM-001, SYL-GRAM-002 | D-01, D-02, D-04 | Horizontal spacing and blank lines do not create statements. | SPECIFIED / CONDITIONAL |
| T-017 | `Let x = 7.\r\nYield x.\r\n` | OK 7 | SYL-GRAM-001, SYL-EXEC-001 | D-01, D-02, D-04 | CRLF input still produces LF-only output. | SPECIFIED / CONDITIONAL |
| T-018 | `Let x = 7.\nYield x.\n` | OK 7 | SYL-GRAM-001, SYL-EXEC-001 | D-01, D-02, D-04 | LF counterpart to the preceding Windows fixture. | SPECIFIED / CONDITIONAL |
| T-019 | `Let y = 2 plus 3.\nYield y.` | OK 5 on each of three fresh offline compilations | SYL-AI-001, SYL-GRAM-002, SYL-COMP-002 | D-04, D-06, D-08, D-09 | Compare ordered typed projection and observations across all runs, with no model or network. | SPECIFIED / CONDITIONAL |
| T-020 | `Yield if false then 1 / 0 else if true then 3 else 4.` | OK 3 | SYL-EXEC-001, SYL-MEM-001 | D-06, D-07, D-10 | Nested conditionals select one arm per evaluated condition. | SPECIFIED / CONDITIONAL |
| T-021 | `Let _v2 = 2.\nYield if _v2 == 2 then _v2 else 0.` | OK 2 | SYL-MEM-001, SYL-EXEC-001 | D-03, D-04, D-07 | Underscore, digit suffix, integer equality and name reuse. | SPECIFIED / CONDITIONAL |

## Static rejections

| Case | Source bytes (escaped) | Expected | Requirements | Decisions | Why this case matters | Status / applicability |
|---|---|---|---|---|---|---|
| T-022 | `Yield absent.` | STATIC G001 | SYL-GRAM-003, SYL-GRAM-002 | D-03, D-04 | Unknown name has no binding. | SPECIFIED / CONDITIONAL |
| T-023 | `Let x = x.\nYield x.` | STATIC G001 | SYL-GRAM-003, SYL-GRAM-002 | D-04 | A binding is invisible in its own initializer. | SPECIFIED / CONDITIONAL |
| T-024 | `Let x = y.\nLet y = 1.\nYield x.` | STATIC G001 | SYL-GRAM-003, SYL-GRAM-002 | D-04 | A later name cannot satisfy a forward reference. | SPECIFIED / CONDITIONAL |
| T-025 | `Let x be 1.\nLet x = 1.\nYield x.` | STATIC G009 | SYL-GRAM-003, SYL-GRAM-002 | D-04, D-08 | Both spellings share one declaration scope. | SPECIFIED / CONDITIONAL |
| T-026 | `Yield 01.` | STATIC G008 | SYL-GRAM-001, SYL-MEM-001 | D-05 | Leading zero is outside decimal syntax. | SPECIFIED / CONDITIONAL |
| T-027 | `Yield 12x.` | STATIC G008 | SYL-GRAM-001, SYL-MEM-001 | D-03, D-05 | Digit-led malformed token stays one invalid literal. | SPECIFIED / CONDITIONAL |
| T-028 | `Yield 2147483648.` | STATIC G008 | SYL-MEM-001 | D-05 | Literal exceeds the maximum before execution. | SPECIFIED / CONDITIONAL |
| T-029 | `Yield -2147483649.` | STATIC G008 | SYL-MEM-001 | D-05 | Literal below the minimum. | SPECIFIED / CONDITIONAL |
| T-030 | `Yield if false then 2147483648 else 1.` | STATIC G008 | SYL-MEM-001, SYL-EXEC-001 | D-05, D-07 | Static range rules also apply to the unselected arm. | SPECIFIED / CONDITIONAL |
| T-031 | `Yield true + 1.` | STATIC G005 | SYL-MEM-001 | D-06, D-07 | Arithmetic has no Bool conversion. | SPECIFIED / CONDITIONAL |
| T-032 | `Yield if 1 then 2 else 0.` | STATIC G005 | SYL-MEM-001 | D-07 | Condition must have Bool type. | SPECIFIED / CONDITIONAL |
| T-033 | `Yield if true then 1 else false.` | STATIC G005 | SYL-MEM-001 | D-07 | Both arms must have one type even when the condition is constant. | SPECIFIED / CONDITIONAL |
| T-034 | `Yield true.` | STATIC G005 | SYL-MEM-001, SYL-EXEC-001 | D-07, D-09 | The result adapter admits I32. | SPECIFIED / CONDITIONAL |
| T-035 | `Display 7.` | STATIC G002 | SYL-GRAM-001, SYL-GRAM-002 | D-02, D-08 | Unsupported instruction has no production. | SPECIFIED / CONDITIONAL |
| T-036 | `Yield 1 + .` | STATIC G004 | SYL-GRAM-001, SYL-GRAM-002 | D-02, D-06 | Missing right operand. | SPECIFIED / CONDITIONAL |
| T-037 | `Let x = 1.\nLet y = 2.\nYield it.` | STATIC G012 | SYL-GRAM-003, SYL-GRAM-002 | D-03, D-04, D-08 | Two plausible antecedents are present. Implicit reference is forbidden, so neither is chosen. | SPECIFIED / CONDITIONAL |
| T-038 | `Let x = 1. Yield x.` | STATIC G010 | SYL-GRAM-001 | D-02 | A period cannot introduce another statement on the same line. | SPECIFIED / CONDITIONAL |
| T-039 | `Yield 1` | STATIC G010 | SYL-GRAM-001 | D-02 | Missing terminal period even at EOF. | SPECIFIED / CONDITIONAL |
| T-040 | **zero bytes** | STATIC G011 | SYL-GRAM-001, SYL-EXEC-001 | D-02, D-09 | Zero bytes lack a final yield. | SPECIFIED / CONDITIONAL |
| T-041 | `Yield π.` | STATIC G007 | SYL-GRAM-001, SYL-PROP-003 | D-01 | Unexpected Unicode character points into the original bytes. | SPECIFIED / CONDITIONAL |
| T-042 | `Yield 1.\r` | STATIC G007 | SYL-GRAM-001 | D-01 | Bare carriage return is invalid. | SPECIFIED / CONDITIONAL |
| T-043 | `Let plus = 1.\nYield 1.` | STATIC G013 | SYL-GRAM-001, SYL-GRAM-002 | D-03, D-08 | Reserved operator word cannot name a value. | SPECIFIED / CONDITIONAL |
| T-044 | `Yield (1 2).` | STATIC G006 | SYL-GRAM-001 | D-02, D-06 | Unexpected second atom where closing parenthesis is required. | SPECIFIED / CONDITIONAL |
| T-045 | `Let x = 1.\nx = 2.\nYield x.` | STATIC G002 | SYL-GRAM-003, SYL-GRAM-002 | D-04, D-08 | A standalone assignment is outside the statement grammar. | SPECIFIED / CONDITIONAL |
| T-046 | `Yield if true then 1 else missing.` | STATIC G001 | SYL-GRAM-003, SYL-MEM-001 | D-04, D-07 | Lazy execution never suppresses static resolution. | SPECIFIED / CONDITIONAL |

## Runtime failures and deferred grammar conflict

| Case | Source bytes (escaped) | Expected | Requirements | Decisions | Why this case matters | Status / applicability |
|---|---|---|---|---|---|---|
| T-047 | `Yield 1 / 0.` | RUN R002 | SYL-EXEC-001 | D-06, D-10 | A well-typed constant expression fails during execution. | SPECIFIED / CONDITIONAL |
| T-048 | `Yield -2147483648 / -1.` | RUN R001 | SYL-EXEC-001 | D-05, D-06, D-10 | The division result exceeds I32 range. | SPECIFIED / CONDITIONAL |
| T-049 | `Yield (1 / 0) + (2147483647 + 1).` | RUN R002 | SYL-EXEC-001 | D-06, D-10 | The left operand fails first. | SPECIFIED / CONDITIONAL |
| T-050 | `Let x = 2147483647 + 1.\nYield 0.` | RUN R001 | SYL-EXEC-001 | D-04, D-06, D-10 | An unused binding still evaluates its initializer. | SPECIFIED / CONDITIONAL |
| T-051 | `Let a = 1.\nLet b = 2.\nYield if a near b then 1 else 0.` | STATIC G003 under the future use-site fixture below | SYL-GRAM-004, SYL-GRAM-002 | D-07, D-08, D-11, D-13 | Exercises genuinely distinct surviving readings, if future rules allow overlapping active extensions. | SPECIFIED / BLOCKED_PENDING_DECISION |

**Future use-site fixture.** For T-051 only, hypothetically import two grammar extensions that recognize the same infix phrase “a near b”. One maps it to Gt(a,b), the other to Gt(b,a). Both have valid I32 operands and Bool result. If the edition admits both active rules and checks overlap at use, the distinct meanings require G003 regardless of import order. If overlaps must instead fail at activation, replace this fixture with an import-conflict case after approval. Under the closed v0.0.1 grammar the word near is an unexpected token (G006). This future case is excluded from the prototype pass gate.

## Acceptance-program threshold variants

| Case | Source bytes (escaped) | Expected | Requirements | Decisions | Why this case matters | Status / applicability |
|---|---|---|---|---|---|---|
| T-052 | `Let left be 7.\nLet right be 3.\nLet total be left plus right.\nYield if total exceeds 10 then total else 0.` **and** `Let left = 7.\nLet right = 3.\nLet total = left + right.\nYield if total > 10 then total else 0.` | OK 0 · both complete programs at the threshold | SYL-LANG-003, SYL-EXEC-001, SYL-COMP-002 | D-04, D-06, D-07, D-08, D-09 | Check the false arm at the threshold under both spellings. | SPECIFIED / CONDITIONAL |
| T-053 | `Let left be 7.\nLet right be 2.\nLet total be left plus right.\nYield if total exceeds 10 then total else 0.` **and** `Let left = 7.\nLet right = 2.\nLet total = left + right.\nYield if total > 10 then total else 0.` | OK 0 · both complete programs below the threshold | SYL-LANG-003, SYL-EXEC-001, SYL-COMP-002 | D-04, D-06, D-07, D-08, D-09 | Check the false arm below the threshold under both spellings. | SPECIFIED / CONDITIONAL |
