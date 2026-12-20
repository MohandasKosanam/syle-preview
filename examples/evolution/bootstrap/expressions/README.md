# SYL-046 expression compiler profile

This opt-in Evolution profile carries the two approved standalone Text phrases through Syle-authored parsing, resolution and lowering. The scanner is shared with the preceding profile. The ordinary Text intrinsics supply Unicode scalar semantics. ADR-0046 · ADR-0020

The ordered closures use `expanded/scan.syl`, `expanded/phrases.syl`, `expanded/vocabulary.syl`, and the existing `scanner` page and storage modules where imported. The analyzer and lowerer share `text-phrases.syl` to validate the original phrase and operand byte spans. Parsed frames are SYEP v9 and resolved projects and frames are SYGR and SYER v11. The validated source-free canonical format remains SYGI and SYEI v14. The manifest pins the expression profile separately from the previous integrated v14 bootstrap. Expression manifest

## Reproduce semantic observations

Run from the repository root with a task-local `CARGO_TARGET_DIR` outside the synced checkout. For each width, create an empty, absolute evidence directory and set `SYLE_EXPRESSION_EVIDENCE` and `SYLE_EXPRESSION_WIDTH` to that directory and `32` or `64`. Set `SYLE_EXPRESSION_G3_REPLAY` to the retained G3 replay directory with all four exact `.syms` and `.sygi` role pairs and the capacity fixtures. The test interprets the G3-produced compiler IR and then runs the resulting expression-profile compiler on its complete source projects again.

~~~powershell
cargo test --lib --release --locked --offline expressions_compiler_self_replay -- --nocapture
~~~

For each of the following tests, use a fresh `SYLE_EXPRESSION_EVIDENCE` directory and point `SYLE_EXPRESSION_COMPILERS` to the matching `expression-self-replay` directory from the previous command. Set `SYLE_EXPRESSION_CORPUS` to an absolute path after generating the fixture TSV.

~~~powershell
node tests/audit/syle-046-corpus.cjs --tsv > $env:SYLE_EXPRESSION_CORPUS
cargo test --lib --release --locked --offline expressions_seeded_and_application_corpus -- --nocapture
cargo test --lib --release --locked --offline expressions_exact_capacity_and_handoffs -- --nocapture
cargo test --lib --release --locked --offline expressions_malformed_phrase_handoffs -- --nocapture
cargo test --lib --release --locked --offline expressions_required_text_fault_cleanup -- --nocapture
~~~

The corpus records native expected channels. These commands compare typed operations, source origins and semantic observer outcomes against the production reference. Native application and compiler acceptance requires a separate ADR-0046 authorization. Engineering evidence
