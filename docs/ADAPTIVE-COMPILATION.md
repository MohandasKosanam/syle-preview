# Adaptive compilation sessions

On Windows x64, `syle compile-session full|incremental|cached|parallel` keeps one local compiler process open for a sequence of checks and builds. Select a mode at startup. Ordinary `syle check` and `syle build` keep their one-shot behavior and default to Genesis. The browser playground keeps its local WebAssembly workflow.

| Mode | Behavior |
| --- | --- |
| `full` | Lexes and parses every reachable source on each request and checks the project sequentially. |
| `incremental` | Reuses the latest successful parse at each source path when bytes, edition, profile and entry/import role match. It discards changed and unused path entries. |
| `cached` | Reuses successful parses by content, edition, profile and entry/import role, including restored contents or the same content under another path. It verifies the compiler version, cache schema and exact source bytes on lookup. |
| `parallel` | Lexes, parses and resolves in order, then checks batches of function bodies using up to four workers including the calling thread. It consumes results and reports diagnostics in source order. The calling thread handles any batch whose worker could not start. |

Every compilation request rereads and validates the entry and applicable imports, rebuilds the import graph and repeats name resolution, typing, ownership checks and IR validation. The reuse modes keep only successful lexer and parser results in the process, with a maximum of 64 entries and 48 MiB of accounted cache storage. The cache leaves no persistent artifacts. Each native build emits and links a fresh executable.

## Protocol

Send one UTF-8 request per stdin line and separate fields with literal tabs.

- Check fields in order are `check`, `genesis|evolution`, `p32|p64` and the absolute `.syl` path.
- Build fields in order are `build`, `genesis|evolution`, `p64`, the absolute `.syl` path and a new absolute `.exe` path.
- Package check fields are `package-check`, `evolution`, `p32|p64` and the absolute project directory.
- Package build fields are `package-build`, `evolution`, `p64`, the absolute project directory and a new absolute `.exe` path. Both package requests revalidate the entire declared closure and canonical `Syle.lock` before parse reuse. [Offline package guide](OFFLINE-PACKAGES.md)

Specify the edition and profile on each request. Use absolute drive-letter paths on Windows. Paths may contain spaces. The line limit is 32 KiB including its terminator. Native builds use the ordinary trusted Windows linker and SDK. Use ordinary `syle build` for adapter grants. Run generated executables separately. [Windows prerequisites](distribution/GENESIS-DISTRIBUTION.md)

From the checkout in PowerShell, with `$syle` set to the path of the compiler:

~~~powershell
$entry = (Resolve-Path -LiteralPath 'examples/mixed.syl').Path
$output = Join-Path $env:TEMP ('syle-session-' + [guid]::NewGuid() + '.exe')
@(
    "check`tgenesis`tp64`t$entry"
    "check`tgenesis`tp64`t$entry"
    "build`tgenesis`tp64`t$entry`t$output"
) | & $syle compile-session cached
~~~

The process flushes one JSON reply per line within the limit. For this single-source example, the first check reports `parsed: 1` and `reused: 0`. The second check and build report `parsed: 0` and `reused: 1` if the source stays the same. Closing stdin ends the session. A malformed line receives reply status 2. An oversized request ends the process with status 2.

| Field | Meaning |
| --- | --- |
| `status` | Request status. 0 indicates success, 1 a compiler or I/O failure and 2 a request or usage error. |
| `diagnostic` | Empty on success. On error, the diagnostic includes its final newline in the JSON string. |
| `parsed` | Number of lex/parse attempts, including failed attempts. |
| `reused` | Number of source units using a cached parse. |
| `invalidated` | Entries discarded when a path's source or compilation identity changes or when a previous path entry is unused. Capacity evictions are excluded. |
| `rejected` | Selected cache records discarded for stale schema or compiler metadata, or inconsistent source bytes for the matched key. |
| `workers` | Workers used for function checking, including the calling thread. Zero indicates the stage was never reached. |
| `elapsedNs` | Request processing time including native build work when applicable, excluding input reading, reply formatting and process startup. |

## Reproduce on Windows

The audit compares ordinary and session checks, diagnostics and native observations across source, import, vocabulary and target changes. The benchmark records compiler and fixture identities, process startup, check and build timing, native execution, and the measured process's peak working set. [Audit source](../tests/audit/adaptive-compilation.cjs) · [Benchmark source](../benchmarks/adaptive-compilation.cjs)

~~~powershell
node tests/audit/adaptive-compilation.cjs $syle
node benchmarks/adaptive-compilation.cjs $syle 7 local-release
~~~

Preview scope covers Genesis and opt-in Evolution checks at P32 and P64 and Windows x64 P64 native builds. The founder approved the 22-export product library selection. P08 still requires the exact product artifact and essential services ledger, along with replay of core-only behavior and every shipped export on that artifact. [Preview evidence](PREVIEW-EVIDENCE.md)
