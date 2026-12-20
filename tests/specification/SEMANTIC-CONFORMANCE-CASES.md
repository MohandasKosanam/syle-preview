# DRAFT · Additional semantic conformance cases

These 48 cases complement the [Genesis catalog](GENESIS-TEST-CASES.md). All are specifications. CONDITIONAL assumes approval of the referenced rules. BLOCKED_PENDING_DECISION identifies future formal inputs outside the proof corpus. The proof cases assume D-01, D-02, D-09, D-10 and D-11 for source and observation in addition to the listed decisions.

**Input conventions.** A full source ends at its last displayed character. Decode \n and \r as original LF and CR bytes. “expr e” stands for the complete source `Yield e.` and “guard c” for `Yield if c then 1 else 0.`. Raw hex gives exact file bytes. The two-unit case names the sources externally. Formal inputs describe a hypothetical context and require no parser or extension.

**Reading the oracle.** Decimal n means successful compilation, native yield n, stdout decimal ASCII and LF, empty stderr and exit 0. R001/R002 mean successful compilation followed by a fault, empty stdout, the indicated code and LF on stderr and exit 1. G codes mean compile-time rejection with no new runnable artifact. A dash means there is no validated complete projection. In structure cells a number or boolean abbreviates its typed literal, L/H denote minimum/maximum I32 and binder identifiers in value position abbreviate Ref. The named overflow and zeroDiv subexpressions denote the explicit failing additions and divisions in that row. Full source wrappers and identical surrounding operations may be omitted from the focus. The [operation signatures](../../specification/semantics/SEMANTIC-CORE.md) determine operand/result types.

## Equivalent pairs

For each pair both sources must project to the common structure, resolve the stated binders and have the same complete observation. Check source spans in each file independently.

| ID | Source or formal input | Expected typed structure (focus) | Expected observation | Requirement and decision trace | Rationale | Status |
|---|---|---|---|---|---|---|
| SC-001 | `Let gross be 9.\nYield gross.` **versus** `Let gross = 9.\nYield gross.` | `Bind(b0,9); Yield(b0)` | 9 | SYL-LANG-003, SYL-GRAM-003 · D-04, D-08 | Recognize fresh declarations and resolve both uses to the same ordinal. | CONDITIONAL |
| SC-002 | `Let q = -0.\nYield q.` **versus** `Let n be 0.\nYield n.` | `Bind(b0,0); Yield(b0)` | 0 | SYL-LANG-003, SYL-GRAM-003, SYL-MEM-001 · D-03, D-04, D-05, D-08 | Normalize signed zero and consistently rename a closed local. | CONDITIONAL |
| SC-003 | `expr 20 / 2 / 5` **versus** `expr (20 / 2) / 5` | `DivChecked(DivChecked(20,2),5)` | 2 | SYL-COMP-002, SYL-EXEC-001 · D-06 | Insert the left-associative grouping, then discard redundant parentheses. | CONDITIONAL |
| SC-004 | `expr if (true == false) then 2 else 3` **versus** `expr if true == false then 2 else 3` | `If(Eq(true,false),2,3)` | 3 | SYL-MEM-001, SYL-EXEC-001 · D-07 | Resolve Bool equality before selecting an I32 arm. | CONDITIONAL |
| SC-005 | `guard -3 exceeds -4` **versus** `guard -3 > -4` | `Gt(-3,-4)` | 1 | SYL-LANG-003, SYL-MEM-001 · D-05, D-07, D-08 | Map signed ordering aliases to one Bool operand of the wrapper. | CONDITIONAL |
| SC-006 | `Let a = 5.\nLet b = 2.\nYield a plus (b + 1).` **versus** `Let a = 5.\nLet b = 2.\nYield a + (b plus 1).` | `AddChecked(b0,AddChecked(b1,1))` | 8 | SYL-LANG-003, SYL-COMP-002, SYL-EXEC-001 · D-04, D-06, D-08 | Keep both binding references and normalize each operator occurrence. | CONDITIONAL |
| SC-007 | `expr if 8 exceeds 3 then -8 / 3 else 2` **versus** `expr if 8 > 3 then (-8 / 3) else 2` | `If(Gt(8,3),DivChecked(-8,3),2)` | -2 | SYL-LANG-003, SYL-EXEC-001 · D-05, D-06, D-07, D-08 | Preserve signed division in the true arm while removing redundant grouping. | CONDITIONAL |
| SC-008 | `Let a be 2.\nLet b be a.\nYield b.` **versus** `Let outer = 2.\nLet saved = outer.\nYield saved.` | `Bind(b0,2); Bind(b1,b0); Yield(b1)` | 2 | SYL-GRAM-003, SYL-MEM-002 · D-03, D-04, D-08 | Rename both binders and all uses, preserving the by-value read. | CONDITIONAL |
| SC-009 | `expr if false then 1 plus 8 else (3 plus 4)` **versus** `expr if false then (1 + 8) else 3 + 4` | `If(false,AddChecked(1,8),AddChecked(3,4))` | 7 | SYL-LANG-003, SYL-EXEC-001 · D-06, D-07, D-08 | Normalize both arms, including the one execution skips. | CONDITIONAL |
| SC-010 | `expr -2147483648 plus -1` **versus** `expr (-2147483648) + -1` | `AddChecked(-2147483648,-1)` | R001 | SYL-LANG-003, SYL-EXEC-001 · D-05, D-06, D-08, D-10 | Map two surfaces to the same below-minimum addition and fault. | CONDITIONAL |
| SC-011 | `Let Letx be 4.\nYield Letx plus Letx.` **versus** `Let Letx=4.\r\nYield Letx+Letx.` | `Bind(b0,4); Yield(AddChecked(b0,b0))` | 8 | SYL-LANG-003, SYL-GRAM-003, SYL-PROP-003 · D-01, D-02, D-03, D-04, D-08 | Tokenize the full identifier, preserve repeated uses, discard trivia only from the projection. | CONDITIONAL |
| SC-012 | `guard (1 plus 2) == 3` **versus** `guard (1 + 2) == 3` | `Eq(AddChecked(1,2),3)` | 1 | SYL-LANG-003, SYL-MEM-001 · D-06, D-07, D-08 | Type the sum I32 before resolving integer equality. | CONDITIONAL |

