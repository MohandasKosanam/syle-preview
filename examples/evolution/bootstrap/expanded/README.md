# SYL-043 expanded bootstrap profile

This observation profile composes the SYL-043 Boolean collection rules, copyable scalar optional values and typed errors, bounded Int/Bool specialization, owned UTF-8 Text, ordinary Text intrinsics, and source-local expression vocabulary. It carries typed phrase calls through the analyzer and removes the phrase selector during lowering. It uses SYET v5, SYEP v7, SYGR/SYER v9 and canonical SYGI/SYEI v13. Engineering report

Stage a flat source closure for each compiler role. Copy the relevant files from this directory and the shared helpers from [the scanner directory](../scanner). Preserve each basename and select the role file as the entry in the project snapshot.

| Role | Expanded sources | Shared helpers |
| --- | --- | --- |
| Scanner | `scan.syl` | `source-pages.syl` |
| Parser | `parse.syl`, `phrases.syl` | `code-pages.syl`, `source-pages.syl`, `storage.syl` |
| Analyzer | `analyze.syl`, `catalog.syl`, `graph.syl`, `phrases.syl`, `vocabulary.syl` | `code-pages.syl`, `source-pages.syl`, `storage.syl` |
| Lowerer | `lower.syl`, `phrases.syl`, `vocabulary.syl` | `code-pages.syl`, `source-pages.syl`, `storage.syl` |

The parser has directional read grants for the same source snapshot and its token tape. The lowerer rechecks the source-local registry, active version, target identity and argument arity before canonical publication. The bounded pipeline checks the original snapshot and preserves callable and operand origins. Source-aware observation and the independent source-free reader have separate roles. Vocabulary decision

The `student-report.syl` and `student-report-conventional.syl` applications share `selection.syl`. They exercise owned Text, Text loans, a typed result, a generic direct import and an exclusively borrowed Bool traversal. They select the same student records and lower to the same operations. The `unicode-search.syl` and `student-evaluation.syl` examples focus on narrower portions of the same profile. [Application sources](acceptance)

One exact Windows x64 P64 generation and both report applications passed independent local acceptance under ADR-0043. The fresh tools matched their full source projects at both semantic widths and reproduced both approved report images before linking. Acceptance results
