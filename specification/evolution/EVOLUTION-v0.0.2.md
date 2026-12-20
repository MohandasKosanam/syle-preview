# Evolution v0.0.2 development increment

[Decision authority](../../docs/decisions/ADR-0006-strategic-language-evolution.md) · [Complete grammar](GRAMMAR.ebnf) · [Frozen base](../genesis/GENESIS-v0.0.1.md)

Select with `syle check --edition evolution file.syl` or `syle build --edition evolution file.syl -o file.exe`. Omitting the selector or specifying `genesis` uses Genesis. CLI package version and default remain at the Genesis release. Target switches retain their meanings.

Outside quoted literals use Genesis byte encoding, ASCII identifiers, trivia, decimal and optional single period conventions. Reserve the additional whole words Set, to, minus, times, divided, by, modulo, equals, not, and, or only in Evolution. Rename colliding identifiers before opting in. Symbols take the longest available token. A prefix minus touching digits forms a signed literal including its sign, even at the signed minimum; a separated minus negates an independently range-checked operand. Infix minus is subtraction regardless of spacing. Decimal leading zeros and fractional literals are invalid. Repeated prefixes and nested expressions have bounded depth. Infix arithmetic and logical chains fold left. Comparisons do not chain. Statement starters terminate complete expressions; whitespace and optional periods have no effect on binding identity.

Each fresh declaration introduces one identity after checking its initializer. A Set reads the current state, evaluates its RHS once, and replaces the named value only upon success. The identity and inferred type persist. Undefined names, duplicate declarations, type changes and non-integer final yields are static errors.

Arithmetic uses the selected signed P32 or P64 range, evaluated left to right. Addition, subtraction, multiplication and negation overflow fault R001. Division truncates toward zero; minimum / -1 faults R001. Remainder has the dividend's sign when nonzero, including minimum % -1 = 0. A zero divisor faults R002 for either operator. Equality and inequality accept two values of the same scalar type. Ordering requires two integers. No truthiness or coercion. Both spellings of NOT bind below comparisons. AND binds above OR. Logic requires Bool; name resolution and typing inspect both operands. Only the selected conditional branch and necessary logical RHS execute. The IR normalizes AND to a conditional with false as its alternative and OR to a conditional with true as its first arm. Both preserve left-to-right effects, source origins and faults.