## Non-equivalent pairs

The two structures and observations are in source order. Equal outputs in selected rows deliberately test that a comparison preserves more than one observed value.

| ID | Source or formal input | Expected typed structure (focus) | Expected observation | Requirement and decision trace | Rationale | Status |
|---|---|---|---|---|---|---|
| SC-013 | `expr 2147483647 + 1 + -1` **versus** `expr 2147483647 + (1 + -1)` | `AddChecked(AddChecked(H,1),-1) / AddChecked(H,AddChecked(1,-1))` | R001 / 2147483647 | SYL-COMP-002, SYL-EXEC-001 · D-05, D-06, D-10 | Reassociation changes whether the intermediate sum fits. | CONDITIONAL |
| SC-014 | `expr (2147483647 + 1) + (1 / 0)` **versus** `expr (1 / 0) + (2147483647 + 1)` | `AddChecked(overflow,zeroDiv) / AddChecked(zeroDiv,overflow)` | R001 / R002 | SYL-EXEC-001 · D-06, D-10 | Swapping evaluated operands changes the first fault. | CONDITIONAL |
| SC-015 | `expr 60 / 5 / 3` **versus** `expr 60 / (5 / 3)` | `DivChecked(DivChecked(60,5),3) / DivChecked(60,DivChecked(5,3))` | 4 / 60 | SYL-EXEC-001 · D-06 | Truncation makes regrouping visible. | CONDITIONAL |
| SC-016 | `Let a = 7.\nLet b = 7.\nYield a.` **versus** `Let a = 7.\nLet b = 7.\nYield b.` | `Yield(b0) / Yield(b1)` | 7 / 7 | SYL-GRAM-003, SYL-COMP-002 · D-03, D-04, D-08 | Equal stored values do not erase distinct read sites and binding identities. | CONDITIONAL |
| SC-017 | `expr if false then 9 / 0 else 4` **versus** `Let tmp = 9 / 0.\nYield if false then tmp else 4.` | `If(false,DivChecked(9,0),4) / Bind(b0,DivChecked(9,0)); Yield(If(false,b0,4))` | 4 / R002 | SYL-EXEC-001 · D-04, D-07, D-10 | Hoisting a branch expression forces evaluation. | CONDITIONAL |
| SC-018 | `guard 3 == 3` **versus** `guard true == true` | `Eq(I(3),I(3)) / Eq(B(true),B(true))` | 1 / 1 | SYL-MEM-001, SYL-COMP-002 · D-07 | Same truth value, different operand types. | CONDITIONAL |

