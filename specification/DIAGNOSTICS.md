# Genesis diagnostic proposal

**PROPOSED · D-08, D-10, D-11.** Categories serve the [case catalog](../tests/specification/GENESIS-TEST-CASES.md) and SYL-GRAM-002, SYL-MEM-001 and SYL-PROP-003. Preserve a code's meaning once published. Reserve retired codes. Each static record carries code, severity, phase, file, original half-open byte range, a human explanation and excerpt. Render one-based line and column for readers. Count Unicode scalar positions for decodable text, treating a tab as one column and CRLF as one line break. Use the original byte offset for invalid UTF-8. An end-of-input span may be empty. A secondary span may identify a prior binding. Suggestions are optional text requiring a programmer decision.

## Proposed static categories and example messages

Every row has severity **error**. A highlighted substring identifies the primary source span. Examples are independent. Messages may be localized without changing the category.

| Code | Phase and category | Source excerpt and primary span | Explanation or optional suggestion |
|---|---|---|---|
| G001 | Resolution · unknown identifier | `Yield total.` → total | No earlier binding named total is visible here. Check the name or declare it before use. |
| G002 | Parsing · unsupported sentence | `Display 7.` → Display | The profile admits a declaration or a final Yield at the start of a statement. |
| G003 | Resolution · ambiguous instruction | Future grammar fixture `Yield a near b.` → a near b | Two active rules assign distinct valid meanings. Identify both rules and their origins. Ask for explicit qualification if available. This category requires competing meanings. The closed proof grammar rejects this spelling during parsing. |
| G004 | Parsing · incomplete expression | `Yield 1 + .` → period | Addition requires a right operand at this point. |
| G005 | Typing · incompatible types | `Yield true + 1.` → true | Addition requires I32. Its left operand is Bool. |
| G006 | Parsing · unexpected token | `Yield (1 2).` → 2 | Expected the closing parenthesis after 1. |
| G007 | Scanning · invalid source bytes/character | UTF-8 BOM or π in `Yield π.` | Show the original byte range and the unsupported character or encoding error. |
| G008 | Scanning/static validation · invalid integer | `Yield 01.` → 01 | Explain the decimal spelling rule or allowed I32 range. |
| G009 | Resolution · duplicate name | Second `Let x = 2.` → x | A binding named x already exists. Include its declaration as a secondary span. |
| G010 | Parsing · statement boundary | `Yield 2` → end of line | Expected a final period. For two statements on one line, point to the start of the second. |
| G011 | Structural validation · program shape | Empty file → offset zero | A program requires exactly one final Yield. |
| G012 | Resolution · implicit reference | `Yield it.` → it | This profile requires an explicit name or expression. No rule selects an antecedent. |
| G013 | Parsing · invalid declaration name | `Let plus = 2.` → plus | A reserved word cannot introduce a binding. |

**Proposed structured record** for the first example, with no final newline. Bytes 6 through 10 spell total. A renderer can underline those five bytes and show the explanation alongside the original line.

~~~json
{"code":"G001","severity":"error","phase":"resolution","file":"example.syl","span":{"startByte":6,"endByte":11,"line":1,"column":7},"excerpt":"Yield total.","message":"No earlier binding named total is visible here.","suggestions":["Check the name or declare it before use."]}
~~~

**Deterministic classification.** Validate encoding first. Within a well-encoded statement, diagnose malformed literals and illegal characters at scanning, then parse form/boundaries, validate the program shape, resolve names and check types. Use G002 for an unsupported statement start, G004 for a missing operand, G010 for a missing period or extra statement after it, and G006 for other misplaced tokens. Give G012 priority when reserved it appears as a value. A well-formed declaration using a reserved word as its name is G013. Conformance fixtures isolate one primary error. Additional diagnostics must not conceal or contradict it.

**Runtime adapter.** R001 denotes checked arithmetic overflow. R002 denotes division by zero. A well-typed program can compile and then produce either code. The failed process emits exactly the code and LF on stderr, exits 1 and produces empty stdout. The runtime bytes are deliberately short. Rich static diagnostic records and source excerpts come from the compiler. See the [execution contract](INITIAL-SEMANTICS.md).
