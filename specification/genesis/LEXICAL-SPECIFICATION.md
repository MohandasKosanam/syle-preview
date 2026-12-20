# Genesis v0.0.1 · Lexical and diagnostic specification

**Authority.** FD-005-01 through FD-005-05 and the compatible FD-004 decisions govern the profile in [ADR-0003](../../docs/decisions/ADR-0003-genesis-final-decisions.md). The following scanner and diagnostic conventions apply to Genesis.

## Byte stream and tokens

1. Decode strict UTF-8, retaining original byte offsets. Genesis repertoire: printable ASCII, space, horizontal tab, LF and CRLF. Reject BOM, malformed UTF-8, bare CR, non-ASCII and other controls with G007. No case folding or Unicode normalization. LF and CRLF separate tokens exactly like spaces; a blank line is another separator. Words or signed literals cannot be split across separators. No special token represents a line, paragraph or indentation level.
2. Read the maximal ASCII word beginning with a letter or underscore, followed by any letters, digits or underscores. Reserve exactly `Let Yield be plus exceeds if then else true false it`. Other words are IDENT. Recognition is case-sensitive. `Letx` is one identifier. There are no contextual keywords in this edition. A reserved word in a binder slot gives G013. In statement-start position a reserved word immediately followed by the single equals token is also an invalid implicit binder. An operator that continues a pending expression retains its grammatical role. As a value, reserved `it` gives G012. No pronoun denotes a value.
3. From an ASCII digit (or ASCII minus immediately followed by a digit), consume an optional sign and a maximal digit run. If the next two bytes are a period and a digit, consume that period and the next maximal digit run, then issue G008 spanning the entire malformed numeric candidate including an adjacent sign. Otherwise consume any contiguous ASCII word suffix and reject it with G008. A plain digit run is valid decimal only if it is zero or starts with 1–9. Check its signed mathematical value against the chosen target before generation. Never parse the positive magnitude of the minimum into the same signed type. Compare digits against sign-specific limits or accumulate with checked negative arithmetic. A separated minus has no standalone operator role.
4. Match `==` before `=`. Punctuation tokens are `.`, `(`, `)`, `+`, `/`, `>`, `=`, `==`. Every reserved spelling except error-only `it` has a grammar role. Comments and escapes have no productions. Unrecognized printable punctuation is an unexpected token (G006); two slashes are two division tokens, never a comment. Unsupported Unicode symbols such as × can be explored in v0.0.3 with editioned aliases. The mathematical surface already uses formal symbolic operators.
5. Skip trailing trivia and emit EOF exactly once. EOF ends a complete final Yield with or without a period. EOF inside an incomplete expression remains an error. Report an empty unit as G011. The scanner need only look one byte beyond a period to distinguish a decimal-looking token from a terminator.

| Bytes displayed as source | Tokenization or failure |
|---|---|
| `7.` | INTEGER(7), period. |
| `1.5.` | G008 over bytes [0,3). The final period lies outside the diagnostic span. |
| `-1.5.` | G008 over [0,4). |
| `7.x = 3.` | INTEGER(7), period, IDENT(x), equals, INTEGER(3), period. Whitespace after a terminator is optional. |
| `7. 5.` | Two integers and two terminators. A standalone numeric statement still has no grammar rule. |
| `1\n5` | Two integer tokens. A line break never concatenates them into 15. |

## Statement boundaries and diagnostics

A period optionally follows a grammatically complete binding or final Yield. In its absence, the grammar accepts a complete binding expression followed by Let, Yield or an identifier starting the next binding. A valid bare binding requires = after its identifier. No punctuation may intervene inside an unfinished expression. `x = 1 y = 2 Yield x` is valid. `x = 1 + y = 2 Yield x` first consumes y as the required operand, then rejects the misplaced equals token. Maximal tokens prevent `10y` from splitting into an integer and binder. `x == 1` is not a binding. A newline never terminates an incomplete expression. Repeated periods, arbitrary connecting words and standalone expression statements are rejected.

| Code | Trigger and phase |
|---|---|
| G001 / G009 | Static resolution: missing earlier name / duplicate fresh binding. Include original declaration as a related span for duplicates. |
| G002 / G006 | Static syntax: unsupported statement start / unexpected or misplaced token. A bare unknown instruction such as Display 7. gives G002. IDENT followed by == in binder position gives G006. An invalid implicit left-hand side creates no binding. |
| G003 | Future, two distinct complete typed meanings survive in one admitted scope. Demonstrate Bool-reading ambiguity inside a conditional guard. An Int-required Yield with only Bool readings has zero surviving meanings. No overlap test activates an extension in v0.0.1. |
| G004 / G010 / G011 | Static syntax/shape: missing operand; invalid boundary punctuation (e.g. two periods); missing, extra or nonfinal Yield. Two statements on one line separated by a period are valid. |
| G005 | Static typing: invalid operand, non-Bool guard, mismatched branch types (highlight the conditional expression) or unsupported result type. |
| G007 / G008 | Static source/literal error: invalid bytes or repertoire; malformed decimal or target-out-of-range literal. Include target profile and allowed interval for range failure. FD-004-12 fixes the span for 1.5. |
| G012 / G013 | FD-004-12 requires G012 for it in value position and G013 for it in binder position. G013 also covers other reserved binders. |
| R001 / R002 | Reached arithmetic overflow (including signed division overflow) / division by zero. The failed executable emits empty stdout and exactly R001 or R002 plus LF on stderr, then exits 1. |

Each static diagnostic should carry code, severity, phase, file, half-open original byte span, human message and excerpt, with optional related locations and suggestions. Coordinates below are one-based, with tab one column and CRLF one break. Preserve both start and end coordinates for multiline spans. Bytes remain authoritative on invalid encoding. Suggested edits never change source.

Example structured diagnostic for `x = 1.\r\nYield if\r\n x then 2 else 0.` (escapes decoded). Highlight the bad guard x and attach the containing conditional as a multiline related span.

~~~json
{"code":"G005","severity":"error","phase":"typing","file":"sample.syl","span":{"startByte":19,"endByte":20,"start":[3,2],"end":[3,3]},"excerpt":" x then 2 else 0.","message":"The condition requires Bool; x has the target integer type.","related":[{"startByte":14,"endByte":34,"start":[2,7],"end":[3,17],"label":"conditional expression"}]}
~~~

Single-error fixtures require the indicated category. Multiple-error ordering and recovery limits remain engineering proposals. Recovery is optional. Stop after a primary error or synchronize at a grammatical statement start, optional period or EOF. Consume input on each retry. Never use recovery to accept a malformed program. See [parser design](PARSER-DESIGN.md) and the [current baseline](../../tests/specification/GENESIS-CONFORMANCE-BASELINE.md).