## Scope, types, boundaries, diagnostics and future contexts

| ID | Source or formal input | Expected typed structure (focus) | Expected observation | Requirement and decision trace | Rationale | Status |
|---|---|---|---|---|---|---|
| SC-019 | `Let let = -9.\nYield let.` | `Bind(b0,-9); Yield(b0)` | -9 | SYL-GRAM-003, SYL-GRAM-001 · D-03, D-04 | Exact-case keywords leave lower-case let available. | CONDITIONAL |
| SC-020 | `Let it = 4.\nYield 0.` | — | G013 | SYL-GRAM-002, SYL-GRAM-001 · D-03, D-08, D-11 | Reserved word in binder position has a declaration diagnostic. | CONDITIONAL |
| SC-021 | `expr it` | — | G012 | SYL-GRAM-003, SYL-GRAM-002 · D-03, D-08, D-11 | Reserved word in value position fails even with an empty scope. | CONDITIONAL |
| SC-022 | `Let value = 2.\n\nLet value = 3.\nYield value.` | — | G009 | SYL-GRAM-003 · D-02, D-04 | A blank line does not start a new scope. | CONDITIONAL |
| SC-023 | `Let x = 2.\n  Let x = 1.\nYield x.` | — | G009 | SYL-GRAM-003 · D-02, D-04 | Indentation cannot create a shadowing scope. | CONDITIONAL |
| SC-024 | `unit A: Let shared = 1.\nYield shared. and separately unit B: Yield shared.` | `A: Bind(b0,1); Yield(b0); B: —` | A yields 1; B rejects G001 | SYL-GRAM-003, SYL-GRAM-002 · D-03, D-04 | Compile the independent source units separately; directory adjacency does not import a name. | CONDITIONAL |
| SC-025 | `Let saved = 4.\nYield 1.\nLet later = 2.` | — | G011 | SYL-GRAM-001, SYL-EXEC-001 · D-02, D-09 | All lines parse, but entry has a nonfinal yield. | CONDITIONAL |
| SC-026 | `Yield 1.\nYield 2.` | — | G011 | SYL-GRAM-001, SYL-EXEC-001 · D-02, D-09 | Two completions violate the whole-unit rule. | CONDITIONAL |
| SC-027 | `Let usable = 4.` | — | G011 | SYL-GRAM-001, SYL-EXEC-001 · D-02, D-09 | Valid declaration alone lacks a completion. | CONDITIONAL |
| SC-028 | `expr -2147483648 / 1` | `DivChecked(L,1)` | -2147483648 | SYL-MEM-001, SYL-EXEC-001 · D-05, D-06 | Guard against implementations taking the absolute value of L in I32. | CONDITIONAL |
| SC-029 | `expr 2147483647 + -2147483648` | `AddChecked(H,L)` | -1 | SYL-MEM-001, SYL-EXEC-001 · D-05, D-06 | Opposite extrema sum within range. | CONDITIONAL |
| SC-030 | `expr -1 / 2` | `DivChecked(-1,2)` | 0 | SYL-MEM-001, SYL-EXEC-001 · D-05, D-06, D-09 | Truncating a negative fraction emits unsigned-looking decimal zero. | CONDITIONAL |
| SC-031 | `expr -2147483648 / -2147483648` | `DivChecked(L,L)` | 1 | SYL-MEM-001, SYL-EXEC-001 · D-05, D-06 | Both signed minima are legal operands here. | CONDITIONAL |
| SC-032 | `expr -2147483648 / 0` | `DivChecked(L,0)` | R002 | SYL-MEM-001, SYL-EXEC-001 · D-05, D-06, D-10 | Zero divisor determines the fault even for the minimum dividend. | CONDITIONAL |
| SC-033 | `expr 0 / -1` | `DivChecked(0,-1)` | 0 | SYL-MEM-001, SYL-EXEC-001 · D-05, D-06 | A divisor of minus one alone cannot trigger overflow. | CONDITIONAL |
| SC-034 | `expr if false then false / 2 else 9` | — | G005 | SYL-MEM-001, SYL-EXEC-001 · D-06, D-07 | The left operand of a division in a skipped arm still requires I32. | CONDITIONAL |
| SC-035 | `guard true > false` | — | G005 | SYL-MEM-001 · D-07 | Ordering lacks a Bool signature. | CONDITIONAL |
| SC-036 | `guard 1 == true` | — | G005 | SYL-MEM-001 · D-07 | Mixed input types cannot select an equality signature. | CONDITIONAL |
| SC-037 | `guard 3 > 2 > 1` | — | G006 | SYL-GRAM-001, SYL-GRAM-002 · D-06, D-07 | The second comparison is a syntax error before typing. | CONDITIONAL |
| SC-038 | `expr if (if true then false else true) then 9 else 6` | `If(If(true,false,true),9,6)` | 6 | SYL-MEM-001, SYL-EXEC-001 · D-07 | A parenthesized conditional can supply a Bool guard. | CONDITIONAL |
| SC-039 | `expr 5 + (if false then 1 / 0 else 7)` | `AddChecked(5,If(false,DivChecked(1,0),7))` | 12 | SYL-MEM-001, SYL-EXEC-001 · D-06, D-07, D-10 | Selective evaluation applies inside an arithmetic operand. | CONDITIONAL |
| SC-040 | `Let q = 2.\r\nYield Q.` | — | G001 at [18,19) | SYL-GRAM-003, SYL-PROP-003 · D-01, D-03, D-04, D-11 | A CRLF consumes two original bytes before the wrong-case use. | CONDITIONAL |
| SC-041 | `raw hex 59 69 65 6C 64 20 C0 AF 2E` | — | G007 at first invalid byte, offset 6 | SYL-GRAM-001, SYL-PROP-003 · D-01, D-11 | An invalid UTF-8 lead byte fails before syntax or name lookup. | CONDITIONAL |
| SC-042 | `raw hex EF BB BF 59 69 65 6C 64 20 30 2E` | — | G007 at offset 0 | SYL-GRAM-001, SYL-PROP-003 · D-01, D-11 | A valid UTF-8 BOM is excluded by the proposed profile. | CONDITIONAL |
| SC-043 | `expr 1.5` | — | G008 at numeric spelling 1.5 | SYL-GRAM-001, SYL-MEM-001 · D-02, D-05, D-11 | Tests the provisional fractional-token diagnostic refinement. | CONDITIONAL |
| SC-044 | `Let value = 8.\nvalue = value + 1.\nYield value.` | — | G002 | SYL-GRAM-003, SYL-GRAM-002 · D-04, D-08 | A would-be update lacks a statement production. | CONDITIONAL |
| SC-045 | `formal: two visible imported binders named n; both I32, no qualification or priority` | — | reject unresolved name ambiguity if such imports can coexist; no fixed code | SYL-GRAM-004, SYL-GRAM-002 · D-04, D-08, D-13 | Different declaration identities survive a type constraint. | BLOCKED_PENDING_DECISION |
| SC-046 | `formal: two admitted parses resolve to the identical typed AddChecked(I(1),I(2)) with the same ordering and effects` | `AddChecked(1,2)` | one distinct meaning; value 3 if both rules are active | SYL-GRAM-004, SYL-GRAM-002 · D-08, D-13 | Syntactic plurality alone need not mean distinct semantics. | BLOCKED_PENDING_DECISION |
| SC-047 | `formal: two admitted near operators yield Gt(b0,b1) and Gt(b1,b0), both Bool; surrounding Yield requires I32` | — | reject for no type-valid complete reading; candidate G005 if rules active | SYL-GRAM-004, SYL-GRAM-002 · D-07, D-08, D-13 | An enclosing constraint eliminates both meanings. | BLOCKED_PENDING_DECISION |
| SC-048 | `formal: two future scalar type assignments fit one expression; no contextual constraint selects one` | — | reject unresolved type ambiguity; diagnostic code deferred | SYL-GRAM-002, SYL-MEM-001 · D-07, D-08, D-13 | Do not choose by enumeration order or machine word size. | BLOCKED_PENDING_DECISION |

The [numeric rules](../../specification/semantics/TYPES-AND-NUMERIC-SEMANTICS.md), [resolution framework](../../specification/semantics/CONTEXT-AND-NAME-RESOLUTION.md) and [diagnostic contract](../../specification/semantics/SEMANTIC-DIAGNOSTICS.md) define the classifications. Multiple-error primary ordering and host I/O failure are outside these fixtures.
