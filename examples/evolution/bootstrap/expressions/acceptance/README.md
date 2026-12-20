# SYL-046 record analysis fixtures

`record-summary.syl` and `record-summary-conventional.syl` implement the same report. They read a required title, a recoverable search pattern, a numeric cutoff and a draft-selection flag. The two forms use the same module, examine the same Unicode scalars and report the same first occurrence. The report collects selected scores, counts them and adds them in traversal order.

`record-audit.syl` accepts a required title and search pattern and reports their scalar properties. It then computes a checked sum in input order. The width-specific fixtures reset the input limit to each profile's signed maximum to exercise the intermediate overflow before subtracting one.

The fixture command writes exact case IDs, profiles, input bytes, expected channel bytes, process status, source bytes, local modules and numeric results as tab-separated values. The byte columns use hexadecimal so malformed UTF-8, embedded NUL, CRLF and exact capacity records are reproducible.

```powershell
node tests/audit/syle-046-corpus.cjs --applications-tsv
```

| Input condition | Expected behavior |
| --- | --- |
| Unicode title and CRLF followed by valid Text, Int and Bool | Both reports read seven title scalars, find the match at scalar index 3 and return score 13. |
| Empty title and pattern records | Both reports accept empty Text and give palindrome true and first match 0. |
| Malformed or oversized recoverable Text | Both reports find the distinct fallback text for the recoverable error. The following typed reads remain synchronized. |
| Required title missing, malformed or oversized | Both reports preserve the header, emit `R003\n` to stderr and exit 1. |
| Invalid required Bool after two Text reads | Both reports preserve the header, emit `R003\n` to stderr and exit 1. |
| Data ending at EOF without a final delimiter | Both reports accept the final Bool record and complete the report. |
| Required Text at exactly 65,536 bytes | The audit accepts ASCII and four-byte scalars, including an exact-capacity supplementary-scalar pattern. Match offsets use scalar indices. |
| Embedded NUL and bare CR | The audit preserves both as scalar data. |
| Checked accumulation at the signed maximum | The audit preserves preceding output and the partial `Checked total ` fragment, emits `R001\n` to stderr and exits 1. |

The cases record planned P64 native observations and P32/P64 semantic expectations. The source and fixture data alone confer no native emission or qualification authority.
