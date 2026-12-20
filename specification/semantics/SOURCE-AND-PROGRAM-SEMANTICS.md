# DRAFT · Source and program semantics

This draft elaborates D-01 through D-04 and D-09. Use the exact productions and reserved-word list in the [proposed source grammar](../INITIAL-SEMANTICS.md). The examples are provisional. Requirements include SYL-LANG-001, SYL-LANG-004, SYL-GRAM-001, SYL-GRAM-003 and SYL-EXEC-001.

## From bytes to a unit

1. Read one .syl unit as strict UTF-8. Reject a BOM, malformed byte sequence, non-ASCII scalar or forbidden control with G007. Printable ASCII is eligible for tokenization. Only space, tab, LF and CRLF have whitespace roles. A bare CR is invalid. No normalization or case folding occurs.
2. Treat CRLF as one physical boundary while preserving both source bytes for offsets. EOF may terminate the final line. Ignore blank lines and leading/trailing spaces and tabs. Indentation has no nesting role. A blank line does not open a paragraph scope. Comments, paragraph grouping, nested blocks and line continuations have no production in the proof profile.
3. Read a whole word before checking the exact-case keyword set. The two-character equality operator has priority over a single equals sign. Use lower-case English words only where the grammar declares them. For example, Let is reserved and let can be a name. There are no contextual keywords in this profile. Introducing one later needs a version and scope policy.
4. Each nonblank line must be exactly one statement ending in one period. Extra text after a completed statement cannot silently become a second statement. Candidate refinement for D-05/D-11: recognize a contiguous decimal-looking numeric run such as 1.5 as one malformed numeric candidate (G008); a period immediately followed by line end or horizontal whitespace remains a statement terminator. This affects diagnostics on invalid input. The follow-up spelling 1. followed by a second statement on the same line still gives G010. See the verification warning.
5. Validate every line and the whole unit before code generation. One final top-level Yield is required, including when there are no declarations. Each Let line precedes it. A unit with a valid Yield followed by another individually well-formed statement has invalid program shape (G011). Syntax errors in a line are diagnosed before validating whole-unit shape.

## Scope transition

Start with an empty mapping S from exact source names to binder identities. A name is a non-reserved ASCII identifier matching `[A-Za-z_][A-Za-z0-9_]*`. For `Let x be e.` and `Let x = e.`, resolve e using S. Only a valid fresh declaration extends S with x mapped to the next identity. The matching type environment holds the initializer's inferred type. A reference must resolve to an earlier identity in this unit. Another file, blank line, indentation change or unrelated environment variable cannot introduce or hide that name.

Duplicates are rejected even if both initializers have identical values. Standalone assignment has no statement production. The first profile has immutable bindings and one scope, so it offers no legal shadowing or mutation. Proposed conventions for inputs with multiple independent errors are in [Semantic diagnostics](SEMANTIC-DIAGNOSTICS.md). The language's brevity goal favors using a small vocabulary and explicit names. Removing a word is worthwhile only when the resulting grammar keeps declaration and update distinguishable.

## Top-level observation

Execution starts at the first statement with an empty scalar environment. A compiled unit executes its binding initializers in source order and delivers one I32 yield or the first arithmetic fault. In a host with writable captured streams, success emits the minimal decimal ASCII result and LF, empty stderr and process status 0. Failure emits empty stdout, the runtime code and LF on stderr and status 1. There is no source function return, user-controlled process exit, general print or implicit “last result”. Failure by the launcher or a broken output stream is a host observation failure outside these language fixtures. An earlier executable left on disk is never evidence for a rejected compilation.

Whole source-unit rules are deliberately narrower than the obligations for paragraphs, blocks, modules and explicit ownership controls. D-12 governs that staging. The [core](SEMANTIC-CORE.md) specifies the entry and exit operations independently of how a future compiler builds an executable.
