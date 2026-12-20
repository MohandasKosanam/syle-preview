# Mission Sankranti proposed acceptance checklist

The founder set January 10, 2027 as the aspirational engineering target for Production-Grade Advanced Human-Language Syle, with Sankranti as the fallback qualification target. Controlled English is the sole executable natural-language grammar. The founder requires deterministic semantics, static typing, ownership and borrowing, canonical backend-independent IR, and offline native compilation. Genesis remains frozen and default, with Evolution opt-in. Website and web application work remains deferred. [Mission roadmap](../../ROADMAP.md#mission-sankranti) · [Edition strategy](../decisions/ADR-0006-strategic-language-evolution.md)

The acceptance criteria below are proposed for founder review. They use four states. **Completed** records a scoped deliverable with evidence. **Partial** records evidence for part of a proposed criterion. **Unverified** means the required observation is pending or absent. **Blocked** means a stated decision or prerequisite is outstanding. The provisional Mission baseline remains 60/100 pending founder approval. Original-vision coverage and v0.1.0 readiness use the existing rubric. [Proposed Mission measurements](MISSION-SANKRANTI-PROPOSED-METRICS.md) · [Project progress](SYLE-PROJECT-PROGRESS.md) · [Rubric](SYLE-PROGRESS-METHODOLOGY.md)

## Language, composition and safety

- **Advanced human-language expressions and instructions · Partial.** Demonstrate formally bounded English expressions and instructions alongside mathematical and conventional forms in offline programs. Completed local SYL-023 evidence covers palindrome and substring search forms and their conventional equivalents. SYL-025 defines six comparison phrases, checked named Int updates and counted repetition. Windows P64, semantic P32 and independent safety evidence passed. Integrated evidence Permanent language scope and specification approval remain open. SYL-023 evidence · SYL-025 decision
- **Mathematical and declarative computation · Partial.** Demonstrate reusable traversal, checked summation, scalar projection, selection and counting. Verify maxima, empty and excluded input, ordering and diagnostics against independent expectations and conventional Syle where effects permit comparison. Local verification covers Sum, bounded Collect and conditional Count, including capacity, ordering, effects and conventional equivalents. Integrated evidence Summation evidence · SYL-024 contract
- **Deterministic contextual resolution · Partial.** Demonstrate compatible contextual identifiers in both editions, unambiguous punctuation-free and multiline forms, deterministic type and scope diagnostics, and stability under unrelated module changes. Historical local evidence includes both Text spellings, explicit modules and existing grammar checks. SYL-025 chooses `do` as the Repeat delimiter to preserve punctuation-free composition with multiplication. SYL-026 specifies lexical Compute snapshots and innermost traversal references, with an explicit-index requirement and the preserved E-081 diagnostic code and span. Local Windows P64 and P32 semantic qualification, instrumented ownership and independent review passed. Engineering evidence Mission-wide candidate replay and permanent scope approval remain open. Text grammar decision · Repetition decision · Module evidence · Contextual resolution decision
- **Compositional programming · Partial.** Demonstrate explicit offline modules, typed functions, scalar records, collection ownership across calls and recovery with Option or Result in one application. Completed local evidence covers the scoped module, record and tagged-value capabilities. The integrated fixture passed local Windows P64 native acceptance. Native channels Records · Tagged values · [Application](../../examples/evolution/declarative/mission/main.syl)
- **Structured returns · Partial.** Exercise early Return in nested function statements alongside imported calls, controlled-English expressions and contextual computations. Local verification covered exact result types, dormant suffix diagnostics, continuing-path ownership joins, nested traversal cleanup, recursive and imported calls, and faults during return-expression evaluation. Candidate package qualification remains pending. Integrated evidence Decision · [Structured returns fixture](../../examples/evolution/declarative/mission/structured-returns.syl)
- **Structured loop control · Partial.** Exercise nearest-loop Exit and Continue in While, Repeat and For each, including conditional transfer, early Return, owned body-local values and reborrows. The development contract specifies the exact destinations and cleanup. Capture candidate compatibility and resource receipts separately from implementation evidence. Decision · [Loop control fixture](../../examples/evolution/declarative/mission/loop-control.syl)
- **Mutable scalar array traversal · Partial.** Exercise in-place Int and Bool transformations, an exclusive borrowed source, contextual reads, structured transfers and checks against conflicting same-source accesses. Record exact visits, access and owner cleanup, independent arrays and controlled faults. Local Windows P64 native, P32 semantic and independent safety checks passed. Approved package replay remains pending. Local evidence · Decision
- **Versioned expression extensions · Partial.** Demonstrate explicit selection of one source-local phrase version and deterministic activation before parsing a function body or root expression. Verify the same typed calls, operand evaluation order, ownership, effects and faults as the conventional form. Cover inactive definitions, unrelated modules and conflicting active phrases. The development contract and seventh fixture are available. Approved package replay remains pending. Decision · [Extension fixture](../../examples/evolution/declarative/mission/grammar-extensions.syl)
- **Typed console input and streamed output · Partial.** Exercise required and recoverable Int, Bool and Text reads, the shared cursor across legacy and typed forms, and left-to-right Display effects. Verify exact record boundaries and output prefixes, application codes, controlled faults and owned Text cleanup. The eighth Mission fixture composes required reads and streamed Display with imported functions, mutable traversal and expression extensions. Decision · [Interactive fixture](#interactive-io-fixture)
- **Capability-secured byte I/O · Partial.** Exercise deny-by-default file access, distinct input and output grants, positional reads, sequential writes, controlled assertion faults and bounded owned byte arrays. Capture binary contents, fault cases, resource receipts and closure separately from console behavior. The tenth Mission fixture applies a granted binary policy to the marks computation. Decision · [Byte I/O fixture](#capability-secured-byte-io-fixture)
- **Memory and resource safety · Partial.** Demonstrate balanced native allocation and release, published-prefix bounds, reborrow restoration, rejected conflicting access and cleanup after controlled faults. Record applicable capacities, stack limits and separately measured resource costs on the candidate. Local prior evidence covers traversal and exclusive access. The SYL-023 128 KiB mapped search table affects both editions. Resident memory and product performance budgets remain unverified. Borrowing evidence · Search measurement

## Applications, tooling and qualification

- **Interoperability · Partial.** SYL-030 defines a bounded opt-in Evolution bridge for signed P64 Int parameters and returns using the Windows x64 C ABI. Build-time grants name specific trusted object snapshots. Proposed replay covers exact linked inputs, cross-module calls, argument order, signed bounds, missing and refused grants, unsupported signatures, and edition compatibility. Permanent ABI, ownership, failure and trust rules and the contribution of the bridge to Mission qualification still require founder decisions. [Native interoperability fixture](#native-interoperability-fixture) · [Open FFI decision](../../specification/OPEN-QUESTIONS.md#q-11) · [Interoperability requirements](../../REQUIREMENTS.md#future-requirements)
- **Practical applications · Partial.** Demonstrate offline marks, integer-cent transactions and the integrated Mission fixture with reproducible inputs, exact output streams and exit status. The marks and transaction programs and the integrated fixture passed local native acceptance with exact channels. Native channels [Declarative applications](../../examples/evolution/declarative/) · [Library demos](../../examples/evolution/library-demo/)
- **Developer tooling · Partial.** Demonstrate offline CLI checks and builds, diagnostics with source locations, versioned usage instructions and a reproducible candidate package workflow. The CLI and example instructions exist. Candidate documentation, packaging and other proposed tooling still require product evidence. [CLI instructions](../../README.md#build-and-use-genesis) · [Distribution gates](../distribution/GENESIS-DISTRIBUTION.md)
- **Independent qualification · Unverified.** Replay the approved compatibility corpus, resource checks and the proposed ten-fixture set on a clean Windows host against the approved candidate specification. Record exact P64 native observations and distinguish P32 semantic byte I/O cases from frontend rejection of unsupported external declarations. Clean-host status is `SECOND_HOST_VERIFICATION_NOT_PERFORMED`. [Independent-host procedure](../library/QUALIFICATION.md)

## Integrated fixtures

The SYL-024 regression fixture exercises controlled-English palindrome and search, matching an Option and both Result paths, imported functions, a scalar record and owned arrays passed through nested collection expressions. Exercise it with the offline candidate toolchain and capture raw streams and process status. [Archived entry point](../../examples/evolution/declarative/mission/main.syl) · [Imported rules](../../examples/evolution/declarative/mission/rules.syl)

```powershell
syle build --edition evolution examples/evolution/declarative/mission/main.syl -o mission.exe
.\mission.exe
```

The expected stdout is `true\n6\n3\n250\n-17\n509\n`, with empty stderr and exit 0. The last result adds 253 and 256, the totals for the two selected source positions after adding each respective index to all three passing marks. **Local fixture · Completed.** The Windows P64 run matched those three channels. Observed byte streams and exit status

The SYL-025 fixture reuses the imported rules and reports an adjusted score. Start from the passing total of 250, add 10 for each of the two marks of at least 80, and subtract the difference between all five marks and the three passing marks. English conditions select the marks, counted repetition applies the bonus, and Increase and Decrease compute the new total. [Extended entry point](../../examples/evolution/declarative/mission/controlled-english.syl) · [Shared rules](../../examples/evolution/declarative/mission/rules.syl)

```powershell
syle build --edition evolution examples/evolution/declarative/mission/controlled-english.syl -o mission-controlled-english.exe
.\mission-controlled-english.exe
```

The expected stdout is `true\n6\n3\n250\n-17\n268\n`, with empty stderr and exit 0. **Extended local fixture · Completed.** The Windows P64 run matched every expected byte and exit status. Exact observations

The SYL-026 fixture uses Compute for the palindrome result, the merit count and the indexed bonus sum. The passing marks are 75, 84 and 91. A contextual element reference selects the two merit marks, and the sum adds their contextual indices to give `(84 + 1) + (91 + 2) = 178`. The starting score of 250 gains 20 from the merit count, loses 2 for the excluded marks and gains 178 from the sum. The final Compute captures the resulting 446. [Contextual entry point](../../examples/evolution/declarative/mission/contextual.syl) · [Shared rules](../../examples/evolution/declarative/mission/rules.syl)

```powershell
syle build --edition evolution examples/evolution/declarative/mission/contextual.syl -o mission-contextual.exe
.\mission-contextual.exe
```

The expected stdout is `true\n6\n3\n250\n-17\n446\n`, with empty stderr and exit 0. **Contextual local fixture · Completed.** Windows P64 matched the expected bytes and exit status. Exact observations

The SYL-027 fixture calls imported rules for first-match merit search, score classification and a checked integer scholarship calculation. The first merit mark is 84 at index 1, and its classification is 2. An invalid score returns application error 17, which the caller displays as `-17`. The final score adds two scholarships of 25 to the previous total of 446 to get 496. Replay it alongside the three prior fixtures from the approved candidate package. [Structured returns entry point](../../examples/evolution/declarative/mission/structured-returns.syl) · [Structured rules](../../examples/evolution/declarative/mission/structured-rules.syl) · [Shared rules](../../examples/evolution/declarative/mission/rules.syl)

```powershell
syle build --edition evolution examples/evolution/declarative/mission/structured-returns.syl -o mission-structured-returns.exe
.\mission-structured-returns.exe
```

The acceptance expectation is stdout `true\n6\n3\n250\n1\n2\n-17\n496\n`, empty stderr and exit 0. **Local P64 fixture · Completed.** Windows P64 matched the expected channels and exit status. **Candidate package replay · Unverified.** Engineering report

The SYL-028 fixture adds a transaction subtotal to the structured returns score of 496. An imported function receives a shared array, continues past a nonpositive amount and exits before a charge would exceed the cap of 275. The accepted amounts 125 and 75 total 200, producing a final score of 696. Include the fixture and its imports alongside the four earlier fixtures when replaying the approved candidate package. [Loop control entry point](../../examples/evolution/declarative/mission/loop-control.syl) · [Transaction rule](../../examples/evolution/declarative/mission/loop-rules.syl)

```powershell
syle build --edition evolution examples/evolution/declarative/mission/loop-control.syl -o mission-loop-control.exe
.\mission-loop-control.exe
```

The acceptance expectation is stdout `true\n6\n3\n250\n1\n2\n-17\n200\n696\n`, empty stderr and exit 0. **Loop control local fixture · Completed.** Windows P64 matched the bytes and exit status. **Candidate package replay · Unverified.** Exact observations

The SYL-028A fixture calls an imported settlement rule that exclusively borrows the costs array. It sets nonpositive charges to zero and continues. For each positive charge, it subtracts one tenth rounded down to a whole cent. The adjusted charges total 373, giving a final score of 1,069 after adding the prior score of 496 and the transaction subtotal of 200. Replay it and its imports alongside all five preceding fixtures. [Mutable traversal entry point](../../examples/evolution/declarative/mission/mutable-traversal.syl) · [Settlement rule](../../examples/evolution/declarative/mission/mutable-rules.syl)

```powershell
syle build --edition evolution examples/evolution/declarative/mission/mutable-traversal.syl -o mission-mutable-traversal.exe
.\mission-mutable-traversal.exe
```

The acceptance expectation is stdout `true\n6\n3\n250\n1\n2\n-17\n200\n373\n1069\n`, empty stderr and exit 0. **Mutable traversal local fixture · Completed.** Windows P64 matched the expected channels and exit status. **Candidate package replay · Unverified.** Exact observations

The SYL-029 fixture activates version 1 of the source-local phrase `the settled cost of {values}`. It binds the phrase to the imported `settlements::settle` function and applies it to the charges from the mutable traversal fixture. Replay this fixture and its imports alongside all six preceding fixtures. [Grammar-extension fixture](../../examples/evolution/declarative/mission/grammar-extensions.syl) · [Settlement rule](../../examples/evolution/declarative/mission/mutable-rules.syl) · Extension decision

```powershell
syle build --edition evolution examples/evolution/declarative/mission/grammar-extensions.syl -o mission-grammar-extensions.exe
.\mission-grammar-extensions.exe
```

The acceptance expectation is stdout `true\n6\n3\n250\n1\n2\n-17\n200\n373\n1069\n`, empty stderr and exit 0. **Grammar extension local fixture · Completed.** Windows P64 matched the expected channels and status. **Candidate package replay · Unverified.** Exact observations

### Interactive I/O fixture

The SYL-029A fixture reads a course name, a merit flag and three marks. It sets each element through mutable traversal, then uses imported rules to select passing marks, compute a scholarship and settle the costs. Include it with the seven preceding fixtures in the approved candidate replay. [Interactive source and imports](../../examples/evolution/declarative/mission/interactive.syl)

```powershell
syle build --edition evolution examples/evolution/declarative/mission/interactive.syl -o mission-interactive.exe
```

Feed the executable the UTF-8 bytes for `été\ntrue\n42\n75\n84\n` through redirected stdin. Expect the following UTF-8 stdout with LF after every line, empty stderr and exit 0.

```text
Enter the course name, merit flag, and three marks
Course été (palindrome: true)
Passing: 2 of 3; points: 159
Award: 15; settled cost: 181
355
```

**Interactive I/O local fixture · Completed.** Windows P64 matched exact redirected channels and exit status. Native Unicode input also passed in a separate allocated Windows console. **Candidate package replay · Unverified.** Exercise redirected and console input separately on the approved package. Local verification [Expected channels](../../tests/support/interactive_io_cases.rs) · [Windows console rules](../../specification/evolution/EVOLUTION-v0.0.2.md#console-statements)

### Native interoperability fixture

The proposed ninth fixture combines the typed input and imported Syle rules of the interactive fixture with two local external declarations. A scoped phrase calls the adapter's one-argument square, which gives 4 for the passing count of two. A six-argument foreign call computes the weighted score of 652, and Syle adds the points, award, settled cost and weighted score to yield 1007. The earlier eight fixtures exercise ordinary offline builds with no grants. [Interop entry point](../../examples/evolution/declarative/mission/native-interop.syl) · [Adapter source](../../examples/evolution/native-interop/adapters/math.c) · [Signed 64-bit C declarations](../../examples/evolution/native-interop/adapters/math.h)

From a staged copy of the Mission directory in a Windows x64 MSVC environment, place the checked-in adapter source and header in its `adapters` subdirectory and build the object. Run Syle with a new output path and the explicit project-relative grant.

```powershell
cl /nologo /c /O1 /GS /Zl /W4 /WX /Foadapters/math.obj adapters/math.c
syle build --edition evolution native-interop.syl -o mission-native-interop.exe --adapter math=adapters/math.obj
```

Feed the executable the UTF-8 bytes for `été\ntrue\n42\n75\n84\n` through redirected stdin. Expect this stdout as UTF-8 with LF after every line, empty stderr and exit 0.

```text
Enter the course name, merit flag, and three marks
Course été (palindrome: true)
Passing: 2 of 3; points: 159
Award: 15; settled cost: 181
Native adjustment: 4; weighted score: 652
1007
```

Record the compiler's object receipt separately from the executable observations. Include refusal of absent or invalid grants and P32 rejection of valid external declarations. Exercise cross-module external declaration resolution with the separate interop example. **Local P64 fixture · Completed.** The native fixture produced the exact expected UTF-8 channels and status. Local evidence **Candidate package replay · Unverified.** [Cross-module example](../../examples/evolution/native-interop/compute.syl)

### Capability-secured byte I/O fixture

The proposed tenth fixture uses an authorized regular input file for the grading threshold. It requires a nonempty policy and a first byte at most 100. The four-byte test policy supplies a threshold of 50. The program writes the read bytes to a separately authorized transcript, then computes the marks result using the existing typed console and imported rules. Stage the source and imports together. Place `policy.bin` beside the planned executable, with exact hexadecimal bytes `32 00 ff 0a`. Use new paths for the executable and `transcript.bin`. [Byte I/O entry point](../../examples/evolution/declarative/mission/byte-io.syl) · File authority decision

```powershell
syle build --edition evolution byte-io.syl -o mission-byte-io.exe
syle run .\mission-byte-io.exe --input entry::reference=policy.bin --output entry::transcript=transcript.bin
```

Feed the UTF-8 bytes for `été\ntrue\n42\n75\n84\n` through redirected stdin. Expect UTF-8 stdout with LF after every line, empty stderr and exit 0.

```text
Pass threshold: 50; policy bytes: 4
Enter the course name, merit flag, and three marks
Course été (palindrome: true)
Passing: 2 of 3; points: 159
Award: 15; settled cost: 181
355
```

Expect `transcript.bin` to contain the same four bytes as `policy.bin`. The expected SHA-256 for each is `1daa6ad962d07a119da56e0b45afe781a24995f7cb64475e29fefd264d40ea64`. Record the build and launch commands, input and output hashes, exact stdout and stderr, and exit status. **Local P64 fixture · Completed.** Windows P64 replayed the exact output, empty stderr, exit 0 and matching four-byte file hashes on the development host. All nine earlier fixtures also replayed. **Candidate package replay · Unverified.** Engineering report · Exact receipt

## Founder decision brief

These proposals require founder decisions for the January 10, 2027 engineering target or its Sankranti fallback. Use the existing SYL-026A inventory for prior grammar, API, authority and release decisions, with the SYL-027 and SYL-028 opt-in Evolution development decisions for structured returns and loop control. Existing founder decision inventory · Structured returns decision · Loop control decision

- **Permanent grammar and edition scope · Blocked.** Decide whether to include structured Return in the supported opt-in Evolution scope proposed through SYL-026A. The increment covers complete Return statements in function If, While, Repeat and For each blocks, exact declared result types, continued static checking and one required final outermost Return. If adopted, record the bounded FN-083 and FN-084 Evolution compatibility transition alongside the archived verdicts. The candidate keeps Genesis frozen and default. [Structured returns rules](../../specification/evolution/EVOLUTION-v0.0.2.md#structured-function-returns) · Permanent grammar inventory
- **Permanent loop transfer scope · Blocked.** Decide whether to include the exact contextual Exit and Continue phrases and their ownership rules in the same supported opt-in Evolution scope. Record the statement-loop target restriction, placement diagnostics, ordinary identifier and assignment compatibility, and the declared-edition replay requirements with the decision. [Structured loop rules](../../specification/evolution/EVOLUTION-v0.0.2.md#structured-loop-transfers) · Permanent grammar inventory
- **Permanent mutable traversal scope · Blocked.** Decide whether to support the exact `For each mutable` statement forms for owned and eligible exclusive borrowed scalar arrays in opt-in Evolution. Record compatibility for ordinary binders named `mutable`, bounds, access restrictions and cleanup rules with the decision. [Mutable traversal rules](../../specification/evolution/EVOLUTION-v0.0.2.md#mutable-scalar-array-traversal)
- **Permanent expression extension scope · Blocked.** Decide whether to include the bounded source-local `Define expression` and `Use expression` headers in the supported opt-in Evolution edition. Record exact version selection, limits, conflict and assignment rules, target visibility, ordinary call semantics and the compatibility obligation. Cross-module grammar packages and block-local activation remain deferred. [Extension rules](../../specification/evolution/EVOLUTION-v0.0.2.md#versioned-expression-extensions) · Extension decision
- **Permanent interactive I/O scope · Blocked.** Decide whether to include the typed read forms and multi-operand Display in the supported opt-in Evolution edition. Record the grammar and legacy compatibility, record limits and validation codes, Text ownership, fatal runtime faults, write ordering, and the redirected and Windows console behavior with the decision. Interactive I/O decision
- **Permanent byte I/O and assertion scope · Blocked.** Decide whether to include module-local file claims, host grants, bounded byte input and output, and Boolean assertions in the supported opt-in Evolution edition. Record grant validity and denial, declaration-site effects, create-new output and partial-file behavior, the controlled faults and resource obligations, and the distinction between P64 native file I/O and P32 observer semantics. Trusted native adapters retain process-level authority. Byte I/O decision
- **Product library · Blocked.** Decide whether to support the 22-function candidate in versioned, explicitly imported `math`, `arrays` and `text` source modules. Approve the API scope, compatibility commitment and distribution form before product promotion. [Candidate decision](../decisions/ADR-0017-minimal-library-and-authority.md) · [API contract](../library/API.md)
- **Authority boundary · Blocked.** Decide whether to include the bounded development adapter bridge alongside compiler access to authorized local sources and trusted tools, program console and audited library effects. Record the caller's trust in the adapter, exact grant and digest, allowed ABI and target, kit provenance and denial rules. General file, network and process capabilities still require separate grant, denial and enforcement rules. [Candidate authority inventory](../library/AUTHORITY.md) · [Authority question](../../specification/OPEN-QUESTIONS.md#q-06)
- **Bounded January acceptance · Blocked.** Approve an offline candidate limited to the agreed Evolution grammar and library, native Windows x64 P64 and frontend and observer P32. Require exact Mission channels, historical compatibility, independent safety review, resource accounting against the existing limits and reproducible CLI package instructions. Decide whether to include the bounded foreign adapter profile and how the 128 KiB mapped search table and unmeasured resident memory affect qualification. [Engineering target](../../ROADMAP.md#mission-sankranti) · Mapped image measurements
- **Independent clean-host qualification · Unverified.** Reproduce the approved candidate, compatibility corpus and native results for the proposed ten-fixture set on a separately provisioned Windows host. Record the toolchain, authorized file and adapter inputs if included, and exact observations independently of local evidence. Status remains `SECOND_HOST_VERIFICATION_NOT_PERFORMED`. [Qualification procedure](../library/QUALIFICATION.md)
- **Licensing · Blocked.** Decide the project license and complete the redistribution review for the approved package. [Distribution gates](../distribution/GENESIS-DISTRIBUTION.md)
- **Public release · Blocked.** Authorize publication separately for the licensed, qualified candidate. [Distribution gates](../distribution/GENESIS-DISTRIBUTION.md)

## Package and independent-host preflight

1. **Freeze the approved scope and inputs.** Record the founder-approved language and limits, the optional library's API version, export and reachable-authority ledgers, the supported Windows x64 prerequisites and the versioned acceptance manifest. Include all eight Mission fixtures and their imports, exact channels and statuses, declared-edition compatibility, refusal and failure cases, ownership and resource checks, and distinct P64 native and P32 semantic expectations. Include SYL-028 cases for contextual names and assignment boundaries, misplaced phrases, nearest-loop selection, dormant suffixes, incompatible ownership joins, Repeat counter progression, For each index progression and traversal-loan end or retention. Include SYL-028A cases for ordinary `mutable` binders, same-source conflicts, exact index and visit order, exclusive reborrow restoration, and ordinary, Continue, Exit, Return and fault cleanup. Retain the allocation, release, owner transfer and access receipts for instrumented runs, including each mutable traversal and element access start and end. For SYL-029, capture exact version activation, inactive definition and unrelated-source compatibility, ordinary identifiers and assignment boundaries, unavailable activations and active prefix conflicts, and canonical typed IR parity with the direct call. Compare argument order, ownership and effect or fault observations with the conventional expression. The proposal uses the existing explicit `math`, `arrays` and `text` imports and the existing compiler and program authority inventory. Product scope, authority policy and measurement budgets still require rulings. Decision inventory · [Library authority inventory](../library/AUTHORITY.md) · Extension decision

   For SYL-029A, freeze the input bytes and stream observations for required and recoverable reads, mixed legacy and typed reads, and streamed Display. Include CRLF, EOF, malformed UTF-8, record size limits and drain, P32 and P64 Int boundaries, and sequential operand effects including the prefix retained on a later fault. Record the Text allocation, transfer and release receipts, including cleanup for a fault after output begins. Include distinct P64 redirected-byte and real Windows console input runs, plus declared-edition compatibility and reachable console effects through resolved calls. Interactive I/O decision

   For SYL-030, include the ninth fixture if its scope is approved. Freeze the trusted adapter sources, C declarations, MSVC compiler version and invocation, object bytes or their build provenance, grant IDs and relative paths, staged order and SHA-256 receipts. Keep build and runtime streams separate. Include missing and unused grants, exact symbol matching, invalid object and signature refusals, P32 frontend rejection and regular Genesis and Evolution builds with no adapters. Include a separate successful run that combines typed console input, imported calls and foreign results in a Syle computation. [Native interoperability fixture](#native-interoperability-fixture)

   For SYL-031, include the tenth fixture if its scope is approved. Freeze the grant keys and relative paths, physical file identity and create-new checks, exact redirected input and binary policy and transcript hashes. Replay default denial, direction mismatch, unauthorized cross-module use, duplicate or substituted inputs, empty and partial transfers, invalid ranges and byte values, deterministic I/O failures, cleanup, the retained output prefix and declared-edition compatibility. Record Windows P64 launch and native resource receipts separately from P32 semantic checks with virtual files. [Capability-secured byte I/O fixture](#capability-secured-byte-io-fixture)

2. **Stage one identified offline package.** Record source and lock digests, the compiler binary, approved sources and examples, the versioned offline install, check, build and run guide, notices and a SHA-256 manifest for the staged inputs and files. Keep the proprietary Microsoft toolchain as a documented external prerequisite. Run the frozen acceptance manifest against the actual package, retaining its provenance, exact observations and resource receipts. The Genesis staging workflow is available as a starting point. An approved Mission manifest, a staged Mission artifact and local package receipts remain pending. [Genesis staging procedure](../distribution/GENESIS-DISTRIBUTION.md#prepare-the-local-candidate) · Prior audit closure criteria
3. **Provision and replay on a separate Windows x64 host.** Obtain founder authorization and host-owner permission. Record OS, CPU, NTFS scratch location, MSVC, Windows SDK, and Rust, Cargo and Node versions where used. Stage the locked offline dependency cache before disconnecting. Verify transferred source and executable hashes through the approved provenance record, then record the separately built compiler's digest, the invocations, raw stdout and stderr, status, diagnostics and resource receipts. Exercise independent two-module composition and offline installation, compiler build and native execution. The host, authorization and exact replay receipts remain pending. The `P05` and `P12` gates account for 19 unearned readiness points. Status is `SECOND_HOST_VERIFICATION_NOT_PERFORMED`. [Host procedure](../library/QUALIFICATION.md) · [Distribution replay](../distribution/GENESIS-DISTRIBUTION.md#second-host-procedure) · Existing audit