A successful native Yield prints one decimal integer and LF, empty stderr, exit 0. Evaluated arithmetic faults emit the code and LF on stderr and exit 1. Stdout retains any earlier Display output. Compile errors retain Genesis structured diagnostic fields and original source offsets. P32 has frontend and test-observer support. The native backend targets Windows x86-64 P64. Bindings can hold Int, Bool, owned Text, owned scalar arrays, nominal scalar records and [concrete tagged values](#optional-values-and-typed-results).

## Controlled-English comparisons

Evolution accepts `is equal to` for `==`, `is not equal to` for `!=`, `is greater than` for `>`, `is less than` for `<`, `is at least` for `>=` and `is at most` for `<=`. These are exact-case operator phrases with ordinary trivia between the words. After a complete left arithmetic sum, match one whole phrase and parse the right arithmetic sum. The operator span covers its first through last word. The comparison is non-associative. An unparenthesized chain using any combination of English and symbolic operators is invalid.

The comparison precedence and types are shared by all spellings. Arithmetic binds tighter than the comparisons. Boolean NOT binds below them, then AND, then OR, in decreasing precedence. AND and OR fold left and short-circuit. Equality and inequality require two Ints or two Bools. Ordering requires two Ints. A selected comparison evaluates its operands left to right and returns Bool, with the existing faults and effects. All ordinary comparison contexts accept the phrases, including guards, function arguments, collection filters and match arms.

The phrases introduce no reserved words. For example, `is=2 Yield if is is equal to 2 then 1 else 0` yields `1`. The complete `whether word is a palindrome` atom retains its meaning and can be compared in `whether word is a palindrome is equal to true`. Decision and compatibility rules

## Controlled-English integer updates

`Increase identifier by expression` and `Decrease identifier by expression` assign to an existing mutable Int binding. At a statement boundary the exact uppercase opener selects this form only when one target token precedes the exact word `by` and that target token is not an assignment token. An immediate assignment token selects the existing bare binding production. Unsupported instructions without the update prefix retain their existing diagnostic. The target must be a single name. Field and index targets use their separate Set productions. The amount is an entire Int expression, so `Increase total by x + y` and `Decrease total by x - y` mean `Set total to total + (x + y)` and `Set total to total - (x - y)`, respectively.

Check target identity, visibility and mutability under the Set rules. At execution read the target first, evaluate the amount once and apply the same checked addition or subtraction. Commit only on success. A fault propagates with its ordinary cleanup and preserves completed effects. These forms use the existing target-width arithmetic and update operations. Decision and canonical operations

## Structured statements and scopes

`If expression then statements [else statements] End if` evaluates a Bool guard once. Execute the selected branch in order. `While expression do statements End while` tests a Bool before each iteration, including the first, using the latest state. Either branch and the loop body may be empty. A true empty loop can run forever. There is no production execution fuel. Both branches, every guard and every body receive static validation.

Each branch and loop body has its own lexical child scope. A fresh declaration becomes visible after its initializer. A visible name cannot be redeclared. Siblings may independently declare the same spelling. Set changes the visible binding, preserves its type, and becomes observable only after a successful RHS. Values at a join come from the executed path. Every iteration re-executes local initializers while retaining outer updates. A local name cannot escape, even from an always-selected branch. Its value may transfer to an outer binding. Yield is permitted exactly once at the root, as the final integer result.

The new exact-case words `If`, `While`, `End`, `do` and `while` remain names in identifier positions. A contextual word immediately followed by a single assignment token is an IDENT, ignoring trivia. In other positions its spelling is available both to identifier productions and the exact structural production at that position. Thus `While=2 While While>0 do Set While to While-1 End while Yield While` is defined. Existing lowercase `if`, `then` and `else` retain their roles. Statement headers and else take no period. A single optional period can follow a completed statement, including the final word of a block. Layout is independent of nesting. Up to 48 open statement blocks are supported, separately from the expression nesting budget. Decision and IR invariants

### Counted repetition

`Repeat expression do {statement} End repeat` accepts zero or more body statements and one optional period after `End repeat`. The header has no period. At a statement boundary, exact-case `Repeat` selects this form unless a single assignment token follows it immediately, ignoring trivia. These words retain their use in identifier positions. The `do` delimiter leaves `times` available for multiplication in the count.

Check the count as Int and statically check the entire body, even for a known nonpositive count. Evaluate the count once, including its effects and temporary cleanup, before entering the body scope. A count fault starts no iteration. A positive count schedules that many iterations. Zero and negative counts skip the body. Every iteration gets fresh local bindings and preserves eligible updates to outer bindings. The count's effects on owner availability apply even when no iteration runs. Check any continuing loop-back state against entry after the count, using the existing loop ownership invariant. Clean up live body locals in rank order after each completed iteration. A controlled fault preserves completed output, uses ordinary fault cleanup and stops subsequent iterations.

The counter is private and decreases after cleanup on ordinary fallthrough or a [structured continuation](#structured-loop-transfers). Each decrement starts from a positive value and fits in the selected signed Int range, including when the initial count is the maximum. The existing statement nesting, 64-parameter, 128-active-call, 3,072-byte applicable frame and 1 MiB stack-reserve limits apply. A [structured function return](#structured-function-returns) can end an invocation during a repetition. No wall-clock execution limit applies. Scope, ambiguity witness and IR contract

### Structured loop transfers

Opt-in Evolution accepts the complete statements `Exit loop` and `Continue loop` with the exact case shown, ordinary trivia between the words and one optional trailing period. The words retain their identifier uses. An assignment token immediately after `loop`, ignoring trivia, prevents selection of the phrase. A complete phrase in statement position outside an eligible loop fails G011 at the span from its first word through `loop`. Genesis retains its G002 behavior for the standalone phrases.

Each transfer targets the nearest lexically enclosing statement `While`, `Repeat` or `For each` in the same root or function body. Nested statement If branches can transfer to that loop. The grammar provides only the unqualified phrases. Collect, Count and Sum are expression traversals and cannot supply a target.

Both statements abandon the rest of the current iteration. Drain owners and nested accesses in the scopes left by the transfer using the existing ranked cleanup rules. `Exit loop` resumes at the statement following the target and ends its For each loan, if present, exactly once through the ordinary loop exit. A suspended parent access becomes available once that loan ends, subject to any other active restrictions. `Continue loop` preserves the target's traversal loan. While next tests its guard. Repeat consumes the current iteration through its normal counter transition. For each advances the traversal index once. Each next iteration that runs has fresh local bindings and contextual associations. Enclosing loops, live enclosing accesses and the current invocation's parameters keep their ordinary lifetimes.

Check every syntactically present statement, including a suffix after an unconditional transfer. An unreachable transfer contributes no state to a reachable destination. A reachable Continue must satisfy the loop's ownership back-edge invariant, including the pre-guard state for While. A reachable Exit projects to the bindings visible outside the target loop and joins the ordinary completion states, including the zero-iteration or false-guard path where applicable. A possibly moved owner requires a successful Set before it can be used, borrowed or moved. Conflicting live accesses reject under the existing rules. Return and controlled faults retain their defined destinations and cleanup. [Static availability](#static-availability) · Decision and typed IR contract

## Deterministic contextual references

### Compute and result snapshots

```syl
Compute 125 * 8 End compute
Compute the result - 100 End compute
Display the result
Yield 0
```

In opt-in Evolution, `Compute expression End compute` accepts one complete expression and one optional period after the delimiter. At a statement boundary the exact uppercase `Compute` opens the statement unless a single assignment token follows immediately, ignoring trivia. `End compute` uses the exact casing shown. The words retain their ordinary identifier uses. The sample has expected stdout `900\n0\n`, empty stderr and exit 0.

Check the expression in its existing context and require Int or Bool. Evaluate it once when the statement executes. Successful evaluation initializes a fresh hidden, immutable scalar binding in the current lexical frame. A fault follows the ordinary failure and cleanup rules. The binding consumes no owned value by virtue of being contextual. Its initializer retains its normal effects and ownership checks.

`the result` reads the most recent preceding Compute identity in the innermost lexical frame with a visible Compute. Resolve each initializer before publishing its new identity, so it can read a previous result. Replacing a frame's current identity preserves each earlier binding's captured value. Each branch and loop body gets its own frame and can see an enclosing result. Branch siblings cannot see one another's results. A loop-local Compute initializes anew on each visited iteration, and its association expires at the body's end. A root or function starts with empty contextual state. Calls across modules follow the same rule, and every invocation, including recursion, has its own native local state. The resolver checks all statement bodies and both lazy arms. A skipped statement or expression produces no runtime effect.

### Traversal references

`the current element` and `the current index` read the existing scalar binders of the innermost enclosing eligible For each, Sum of, Collect of or Count traversal. Resolve the source in the enclosing scope before introducing traversal context. In For each, the context applies in the body. In the expressions, it applies in the filter and projection where those parts exist. Resolve Sum and Collect projections after the binder and filter even though they appear before the binder in source. If the innermost traversal omits `at index`, the contextual index is unavailable. Enclosing traversal binders remain available by explicit name.

The read uses the existing binder's identity, type, value and mutability rules. If an explicit mutation to the binder is permitted, a later contextual read observes it. In [mutable statement traversal](#mutable-scalar-array-traversal), `the current element` copies the latest value through the active element access. A contextual read creates no additional loan or allocation. The source, filter, projection and body retain their ordinary effects, evaluation order and cleanup.

### Grammar, diagnostics and typed IR

All three contextual phrases are exact-case expression atoms. An incomplete or wrong-case phrase follows ordinary parsing. An immediate single assignment token after a phrase's last word preserves the existing boundary between the value `the` and the following declaration. Thus `the=9 Display the result=4 Yield result` prints `9\n4\n`. The existing reserved `it` and its diagnostics are preserved. Contextual references are read expressions. Update and input targets follow their existing named grammar.

Without a visible Compute, an exact `the result` reports G006 with its primary span on `result`. Historical E-081 retains G006 and byte span `10..16`. Its message now identifies the missing visible Compute. A missing traversal or missing explicit index reports G001 on the full reference phrase. The latter also relates the innermost element declaration. A disallowed Compute type reports G005 on the initializer. A missing or malformed Compute delimiter reports G006.

The resolver associates context with existing lexical frames. Contextual expressions resolve to typed reads of the selected binding or mutable element place before native lowering. Compute lowers to an immutable scalar binding with a fresh identity. The typed IR validator requires an Int or Bool initializer and a complete statement boundary, checks initialization and lexical visibility, rejects unresolved contextual read operations and disallows direct update or input into the hidden binding. Native lowering uses ordinary scalar locals for Compute and counts them against the 3,072-byte applicable frame limit, including Compute-only bodies. The existing 64-parameter limit, 128-active-call limit and 1 MiB executable stack reserve apply. Resolution algorithm and validation contract

## Versioned expression extensions

The opt-in Evolution header supports named, versioned expression templates. Place definitions after imports and before activations, record declarations and function declarations. Follow them with `Use expression name version number` for each desired rule. Definitions and activations each admit one optional terminating period. Exact-case opening words are contextual. The activated grammar applies within the same source file, including its function bodies. Imported definitions require their own local declarations and activation in their source, and a direct import may supply a normal exported call target.

```syl
Define expression squared version 1 "the square of {value}"
    using square(value)
End expression
Use expression squared version 1
Function square(value: Int) returns Int Return value * value End function
Yield the square of 12
```

A definition consists of its name, positive decimal version from 1 to 65,535, quoted pattern and one ordinary callable target with a positional slot mapping. The mapping lists each slot exactly once in source order. Validate the target and its parameter count even for an inactive definition. Select a single requested version per name. A source supports up to 64 definitions and 32 active rules.

A template has at most 160 raw ASCII bytes, with single spaces between parts and no surrounding spaces inside the quotes. Fixed words are lowercase letters. Slots are distinct existing identifiers written between braces. Start with two to eight fixed words, use at most twelve fixed words and one to four slots, put at least one fixed word before each slot, and end with a slot. The first two fixed words must be ordinary name tokens. Subsequent fixed words must be ordinary name tokens, `of` or `with`. The fixed words `is`, `current`, `whether`, `repeat`, `compute`, `increase`, `decrease`, `exit`, `continue`, `define` and `use` are excluded, including in longer templates. Match exact nontrivia source tokens and honor assignment lookahead.

Active leading prefixes must be distinct, and neither may prefix the other. Conflicts use G003 with both activation spans. G009 identifies a duplicate definition or activation, and G019 identifies an unavailable named version. G018 covers a malformed template, slot mapping, version or committed phrase delimiter. Missing structural header tokens or invalid identifier syntax retain the ordinary parser diagnostics. Missing operands and target, type, visibility and ownership errors also follow the ordinary frontend. The existing C001 resource limits apply to nesting in addition to the template bound.

An invocation is an expression atom. After its complete leading prefix matches, parse each slot once at unary precedence and consume the template words between slots. Thus `the square of 3 + 1` groups as `square(3) + 1`, and `the square of (3 + 1)` groups as `square(3 + 1)`. A multi-slot expression can use a separator, as in `the combined total of {left} with {right}`. Argument evaluation, generic specialization, alias restrictions, moves, loans, checked arithmetic, effects and faults are those of the corresponding ordinary call. The quoted template stays in the compiler and contributes no runtime literal. Decision and compatibility boundary

## Console statements

Evolution supports three console input types and streamed Display. `Read name` retains the original behavior for a visible, initialized, writable Int binding or a mutable Int traversal element. `Read name as Int`, `Read name as Bool` and `Read name as Text` create a fresh ordinary lexical binding when input succeeds. Duplicate declarations and visible shadowing use G009. A successful Text read creates one owner. The inherited contextual rules preserve `Read name as=7` as a legacy read followed by a binding named `as`. Statements take an optional trailing period.

Use the atom `Read line as Int End read`, `Read line as Bool End read` or `Read line as Text End read` to recover from record validation failures. The result type is respectively `Result<Int>`, `Result<Bool>` or `Result<Text>`. The exact contextual opener begins with the three tokens `Read line as` in operand position. The type and both closing words are mandatory. A successful value uses the existing success alternative. Match consumes an owned Text alternative using the normal payload-transfer rules. Skipped statements and lazy expression paths consume no input. Decision and runtime contract

Both typed forms consume one record ending in LF or EOF. Exclude LF and exactly one CR immediately before it. Bare CR remains data. An LF or CRLF with no data is an empty record. EOF with no record bytes is missing input. The validated content limits are 4,096 bytes for Int and Bool and 65,536 bytes for Text. If a record exceeds its limit, continue consuming through its delimiter or EOF with bounded storage. The next read begins at the next physical record. UTF-8 validation rejects malformed encodings, surrogate encodings and values above U+10FFFF. It preserves valid scalar bytes such as NUL and BOM in Text, including spaces and tabs. There is no normalization, trimming or case folding for Text.

Int trims ASCII space and tab at the edges. Its remaining bytes must be an optional ASCII sign followed by at least one ASCII decimal digit. Leading zeroes and negative zero are valid. Perform a full grammar check before testing signed target-width range. Bool accepts the entire lowercase ASCII spelling `true` or `false`. The legacy Int update retains its 4,096-byte bound, ASCII trimming and decimal rules. It rejects bare CR and reports invalid, missing, oversized and out-of-range input through R003.

Recoverable application codes are Int values.

- **1** invalid Int or Bool spelling.
- **2** missing input at EOF.
- **3** signed Int out of the selected profile's range.
- **4** oversized record.
- **5** malformed UTF-8.

A host read fault during consumption or drain takes precedence and faults R004. Otherwise test oversized, missing, malformed UTF-8, invalid value and range in that order. Required typed reads report those five validation failures as R003. Text allocation happens after validation and faults R006 on failure in both modes. Failed required reads create no binding. Recoverable failures have no Text owner, even for `Result<Text>`. Earlier output and ordinary controlled cleanup remain observable.

Display accepts one or more comma-separated Int, Bool or Text expressions. Evaluate each operand once from left to right and write its bytes before evaluating the next operand. Int uses signed decimal ASCII and Bool uses lowercase `true` or `false`. Text supplies its UTF-8 bytes and direct literals use static storage. There are no inserted separators. After the last operand bytes, append one LF. A later operand fault retains every earlier byte and suppresses the final LF for that statement. An OS write fault can leave a partial prefix and faults R004 before any later operand executes. A named Text operand uses a read-only access and remains available. An unnamed owned operand is released after its fragment or the controlled failure path. Output expression effects, including nested calls that write, remain in their actual evaluation order. One-operand Display and final Yield retain their prior behavior.

The Windows P64 runtime shares one stdin cursor across all reads. For executables containing a typed read, a genuine Windows console stdin handle uses the wide-character console API and validates the resulting scalars. Redirected stdin remains a UTF-8 byte stream. Legacy-only executables retain their original input adapter. Output keeps the byte stream contract, so rendered characters for an attached console depend on the terminal's output code page and configuration. UTF-8 redirection preserves exact bytes. P32 verifies language semantics with the target-aware observer.

G014 identifies malformed literal syntax, G007 invalid UTF-8 in source, and C001 a source or literal size limit. A text token extends from its opening double quote through its unescaped closing double quote. Only \\" (quote), \\\\ (backslash), \\n (LF) and \\t (tab) are escapes. Reject malformed UTF-8, raw Unicode C0/C1 controls including DEL, physical newlines, unknown escapes and unterminated tokens. Byte spans refer to the original source. Limit each decoded literal to 65,536 bytes. The empty literal is valid.

## Capability-secured file I/O

In opt-in Evolution, place private `Require input file source` and `Require output file destination` declarations after the expression-extension header and before external functions, records and ordinary functions. Each may have a trailing period. Names are lowercase ASCII, start with a letter and have at most 48 letters, digits or underscores. Distinct names within one source unit share a capability namespace separate from value bindings. A project may declare up to 16. Imported functions and every generic specialization retain their declaring module's capabilities. There is no source-level grant, address, capability value, alias-qualified access or capability export.

The launcher uses exact keys `entry::name` for the root and `relative/module.syl::name` for imports. Modules use their canonical project-relative source spelling. Direct native launch conveys no grants. Host setup errors use H003 on launcher stderr and a nonzero status. Inputs must be distinct preopened read-only regular files. Outputs must be distinct exclusive new regular files and start empty at position zero. The host keeps its explicit creations even if a later setup step fails. Unused claims perform no file effects. See the launcher boundary.

`Read bytes from source at offset position up to count End read` is an expression. Evaluate position then count once. Both are Int and position must be nonnegative. Count is within 0 through 4,096. Reject a sum above the selected signed Int maximum. Require the matching input grant even when count is zero. A zero count does no transport. Otherwise read successive bytes at the stated position, continuing across short reads up to count or EOF. Return a fresh owned `Array<Int>` whose length is the actual initialized count. Each byte widens into 0 through 255. EOF, including reads at or beyond the end, is successful. On a later read failure no array is published. This input does no UTF-8 validation or line-ending conversion.

`Write bytes from buffer to destination End write` uses a shared read-only loan of the named `Array<Int>`. Validate the whole array before requesting any write. Each element must fit 0 through 255. Check the matching output grant even if the array is empty. Reject a final output position beyond the signed Int range. Repeated writes process bytes from the output's current position. A short write continues from its accepted count. Invalid progress or an OS error faults after any accepted prefix. Earlier chunks and the prefix remain in the file. The runtime adds no newline or encoding. The handle is closed on normal or controlled completion. Closing does not promise durable storage. An optional period completes the write statement.

`Assert condition` evaluates a Bool once. False faults R012. Assert retains ordinary assignment spelling when immediately followed by `=`. Ordinary expression errors apply to its operand. The file forms use H001 for malformed recognized grammar and H002 for a missing or wrong-mode declaration. Duplicate claims use G009. Type errors use G005.

R009 covers missing or invalid runtime authorization. R010 covers invalid offsets, sizes, byte values and file-position arithmetic. R011 covers controlled host file I/O failure. R006 covers allocation failure. Each controlled fault preserves earlier output and accepted file effects, suppresses final Yield, reports the code followed by LF on writable stderr, and exits 1. Native execution is qualified for Windows P64. P32 file behavior is checked through the production frontend and a separate virtual-file observer. Decision and trust limits

## Native interoperability

An opt-in Evolution prelude may declare external functions after imports and expression-extension activations and before records and ordinary functions. A declaration has no Syle body. Its name and optional Export follow ordinary callable visibility. Each direct call and verified expression phrase uses the same typed call identity. Declarations are resolved and checked even when a source path never calls them.

```syl
External Function square(value: Int) returns Int
    From "math" symbol "syle_ext_square" ABI "windows-x64-c-v1"
End external
Yield square(12)
```

The exact ABI version is `windows-x64-c-v1`. Up to eight named, by-value Int parameters and one Int result map to signed 64-bit C values on Windows x64 P64, including zero-argument functions. Each operand is evaluated once in written order. A controlled Syle failure during operand evaluation stops the call. Foreign code must follow the Win64 ABI and return normally. Syle owner cleanup and error conversion cover Syle-controlled faults. Native adapter faults and effects remain inside the caller's explicitly trusted host boundary.

Adapter IDs start with a lowercase ASCII letter and contain up to 48 lowercase ASCII letters, digits or underscores. Foreign symbols add the reserved prefix `syle_ext_` to a name of the same form. Metadata uses raw quoted spellings. The same symbol cannot be declared twice in one project. A P64 check confirms the language contract without reading objects. A P32 check rejects the ABI.

F001 describes invalid declaration shape or metadata, F002 unsupported signatures, F003 the P32 boundary and F004 repeated foreign symbols. G009 covers duplicate callable names and G014 covers lexical string errors. Builds require a separate `--adapter name=relative/path.obj` for each declared ID. F005 covers grant errors, F006 physical loading or unsupported objects and F007 export inventory mismatch. The existing native linker diagnostic TC007 covers failed linking. Native ABI, bounds and trust

## Functions and calls

ADR-0009 defines the scope of these development conventions. The grammar above is authoritative for delimiters. For example

```syl
Function add(a: Int, b: Int) returns Int
    Return a + b
End function

Yield add(10, 20)
```

Declare zero or more functions after imports and record declarations and before any root statements. Collect signatures in module discovery and declaration order before resolving any body. Names are case-sensitive. One declaration per function name in each source unit, with no overloads. Parameters are distinct ordered names. After a parameter's colon, `Int`, `Bool` and the copyable [tagged types](#optional-values-and-typed-results) copy. `Text`, `Array<Int>`, `Array<Bool>`, `Option<Text>` and `Result<Text>` transfer ownership. Prefix Text or either array type with `borrow` for shared read-only access. Prefix either array type with `borrow mutable` for exclusive indexed mutation during the call. A function must declare a value type as its result. Private functions may also use source-unit nominal scalar records as by-value parameters and results. Int uses the selected target width. Empty parameter and argument lists use `()`. Separate entries with commas. No trailing comma. No header period. A single optional period may follow Return's expression and End function independently.

Function, returns, Return, function, Int, Bool, Text, Array, borrow and mutable are contextual under the same assignment lookahead rule as While. The spelling `borrow` introduces a passing mode after a parameter colon. In that position `borrow mutable` requires a scalar array type. Both words remain usable as identifiers. In an expression, an identifier followed by an opening parenthesis selects the function namespace. Otherwise it selects a value binding. Thus `f=f(1) Yield f` can bind a result without hiding the callable. Calls are atoms, including in guards and nested arguments. Whitespace around delimiters is optional. A call alone is not a statement. The closing parenthesis ends its argument list. An entire declaration can share a line with another declaration and root statements.

Check every body and every argument, even if unreachable. Forward, direct recursive and mutually recursive references use the same lookup. Match count, position, exact argument types and final result type without conversions. G009 covers duplicate declarations, G001 missing names in the selected namespace and G005 signature mismatches. An argument mismatch points at the callee name and a wrong result at its expression. Structural errors use existing parser categories. Preserve original byte spans.

Evaluate each argument once in source order and prepare it according to the declared copy, move, shared or exclusive mode. Upon success of all arguments, check the depth limit and enter with fresh parameter bindings. Each invocation starts its own lexical environment. Only function declarations are shared by name. No root or caller captures, nested declarations or escaping local names. Existing block freshness, Set, Read and Display rules apply to this environment subject to the restrictions on borrowed parameters below. A successful return supplies the call value without printing. Only the root finishes with integer Yield.

Effects occur in execution order, including during argument and result evaluation. Skipped calls consume no input. The first fault stops evaluation, leaves completed output intact and propagates to the process without a result. R001 through R008 apply across calls.

### Structured function returns

Each function requires one final outermost `Return expression` immediately before `End function`, even when nested control flow always returns. An early `Return expression` may appear as a complete statement within a statement `If` branch, `While` body, `Repeat` body or `For each` body in that function. The rule applies at any supported statement nesting depth. A single optional period may follow the expression. `Return` retains its existing contextual identifier uses. Early `Return` is a statement form, so expression arms, guards, aggregates and unfinished statements cannot contain it. Root `Return` and early `Yield` retain G011.

Each return expression must have the function's exact declared result type under the existing value, signature and ownership rules. These cover Int, Bool, eligible by-value scalar records, Text, `Array<Int>`, `Array<Bool>` and supported Option and Result types, including owned Text alternatives. Each generic specialization uses its substituted signature. Resolve names, `the result` and contextual traversal references in the existing lexical context. Check all source statements, including a suffix after a nested return and a final return with no reachable predecessor. Declarations and Compute snapshots still require valid initializers and ordinary lexical visibility. The dormant suffix produces no runtime initialization, and its state cannot feed a reachable join. See [static availability](#static-availability) for ownership checks on continuing and terminating paths.

Evaluate the expression exactly once with the active accesses still in scope. A controlled fault follows the existing failure and cleanup path. On success, end this invocation's active `For each` accesses from innermost to outermost. Transfer any returned owner exactly once to a caller temporary, release the remaining owners of the invocation in the established rank order and end incoming parameter accesses. Resume the caller with the result. The return skips subsequent statements and iterations on that invocation's path. Caller traversals, repetition state and loans prepared by the caller for enclosing expressions remain active. Moving a borrowed parameter or moving an owner under active traversal conflicts with the existing access rules. Decision and typed IR contract · [Integrated example](../../examples/evolution/declarative/mission/structured-returns.syl)

### Development resource limits

Allow up to 64 parameters (C001 at excess) and 128 simultaneous function invocations excluding root. A call attempted at depth 128 after successful argument evaluation fails with R005, best-effort ASCII `R005` plus LF on stderr, exit 1 and no final Yield. Returning releases that depth. Call nesting in source also consumes the existing expression nesting budget. Neither limit ensures termination.

On Windows x64 a native build containing functions also checks every compiled body including root against the frame budget in ADR-0009. The same check applies to a root using owned Text without functions. Excess or missing layout information fails the build before publication. Frontend checking alone cannot predict this target-specific rejection. These bounds and the internal calling convention remain subject to review.

## Bounded generic functions

Declare one named type parameter in angle brackets after the function name. The case-sensitive name must differ from built-in types and declared record types in that source unit. Use it as a bare by-value type in one or more parameter positions and optionally as the return type. Other positions follow existing signature rules and can use independent concrete types. The type parameter has no meaning as a type outside those signature positions. Explicit type arguments, borrowed type parameters, type parameters inside other types and generic records are outside this increment.

```syle
Function select<T>(first: T, second: T, chooseFirst: Bool) returns T
    Return if chooseFirst then first else second
End function

Display select(14, -2, false)
Display select(false, true, true)
Yield 0
```

Infer the substitution from the exact static argument types in the type-parameter positions. Every occurrence must agree on `Int` or `Bool`. Incompatible substitutions, conflicting arguments, and a declaration without an inference position are type errors. The return context does not participate in inference. The ordinary argument checks, evaluation order and call limits apply to the resulting concrete signature.

Check the body independently with `Int` and with `Bool`, even if the declaration is unused. Copying, returning and selecting under an independent Bool guard work for either type. Equality and inequality work on operands of the same substituted type. Applying an arithmetic or logical operator directly to the type parameter fails in at least one check. Operations on independently typed concrete values follow their usual rules. Local and qualified calls use the same inference, and an export uses the existing direct-import visibility rules. Each declaration has two concrete specializations in deterministic `Int`, then `Bool` order. Decision and IR contract · [Examples](../../examples/evolution/generic-owned/generic.syl)

## Ownership and Text

These are scoped Evolution rules under ADR-0010. They extend the earlier scalar and direct-output increments. Genesis is unchanged.

### Values and access

Int and Bool copy. Reading either leaves its binding initialized. Text moves in a consuming position. Each successful creation produces a distinct owner of immutable valid UTF-8 bytes, with length measured in bytes after escape decoding. Length ranges from zero through 65,536 inclusive. Empty Text has an owner too. No normalization or implicit duplication occurs. The existing literal validation and source limits apply. Text is contextual in type positions and remains usable as a name.

```syl
Function forward(value: Text) returns Text
    Return value
End function

first = "Old"
second = forward(first)
Set first to "New"
Display second
Display first
Yield 0
```

This prints Old, New and 0 on separate lines. The call consumes first. Its later Set initializes the same binding with a fresh value.

A literal expression creates an owned value when evaluated. The exact direct form `Display "literal"` uses static bytes and requires no owned allocation. Parenthesizing the literal makes it a temporary expression. Display of a named Text, including redundant parentheses around the name, accesses the bytes for that output alone. The same rule applies to a borrowed parameter. Display of a temporary, including a call result, releases it immediately after output or during fault cleanup. Arguments inside a displayed call follow its signature. Text output writes the exact contents and one LF.

New bindings require initializers. Consuming a name transfers its value immediately and leaves that binding moved. The name, identity and static type persist. Set evaluates the entire RHS first, releases any still-present target, then installs the new value in the target's original scope. Successful installation counts as the newest initialization there. A move during RHS evaluation already empties its source. Thus `Set x to x` on available Text safely transfers through a temporary and reinstalls the same allocation. A failed RHS performs no replacement. Any surviving old owner and already prepared temporaries participate in fault cleanup.

### Static availability

Track each owned lexical identity separately as available, moved or possibly moved. Owning parameters start available. Only definitely available owned values may be inspected, borrowed or moved. Set may target an owner in any availability state and restores availability on success. Ordinary freshness, visibility and no-shadowing rules persist. A declaration cannot redeclare a moved binding.

Check both alternatives from the same post-guard state, including the implicit empty alternative and lazy Boolean paths. Remove branch locals on exit. At a reachable statement join, merge only alternatives that can continue. Equal outer states survive a merge. Differing states merge to possibly moved. This applies even to constant guards. If both alternatives terminate, conservatively merge their diagnostic states to check the dormant suffix. A return expression itself uses the normal ownership and access checks. Check dormant statements in source order, with ordinary lexical accesses and availability diagnostics. Their diagnostic states never contribute to a reachable join or back edge. Runtime cleanup releases only owners present on the selected path. Ordinary `if` expressions return Int, Bool or matching copyable tagged types. To select owned values with a Bool guard, use statement If and assign an existing binding with Set. A tagged Match can return Text under its [arm rules](#optional-values-and-typed-results).

For While, analyze the guard from the entry state and the body from the post-guard state. On a continuing back edge each initially available outer owner must be available again and each initially moved owner must be moved again. An initially uncertain owner admits any back-edge state. Ordinary fallthrough and reachable explicit continuations supply back-edge states. The normal While exit uses the post-guard state, including effects of the final false guard. Repeat and For each retain their zero-iteration exits and apply the repetition invariant to continuing edges. Reachable explicit exits join the ordinary completion states. A zero-iteration loop evaluates its header and skips all body effects. Iteration locals start fresh on each entry.

### Calls, cleanup and errors

Prepare arguments left to right. The caller owns each prepared by-value Text until every argument succeeds and the depth check permits entry. On entry transfer those values to owning parameters in order. Earlier prepared owned values remain subject to caller cleanup if a later argument or depth check fails. A successful Text Return transfers its result to a caller temporary before releasing remaining callee locals. A failing call supplies no value.

At a normal scope exit release remaining owners in reverse order of their most recent initialization within that scope. Finish inner scopes before outer scopes, including each selected branch, each completed iteration, function bodies and root. Parameters precede local initializations. Installing into an outer slot inside a branch retains its outer lifetime. Moved slots have no destruction obligation. On a controlled fault, unwind innermost invocation first, pending temporaries newest first, then its lexical scopes from inner to outer. Continue through callers. No user destructors run.

G015 identifies invalid or potentially moved access, including repeated consuming arguments. It relates the invalid access to a representative earlier move. G016 rejects incompatible loop repetition. G005 covers type-incompatible transfers, updates and unsupported typed operations. G001 and G009 retain their name and freshness meanings. Offsets are original source bytes.

Allocation failure is R006. Like R001–R005 it triggers cleanup, retains completed output, suppresses any remaining result, writes the code and LF to stderr if possible and exits 1. Exact R006 bytes are `52 30 30 36 0a`. A failed output can leave a partial prefix. Forced termination and unrecoverable host failures fall outside the guarantee.

Text has no overloaded comparison or arithmetic operators, indexing, interpolation, input, mutable contents or implicit scalar conversion. Yield still requires Int.

### Read-only borrowing

The parameter mode `borrow Text` is available in this development increment under ADR-0011.

```syl
Function inspect(value: borrow Text) returns Int
    Display value
    Return 0
End function

message = "Hello"
status = inspect(message)
Display message
Yield status
```

The signature determines which arguments open loans, using the ordinary call syntax. The argument must be a visible, definitely available owned Text binding or a borrowed Text parameter in the current invocation. Parentheses around the name are allowed. A literal, a Text call result and other temporary expressions cannot be borrowed directly. Bind a temporary to an owned name to borrow it in a later call.

A loan starts when its argument is prepared, before evaluation of later arguments. It covers the depth check, callee execution and any forwarding through nested calls. The same owner may supply several read-only arguments. A forwarded loan is subordinate to the access held by the forwarding invocation. The compiler rejects moving or replacing a loaned owner during any later argument evaluation, including inside a statically checked lazy alternative. If a move occurs first, a later loan requires restored definite availability. Each successful call ends the loans for its arguments. The caller can move or replace its owner after that point.

A borrowed Text parameter can be displayed repeatedly and forwarded to another read-only parameter, including a compiler-provided Text operation. It cannot be assigned to an owned binding, used as a consuming argument or result, or targeted by Set. A callee can create and return an independently owned Text value. Borrowed parameters carry no destruction obligation. Return types and local bindings support value types only. General reference values and explicit lifetimes remain outside this increment.

Both arms of a conditional and every loop body are checked even when skipped. A skipped call creates no loan. A completed call in a guard, branch or iteration leaves no loan behind. A loan for an earlier argument remains active across both static arms of any later argument. Availability joins and loop invariants still apply. On a controlled fault, prepared and forwarded loans expire before the outstanding owners are destroyed in the established order. Earlier output and the existing R001–R006 status rules apply.

G017 covers invalid borrow sources of type Text, moved or possibly moved owners used as borrowing arguments, attempted invalidation during a loan and consuming or replacing a borrowed parameter. The primary byte span identifies the offending name or temporary's producing operation. Where available, a related location identifies the prior move, loan argument or parameter declaration. Invalid parameter mode syntax uses G006. Count and type mismatches retain G005.

### Text operations

Evolution provides the Text operations below. Conventional calls prepare arguments left to right. A user function of the same case-sensitive name takes precedence for every unqualified call to that name in its source unit, including calls that fail to match the user signature. A value binding with such a name has no effect on the callable namespace.

- `byteLength(value)` returns the number of UTF-8 content bytes as Int. An empty value has length zero and `"é"` has length two. There is no terminator byte. The operation inspects the existing allocation.
- `textEquals(first, second)` returns Bool by comparing length and content bytes. It does no normalization, case folding or trimming. Both arguments may refer to one owner. The operation inspects existing allocations.
- `concat(first, second)` checks the combined byte count, then creates one independently owned value with the bytes in argument order. Each input remains available. Empty inputs and shared input identity follow the same rule.
- `clone(value)` creates one independently owned Text with the same bytes, including for empty Text. The source remains available, and the two owners have separate cleanup obligations. Ordinary assignment continues to move Text.

Text arguments must be available named Text owners or borrowed parameters under the existing shared-loan rules. Bind a Text temporary to a name before borrowing it. Forwarding has the same loan and non-escape rules as calling a user function. These operations make no Syle call frame.

If a concatenation would exceed 65,536 content bytes, it faults R008 before allocation. Allocation failure of a permitted result faults R006. Both suppress the final Yield line, preserve completed output, clean up remaining owners and exit 1. On writable stderr R008 emits `52 30 30 38 0a`.

### Unicode scalar operations

The following signatures use the existing immutable, strictly valid UTF-8 Text representation and its 65,536-content-byte limit. A Unicode scalar is a code point outside the surrogate range. UTF-8 encodes each scalar in one through four bytes. One user-perceived grapheme can contain several scalars. These operations preserve exact scalar encodings and apply no Unicode normalization, case folding, punctuation removal or whitespace trimming.

- `scalarLength(value: borrow Text) returns Int` counts Unicode scalars. Empty Text has zero scalars. `"é"` has one scalar and two UTF-8 bytes.
- `codePointAt(value: borrow Text, index: Int) returns Option<Int>` returns the numeric code point at a zero-based scalar index. For example, index 0 of `"😀"` gives 128512. A negative or out-of-range index, including any index into empty Text, returns None without fault.
- `reverseText(value: borrow Text) returns Text` copies complete UTF-8 scalar encodings into reverse scalar order. Grapheme boundaries may change, for example when a combining mark swaps position with its base scalar. Reversal creates one independent owner of the same byte length, including for empty Text. The input remains available. Allocation failure faults R006 with the established cleanup and output behavior.
- `textIndexOf(text: borrow Text, pattern: borrow Text) returns Option<Int>` returns the zero-based scalar index of the earliest exact occurrence, including when occurrences overlap. An empty pattern gives Some with index 0, including in empty Text. An absent pattern gives None. Looking for `"World"` in `"Hello World"` gives 6, and looking for `"界"` in `"aé界"` gives 2.
- `isPalindrome(value: borrow Text) returns Bool` compares the scalar sequence with its reverse. `"MADAM"`, `"été"` and empty Text give true. `"Hello"` gives false.

Scalar count, code-point lookup, search and palindrome testing allocate no heap storage and preserve their Text owners. The current Windows P64 search uses bounded process-private scratch. The semantics of `byteLength` and `textEquals` apply to the original bytes, so precomposed and decomposed encodings of the same grapheme can compare unequal. Implementation and resource decision

### Controlled-English Text expressions

`whether <name> is a palindrome` and `Find first occurrence of <pattern name> in <text name> End find` are exact-case Evolution expression atoms. Both accept bare identifiers as operands under the same lexical, type and shared-loan rules as the corresponding calls. The palindrome atom resolves and reads its one operand. Search resolves and prepares the Text being searched first and the pattern second, in the same order as `textIndexOf(text, pattern)` and despite the pattern appearing earlier in the phrase. Space-separated and multiline statements use the existing paragraph and expression rules. An optional period can follow a containing statement.

All phrase words retain their previous identifier uses. Palindrome recognition requires the complete five-token structure before it commits, so ordinary reads followed by new statements remain possible. Search commits at `Find first occurrence` and requires every subsequent delimiter through `End find`. Malformed committed syntax reports G006. Both atoms charge the existing expression-depth budget as their conventional calls do. Unknown names, incompatible types and invalid loans use the existing diagnostics.

The atoms select the same typed intrinsic operations as `isPalindrome(name)` and `textIndexOf(text, pattern)` when those calls resolve to intrinsics. A same-source-unit function with the corresponding intrinsic name makes the phrase a G009 error at the whole phrase with the function declaration as a related location. The ordinary call still selects that function. Local value bindings and explicitly qualified calls follow their existing namespace rules. Accepted English and conventional forms share the same ownership preparation, observable effects and results. Each operand retains its own span and the expression retains the full phrase span. [Grammar](GRAMMAR.ebnf) · Decision

```syl
word = "MADAM"
text = "Hello World"
pattern = "World"

Display whether word is a palindrome

position = Find first occurrence of pattern in text End find
Yield Match option position with
    Some index then index
    None then -1
End match
```

The program displays `true` and yields `6`. [English example](../../examples/evolution/advanced-text/english.syl) · [Conventional example](../../examples/evolution/advanced-text/plain.syl)

## Scalar arrays

ADR-0012 authorizes one-dimensional fixed-length arrays of Int or Bool. A literal such as `[10, 20, 30]` or `[true, false]` infers the element type from its first element. Every element must be a scalar of that exact type. Square brackets enclose a nonempty comma-separated list of at most 4,096 elements. Trailing commas are invalid. The limit keeps one native payload to at most 32,768 bytes for Int or 4,096 bytes for Bool. An oversized source literal is rejected with C001. `Array<Int>` and `Array<Bool>` are concrete signature types. The angle brackets in signatures have no effect on comparison syntax.

Evaluation allocates one pending owner, then evaluates and initializes elements once each from left to right. An allocation failure suppresses all element evaluation. A later failure destroys the pending array and other outstanding owners in the established order. The allocation is not a usable array until every element has been initialized. Int elements obey the selected signed P32 or P64 range. Bool elements are strict two-valued scalars.

Read `numbers[index]` to copy one element from a named array. The compiler prepares shared access before evaluating the Int index. Every executed access checks `0 <= index < length` before reading. The array remains available afterward. `length(numbers)` returns the element count as Int without allocating. Index reads and length queries accept named owners and shared or exclusive parameters of either scalar array type where access permits. A user declaration named `length` takes precedence under the same resolution rule as Text operations.

Use `Set numbers[index] to value` to mutate a named owning binding or exclusive parameter. The owner must be definitely available or the parameter's exclusive grant must permit the write. Reserve the target before evaluating the index. Evaluate the index once and check its bounds before evaluating the right-hand expression. Evaluate that expression once, require the declared element type and write only on success. The operation keeps the allocation, its length and its owner. The reservation permits compatible reads such as `Set numbers[0] to numbers[0] + 1`, including read-only calls through the same access path. It blocks moving, replacing or starting another write reservation or exclusive loan for that target within the index or value computation. The index syntax applies directly to names. Bind an array result to a name before indexing it.

Assignment, arguments by value and returns transfer array ownership by the existing Text rules. `Set numbers to [7, 8]` can replace an array with a different length and the same element type. Static array types omit the length. `Set numbers to numbers` transfers and reinstalls the same owner. Availability, lexical cleanup and pending transfers follow the same rules as Text, including branch merges and loop back edges.

### Runtime-sized construction

`newIntArray(size, initialValue)` creates an `Array<Int>`. `newBoolArray(size, initialValue)` creates an `Array<Bool>`. They follow the existing callable name rule, including priority for user declarations. Size must be Int and the initializer must match the element type. Evaluate both expressions once in left-to-right order. An argument fault terminates evaluation immediately. After both arguments finish, check the size, allocate one owner and fill every element with the evaluated scalar. Only the fully initialized array becomes available.

Size may range from zero through 4,096. Invalid sizes fault R008 before allocation. Allocation failure faults R006. A zero length still evaluates the initializer and owns a normal heap record with zero payload bytes. Length returns zero, and every evaluated index fails R007. Moves, borrows and cleanup follow the same rules at all sizes. The untyped empty literal `[]` remains invalid.

### Array loans and reborrowing

`borrow Array<Int>` and `borrow Array<Bool>` grant shared read-only access. `borrow mutable Array<Int>` and `borrow mutable Array<Bool>` additionally grant writes to existing elements. A borrower may query length and forward access permitted by its mode. Borrowing arguments are available owner names or borrowed parameter names, optionally parenthesized. Borrowers cannot consume, replace, resize, directly return or otherwise escape with the borrowed array. Returning an owned named array, literal or call result from a function remains supported. An array itself cannot be displayed, compared or returned as a conditional expression result.

Each loan starts during argument preparation and persists through subsequent arguments, call-entry checks and callee execution. Several shared loans may overlap. An exclusive loan blocks a competing read, reservation, loan, move or whole update of that binding until the call ends. An exclusive parameter can lend shared or exclusive access to a nested call when permitted by the accesses already prepared for that parameter. A shared parameter can forward shared access. A nested loan remains within the original lifetime and suspends only parent operations incompatible with the child access. Ending the nested call restores the parent on the successful path. A fault expires outstanding accesses from innermost to outermost without resuming program execution. Ownership stays with the originating caller and cleanup releases only owners. Decision and IR invariants

Invalid types use G005. G015 and G016 retain their availability and loop meanings for owners. G017 covers unavailable or conflicting loans, invalid borrowing arguments, and writes or moves through borrowed parameters. The existing source span and related-location rules apply. Static checks inspect both conditional alternatives. Only an executed type-valid out-of-range access faults R007, including a statically known index. On writable stderr R007 emits `52 30 30 37 0a` before status 1. A bounds fault during a Set target suppresses its right-hand expression. R006 covers allocation failure. R008 covers runtime size validation, with oversized literal syntax caught earlier by C001. Controlled faults suppress the final Yield, preserve completed output and clean up all remaining owners.

## Scalar array traversal

`For each value in values do statements End for` visits an `Array<Int>` or `Array<Bool>` in ascending zero-based index order. The compiler resolves the named collection before declaring the iteration binder. Obtain shared access to the available owner or borrowed parameter, read the length once, and copy the checked element into a fresh body-local binding on each visit. A zero-length array executes no body. Set updates the scalar copy. Read can update an Int copy. The binder and other body-local bindings expire at each iteration boundary. Owned body-local values follow the existing ranked destruction rules. Static checking applies even if the array is empty. The no-shadowing rule and the 48-open-block limit include For each.

The traversal loan covers length acquisition and all iterations. Shared or exclusive parameters may lend read-only access to traversal. An exclusive parent suspends incompatible operations during that shared access and resumes them after a successful end. The active loan prevents moving or replacing the owner, mutating its elements and preparing an exclusive loan. Compatible shared reads, including nested traversal over the same array, are allowed. The collection's allocation and owner remain the same. Outer ownership states must meet the existing loop repetition rules.

`For`, `each`, `in` and `for` are contextual words. Existing identifier uses still work. Both multiline and punctuation-free paragraph forms produce the same typed instructions. One optional period can follow `End for`. Decision

## Checked mathematical summation

```syl
values = [1, 2, 3, 4, 5, 6]
Yield Sum of x for x in values where x % 2 == 0 End sum
```

`Sum of projection for element in collection End sum` adds the selected Int contributions. Insert `where condition` before `End sum` to supply a Bool filter. Both scalar array types are supported. To count true values, use an explicit projection such as `if flag then 1 else 0`. The binder is available in the projection and filter, including when the projection appears earlier in the source. Resolve the source in the enclosing scope. The binder expires at `End sum`. Both expressions are statically checked, including for empty input, constant filters and skipped outer expressions.

Enter as a shared traversal. Starting from Int zero, visit each element in ascending order. Evaluate the filter once, when present. If it is false, advance without evaluating the projection. Otherwise evaluate the projection once and perform one checked addition. Return zero from an empty traversal or an all-false filter. Function calls use ordinary effect and ownership rules. The first fault stops iteration, preserves completed output and follows existing status, diagnostic and cleanup behavior. Intermediate overflow faults R001 even if a later element could have brought an unbounded mathematical total back in range. Skipped aggregates perform no traversal or effects. Sum uses scalar loop state and does not allocate intermediate collections.

`Sum of` is a contextual expression opener. When `of` immediately precedes a single assignment token, the existing assignment rule treats it as a name and it cannot open Sum. `Sum`, `of`, `where` and `sum` are available as identifiers in ordinary positions. The aggregation is an atom and both its projection and its filter are full expressions. A period can follow the containing statement. Grammar and lowering decision

## Indexed traversal

`For each element at index in values do statements End for` and `Sum of projection for element at index in values where condition End sum` optionally bind a zero-based Int index. Omit `at index` for element-only traversal and `where condition` for an unfiltered sum. `at` is contextual. Resolve the source in the enclosing scope before either declaration. The two names are distinct and follow the existing no-shadowing rule. For each makes both visible in the body. Sum makes both visible in the filter and projection. Neither binder is available after its terminator. Name and type checks apply even when no element will be visited.

Copy both scalars at the beginning of each ascending visit. Setting the local index or reading a new Int into it changes the visible value for that visit. The next visit derives its index from the compiler's traversal state. Existing shared loans, optional reborrows and checked access rules apply. Indexed traversal decision

## Mutable scalar array traversal

```syl
values = [10, 20, 30, 40]
For each mutable value in values do
    Set value to value * 2
End for
Yield Sum of value for value in values End sum
```

This program has expected stdout `200\n`, empty stderr and exit 0. Insert `at index` after the element name to bind an Int index copy, as in `For each mutable value at index in values do`. In the header, exact-case `mutable` acts as a modifier only when followed by an identifier other than `in` or `at`, ignoring ordinary trivia. `For each mutable in values` and `For each mutable at index in values` bind an ordinary scalar copy named `mutable`. `For each mutable mutable in values` binds a writable place named `mutable`. The existing statement grammar governs optional periods, scopes and diagnostics. Sum, Collect and Count retain their existing shared traversal forms.

Resolve the source name before introducing either binder. It must name an available owned `Array<Int>` or `Array<Bool>`, or an exclusive borrowed parameter of one of these types with access available for an exclusive reborrow. Using a shared borrowed parameter or conflicting access fails static ownership checking. The loop takes an exclusive traversal access once, before reading the source length, and retains it through loop exit. It prevents same-source reads, writes, replacements, moves, shared or exclusive borrows and nested traversal through the source binding. Existing alias restrictions on calls apply. Operations on independent owners proceed under their ordinary rules.

Visit ascending zero-based indices. The private array handle and checked private index select the element for the entire iteration. Start a fresh exclusive element access under the traversal for each visit. Empty arrays make no visits. The element binder is a writable place within the body. Reading it copies the latest scalar payload, and `the current element` observes the same payload when that binder supplies the innermost context. Set evaluates its RHS once and stores an exact matching scalar only on success. Increase and Decrease read the current Int before evaluating the amount once, apply checked arithmetic and store only on success. Read accepts only Int and stores only on successful input. The optional index binder is a copy of the private index on entry. Updating the visible copy can change a later `the current index` read, while element selection and progression use the private index.

An applicable contextual reference is a read expression. An independent inner traversal may use an enclosing mutable element place by explicit name. Scalar copies can escape through ordinary arguments, bindings and results. The place and its access identity are scoped to that iteration. The existing array capacity and iteration nesting limits apply. Mutable traversal keeps the length and owner and introduces no heap allocation of its own.

At ordinary iteration completion and Continue, drain abandoned iteration locals using the established cleanup order, end that element access once and advance once. Continue retains the target traversal access. Exit drains the abandoned locals, ends its element access and reaches the common loop exit, which ends the traversal exactly once. Normal exhaustion and Exit restore an eligible exclusive parent before the next statement. Return preserves the evaluated result, ends local element and traversal accesses innermost first, then transfers any owned result and drains local owners. Incoming parameter accesses follow the existing invocation completion protocol. A controlled fault ends abandoned accesses in the established root cleanup, preserves completed effects, suppresses subsequent statements and follows the same channel and status rules. Static ownership back edges, exit joins and validation of unreachable statements apply. Syntax and typed IR contract

## Collection comprehensions and conditional counting

```syl
values = [1, 2, 3, 4, 5, 6]
squares = Collect of value * value for value in values where value % 2 == 0 End collect
Yield Count elements for square at index in squares where square > index End count
```

`Collect of projection for element in collection End collect` accepts an optional `where predicate` before `End collect`. `Count elements for element in collection where predicate End count` requires a predicate. Either form accepts `at index` after `element`. The source must name an available `Array<Int>` or `Array<Bool>` through an owner, shared parameter or permitted shared reborrow of an exclusive parameter. Resolve the source once in the enclosing scope before introducing either binder. The fresh scalar names are distinct, observe the existing no-shadowing rule and expire at the matching terminator. Predicates require Bool. A Collect projection must produce Int or Bool and determines `Array<Int>` or `Array<Bool>` respectively. Check all expressions statically, including empty input, statically false filters and skipped outer expressions.

`Collect of` and `Count elements for` are contextual atom openers. `of` followed by an assignment token preserves its ordinary identifier reading, as in `Display Collect of=4`. The shorter spelling `Collect projection for ...` does not open a comprehension. Require the full `Count elements for` opener before committing to Count. The words retain their identifier uses in ordinary positions. Both forms support multiline and punctuation-free paragraph source, full subexpressions and an optional period after the containing statement. Existing expression and nesting limits apply. [Formal grammar](GRAMMAR.ebnf)

On entry, take one shared traversal loan and read the source length once. Visit ascending zero-based indices, copying the scalar element and optional index into fresh locals on each visit. Compatible shared operations may nest, including another traversal of the same source. The active traversal rejects mutation, consumption, replacement and exclusive borrowing of its source. Completion ends the loan and restores a suspended exclusive parent. A controlled fault ends outstanding accesses from innermost to outermost. The existing ownership repetition rules apply to the predicate and projection, including the excluded-element path.

Collect allocates one independent result owner with capacity equal to the source length, including length zero. Allocation follows the loan and length acquisition and precedes any indexed read, predicate or projection. Allocation failure faults R006 and suppresses these body effects. On each visit, evaluate the predicate once if present. Evaluate the projection once on the selected path only, and append its scalar in visit order. Each successful append writes one slot before increasing the initialized prefix length. On completion, publish exactly that prefix, end the loan and return the independently owned fixed-length array. Empty and entirely excluded sources produce an owned zero-length array. Ordinary indexing and length use the published logical element count, and an out-of-range index faults R007. Move, argument, return, replacement and cleanup rules are the normal scalar-array rules. A controlled fault releases any partial result with other outstanding owners under the existing ranked cleanup rules, preserves completed output and suppresses the final Yield.

Count visits the source once. Start with target-width Int zero, evaluate the Bool predicate once per element and perform one checked increment only when it is true. Return zero for empty and entirely excluded sources. Count introduces no result allocation. Evaluated subexpressions retain their ordinary allocations, effects and faults. `Sum of` retains its existing checked sequential semantics.

The capacity bound is 4,096 scalar slots. The Windows P64 native result uses one 32-byte header and at most 32,768 bytes of Int payload or 4,096 bytes of Bool payload. Collection expressions retain the existing limits of 64 parameters, 128 active function calls excluding root, 3,072 bytes per applicable native frame and a 1 MiB executable stack reserve. Decision and implementation contract

## Nominal scalar records

```syl
Record Point(x: Int, y: Int)
first = New record Point(10, 20)
second = first
Set Field named x of second to 100
Display Field named x of first
Yield Field named x of second
```

Record declarations precede functions and root statements. A declaration has one through eight distinct Int or Bool fields. The record name introduces a distinct source-unit type even when another record has identical fields. Record types have their own namespace and require a unique declaration. Built-in type spellings and `borrow` retain precedence in type positions. A period is optional after a declaration. `Record`, `New`, `record`, `Field` and `named` are contextual in the forms shown.

The constructor matches arity and exact types in field declaration order and evaluates arguments once from left to right. A failing argument stops construction before publishing a value. Local bindings infer the nominal type. `Field named name of binding` reads a scalar by field name from a visible record binding. Set Field evaluates the replacement once and installs it only on success. All other fields are preserved. Direct whole-binding Set requires the same nominal type. Assignments and user-function calls copy scalar records. Type annotations in function parameters and results name the record.

Record values are available to field access and by-value operations. Scalar Display, Yield, arithmetic, comparisons, conditional value expressions, arrays and borrowing retain their preexisting supported types. A record result must be bound before reading a field. The language provides no field pointer or shared record alias. A missing record or field name is G001, duplicate declarations are G009, and wrong type or arity is G005. Structural errors and the field-count resource check use G006 and C001 respectively. Int fields retain the selected profile range and controlled failure behavior. Record and ABI decision

## Offline local modules

In the entry source, write explicit imports before records, functions and the executable root. Each imported source has the same import, record and function prelude followed by end of file. Imported sources can have an empty prelude. The entry alone has root statements and one final Int Yield. Loading imports has no runtime initialization or effects. Use one optional period after a complete import declaration.

```syl
Import "calculations.syl" as calculations
values = [10, 20, 30, 40, 50]
Yield calculations::total(values)
```

```syl
Export Function total(values: borrow Array<Int>) returns Int
    Return Sum of value for value in values End sum
End function
```

### Names and visibility

`Import`, `as` and `Export` are contextual under the existing assignment lookahead. The token `::` qualifies a call's function name through one direct alias. A qualified call requires a complete argument list. Local calls resolve in the defining source, using a local function before an intrinsic of the same name. Qualified resolution searches only the explicitly imported source's exported functions. Plain `Function` declarations are private. An export does not merge namespaces or re-export imports. Each source can call its own public or private declarations, including forward and recursive calls.

Aliases are case-sensitive identifiers unique in the importing source. An alias cannot share a name with a function, record type, parameter or local binding in that source. The local binding restriction includes root, local scopes and traversal binders. Separate sources may reuse names. Two modules defining a function of the same name receive distinct identities.

### Public signatures and ownership

Exported value parameters and results may use `Int`, `Bool`, `Text`, `Array<Int>`, `Array<Bool>`, a [tagged type](#optional-values-and-typed-results) or the declaration's bare [type parameter](#bounded-generic-functions) in a supported position. Exported parameters also accept shared `borrow` for Text and scalar arrays and exclusive `borrow mutable` for scalar arrays. Results are values. Borrowed resources cannot escape. Records are nominal to their declaring source and may appear in private signatures. A record parameter or result in any exported signature fails G005, including on an uncalled export.

The resolved signature directs the same call checks and runtime behavior for local and qualified calls. Evaluate arguments once from left to right. Copy scalars, prepare owned moves and start loans in that order. Enter only after all arguments and the active-call check succeed. Shared and exclusive loans, allowed reborrows, pending transfers, result transfer, failure propagation and ranked cleanup follow the existing rules. Qualification adds no implicit clone, ownership conversion or call frame. The 64-parameter and 128-active-call limits apply across modules.

### Paths, identity and limits

Resolve the quoted path relative to the importing file's directory. A path uses forward-slash-separated, nonempty ASCII components made of letters, digits, underscores and hyphens, with a literal lowercase `.syl` suffix on the final component. The import spelling uses the raw quoted bytes and permits no escapes. Reject DOS device names `CON`, `PRN`, `AUX`, `NUL` and `COM0`–`COM9` or `LPT0`–`LPT9` with case ignored for this check. Absolute, rooted, network and device paths, dot components, alternate streams and upward traversal are outside the portable path syntax. Project-relative paths may contain at most 1,024 bytes and each component at most 255 bytes including its suffix.

Assign source and module identity zero to the entry and successive identities in depth-first first-discovery order, following each file's imports in written order. The exact project-relative spelling identifies each discovered source. Repeating a direct import of the same source in one unit is an error even with different aliases. Separate arms may share a source through the same spelling. Shared dependencies are parsed once and generate one definition of each function. Reject self-imports and cycles. Allow up to 32 imported sources, 16 edges on any dependency path, 2 MiB per source and 8 MiB total including entry. The longest path through a shared dependency counts against the depth bound.

The Windows CLI anchors imports at the trusted entry's physical parent on a fixed local drive. Each imported name must match the normalized opened path exactly, including case. The loader rejects unsupported physical aliases, reparse points and offline placeholders in the checked project paths, and rejects hard-linked source files. It verifies physical identity and retains read handles while assembling the graph. The entry and its resolved parent ancestry require caller trust. Each source contributes bytes read into its own immutable compilation snapshot. Independent file snapshots can reflect different instants in a concurrent edit, and trusted host behavior remains a prerequisite. See the Windows boundary.

### Diagnostics

Diagnostic positions are byte spans in the source that produced them. A forbidden path uses M001 and an unavailable or rejected source uses M002 at the import path. An import cycle uses M003 with the cycle-closing path and dependency context. Duplicate aliases, direct imports and alias/name conflicts use G009. An unknown alias, nonexistent qualified function or private target uses G001. A private-target diagnostic also locates the declaration in its defining source. Invalid module syntax and UTF-8 retain the normal parser and lexer diagnostics. Argument count and exact type failures use G005, and ownership and borrow failures use the existing diagnostics. Frontend source, graph and syntax resource limits use C001. A native frame above the backend limit or a missing frame layout fails the build with a separate backend diagnostic before publication.

[Examples](../../examples/evolution/modules/main.syl) · Decision and IR invariants · SYL-019 qualification

## Optional source library candidate

SYL-020 stages `0.0.1-candidate` as ordinary Evolution modules. Copy the desired `.syl` modules and their version marker beneath the entry source and use explicit relative imports. The compiler resolves them under the existing path, identity, signature, borrowing and resource rules. The version marker is for people and staging checks. Library names enter scope only through source declarations and import aliases.

The candidate API defines sequential checked integer computations, shared scalar array queries, exclusive in-place array operations and byte-based Text composition. The language's existing call, arithmetic, allocation, fault and cleanup rules govern those implementations. Genesis remains the default. Public API promotion and language-level capability declarations require separate approval. [Candidate API](../../docs/library/API.md) · [Authority boundary](../../docs/library/AUTHORITY.md) · [Decision](../../docs/decisions/ADR-0017-minimal-library-and-authority.md)

## Optional values and typed results

Evolution supports `Option<Int>`, `Option<Bool>`, `Result<Int>` and `Result<Bool>` as copyable values. `Option<Text>` and `Result<Text>` are move-only. `Some of (expression)` and `Success of (expression)` infer the payload type from one Int, Bool or owned Text value. The constructor evaluates its operand once. A Text operand transfers its owner into the constructed value. `None of Int`, `None of Bool` and `None of Text` create absence. `Failure of Int(code)`, `Failure of Bool(code)` and `Failure of Text(code)` evaluate the Int code once and store it as application data. Every Int in the selected profile is valid, including zero and negatives. A failure code has no automatic effect on I/O, runtime status or Yield. Absent and failed variants have no owned Text payload. The wrapper itself requires no allocation, clone or shared reference count.

Tagged values work in bindings, Set, function parameters, returns and imported or exported signatures. An ordinary `if` can return a copyable tagged value when both arms have the same exact type. Use statement If with Set to select an owned tagged value under a Bool guard. Assignment, by-value arguments and returns transfer owned tagged values. Set evaluates its RHS before replacing its target and releases the previous active Text owner if it still owns one. Scope exit releases active payloads exactly once and skips moved, absent and failed values. A moved or possibly moved value remains unavailable until successful Set. Tagged values support no scalar conversion, implicit default, equality, direct Display or direct Yield. Borrowing tagged values, nesting them, and placing them in arrays or records are outside this increment.

```syle
outcome = Success of (true)

Yield Match result outcome with
    Ok value then if value then 1 else 0
    Error code then code
End match
```

Use `Match option selector with Some name then first None then second End match` or `Match result selector with Ok name then first Error code then second End match`. Arms appear in that order and produce the same exact type, chosen from Int, Bool and Text for either selector family and any supported payload. The selector evaluates once before either scope opens. Matching copies a scalar tagged value and consumes an owned tagged value. Both arms are checked from the post-selector ownership state. Only the selected expression executes. The first arm's binder has the payload type and takes ownership of a selected Text payload. It follows lexical no-shadowing, and a Text payload still held by the binder is released when the arm exits. The second arm has an Int error binder for Result and no binder for Option. Neither arm can access inactive Text storage. An owned arm result transfers to the enclosing expression, including when the arm returns its binder directly. Outer ownership states merge under the existing definite-availability rules. An outer trailing period follows the existing statement rules. No period terminates an inner arm expression.

If evaluation of the selector or selected arm triggers a controlled fault, the match supplies no value and the established fault cleanup releases live owners and closes accesses. Effects already completed are retained. Application error codes remain ordinary values for a selected Error arm. Exceptions, automatic error propagation and borrowed matching are outside this increment.

The tagged-value words are contextual. Built-in Option and Result type forms require the following `<` in type positions. Existing identifiers and ordinary callable names remain available according to their grammar positions. Malformed constructors and missing, duplicate or reordered arms report G006. Incompatible types report G005. Unavailable identifiers and invalid shadowing use G001 and G009 respectively. Ownership and borrowing errors retain G015 and G017. Runtime R001 through R008 retain their established behavior. Scalar tagged values · Owned alternatives
