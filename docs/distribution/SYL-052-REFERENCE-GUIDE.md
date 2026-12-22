# SYL-052 Windows reference guide

**Guide revision 1 · Windows x64 Development Preview**

This guide documents a Windows x64 rehearsal of the SYL-051 Rust Development Preview reference compiler, which reports `syle 0.0.1`. The public repository contains the source and guide. The rehearsal bundle and raw receipts are retained locally. M09 scope, the designated product artifact and production qualification remain open. [Build from source](../../README.md#build-on-windows-x64)

## 1. Install and identify

Use a Windows x64 machine and a fixed local NTFS directory with trusted, stable ancestors. For separately authorized local evaluation of the rehearsal bundle, verify the independently supplied manifest digest, each member's size and SHA-256 and the compiler identity before use. Keep the directory intact. Use a separate working directory for source edits and executables. The rehearsal bundle uses the following layout.

```text
syle-0.1.0-qualification-candidate.1/
  bin/syle.exe
  library/core/{VERSION,math.syl,arrays.syl,text.syl}
  examples/
  editor/vscode/
  specification/
  docs/
  PACKAGE-MANIFEST.tsv
  BUILD-PROVENANCE.json
  SOURCE-INDEX.tsv
  notices/
```

From PowerShell, set the paths to the reviewed installation, digest and trusted installed toolchain. Use absolute paths for the MSVC x64 `link.exe` and Windows SDK x64 `kernel32.lib` and obtain them from the installed VC/SDK toolsets. Keep the package and pinned tools readable by the current user. The following commands use ordinary PowerShell variables and require no administrator privileges.

```powershell
$install = 'C:\Syle\syle-0.1.0-qualification-candidate.1'
$syle = Join-Path $install 'bin\syle.exe'
$expectedManifest = '<SHA-256 from the independently supplied receipt>'
$manifest = Join-Path $install 'PACKAGE-MANIFEST.tsv'
if ((Get-FileHash -LiteralPath $manifest -Algorithm SHA256).Hash -ne $expectedManifest) { throw 'Manifest identity mismatch' }
$members = Import-Csv -LiteralPath $manifest -Delimiter "`t"
foreach ($member in $members) {
    $file = Join-Path $install $member.path
    if ((Get-Item -LiteralPath $file).Length -ne [long]$member.bytes) { throw "File size mismatch for $($member.path)" }
    if ((Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash -ne $member.sha256) { throw "File digest mismatch for $($member.path)" }
}
$actualCount = @(Get-ChildItem -LiteralPath $install -File -Recurse -Force).Count
if ($actualCount -ne ($members.Count + 1)) { throw 'Unexpected package file count' }
& $syle --version
& $syle --help
$env:SYLE_LINK_EXE = 'C:\path\to\trusted\x64\link.exe'
$env:SYLE_KERNEL32_LIB = 'C:\path\to\trusted\um\x64\kernel32.lib'
$expectedLinker = '<linker SHA-256 from the reviewed tool inventory>'
$expectedSdk = '<SDK import library SHA-256 from the reviewed tool inventory>'
if ((Get-FileHash -LiteralPath $env:SYLE_LINK_EXE -Algorithm SHA256).Hash -ne $expectedLinker) { throw 'Linker identity mismatch' }
if ((Get-FileHash -LiteralPath $env:SYLE_KERNEL32_LIB -Algorithm SHA256).Hash -ne $expectedSdk) { throw 'SDK identity mismatch' }
$work = Join-Path $env:LOCALAPPDATA ('Temp\syle-guide-' + [guid]::NewGuid())
New-Item -ItemType Directory -Path $work | Out-Null
Copy-Item -LiteralPath (Join-Path $install 'examples') -Destination (Join-Path $work 'examples') -Recurse
Set-Location -LiteralPath $work
```

`--version` prints `syle 0.0.1`. The native compiler driver needs Windows system/VC runtimes. Frontend checks use its installed dependencies and require no linker. Native build requires the x64 linker, SDK import library and a fresh output filename on a same-volume hard-link-capable filesystem. Set both explicit toolchain paths together, or use the documented Visual Studio/Windows SDK discovery rules. Building from a source checkout additionally requires the pinned offline Rust/Cargo dependencies and tools. The prebuilt candidate already contains the compiler. The generated Windows x64 P64 executable needs the Windows loader and required system imports. No AI, cloud service, package registry or internet is required for compilation or program execution.

| Entry point | Edition | Supported target scope in this candidate |
| --- | --- | --- |
| `check` | Genesis default or explicit `genesis`, explicit `evolution` | P32 or P64 source checking |
| `build` | Genesis or explicit `evolution` | Windows x86-64 P64 native output |
| `fmt`, `fmt --check` | Genesis default, explicit Evolution | P32 or P64 source validation |
| `package lock/check/build` | Explicit Evolution package v1 workflow | Windows x64, checker P32/P64, native P64 |
| VS Code | Configured Genesis or Evolution | P32/P64 analysis, Windows P64 build |

P32 and P64 choose signed 32-bit and 64-bit Int semantics. The defaults are P64 and Genesis. This reference uses Genesis and Evolution. Decimal v1 still awaits qualifying native evidence. Supported Windows versions, release budgets and production authority remain M09 decisions.

## 2. Genesis, the default edition

In Genesis v0.0.1 create fresh bindings with `Let name be expression`, `name = expression` or the approved imperative equivalent. One final `Yield` supplies an Int result. Statements can be adjacent when grammar boundaries are unambiguous, or use line breaks and applicable optional periods. The symbolic and controlled-English forms follow the same canonical meaning. Arithmetic is checked, comparisons are typed, and a conditional expression checks both arms but evaluates its selected arm only.

```syle
Let left be 7
right = 5
total = left plus right
Yield if total > 10 then total else 0
```

The copies in `examples/english.syl`, `examples/symbolic.syl` and `examples/mixed.syl` use equivalent admitted forms. Reproduce the following from the working directory:

```powershell
& $syle check .\examples\english.syl --target p32
& $syle check --edition genesis .\examples\english.syl --target p64
& $syle build .\examples\mixed.syl -o .\genesis.exe
.\genesis.exe
```

Each valid check or build succeeds silently with status 0. The executable prints `12` and LF with status 0. The filename must be new. `Yield missing` is rejected with source diagnostic G001 and `Yield 1 / 0` is accepted for compilation but faults R002 on execution, writing `R002` and LF on stderr with status 1. P32 and P64 both check existing admitted sources against their different signed literal ranges. For example `Yield 2147483648` is refused for P32 and accepted for P64. Native P32 output is unsupported and exits 2. For the exact syntax and historical compatibility dispositions, follow the bundled `specification/genesis/GENESIS-v0.0.1.md`, `GRAMMAR.ebnf`, and the frozen conformance baseline.

## 3. Opt in to Evolution

Evolution v0.0.2 admits bounded structured control flow, typed functions, context-bound and scoped vocabulary, owned Text, scalar arrays and nominal scalar records, downward local modules, bounded generics and typed Option/Result. Use `--edition evolution` on every ordinary command for these forms. A file's extension does not select an edition. The default remains frozen Genesis.

```powershell
& $syle check --edition evolution .\examples\evolution\fibonacci.syl --target p32
& $syle check --edition evolution .\examples\evolution\fibonacci.syl --target p64
& $syle build --edition evolution .\examples\evolution\fibonacci.syl -o .\fibonacci.exe
.\fibonacci.exe
```

The result is `55` and LF. This program uses ordinary assignment, `While ... do` and `Set`, with lexical block scope. `If ... then ... End if`, `Repeat ... do ... End repeat`, `For each`, structured Return/Exit/Continue, contextual expressions and approved English comparisons and updates obey the exact development grammar.

```syle
total = 20
If total is at least 20 then
    Repeat 3 do
        Increase total by 5
    End repeat
    Decrease total by 4 - 2
End if
Yield total
```

The result is `33`. `Int` and `Bool` copy. Assignment, by-value calls and returns move `Text` and eligible owned values. A moved name must be reinitialized before a read. A `borrow Text` argument permits reads/forwarding during the call, and `borrow mutable Array<Int>` permits tracked exclusive mutation. Arrays contain Int or Bool, use zero-based checked indices and have a fixed runtime length of at most 4,096. A `Record` defines named scalar fields, and generic definitions are checked for the approved Int/Bool specializations. `Option`/`Result` are exhaustive Match forms with static checks for both arms and selected-arm evaluation, including the approved owned Text alternatives. `Display` gives ordered console output. `Read` supports approved required or recoverable typed console inputs. UTF-8 Text operations distinguish byte counts and Unicode scalar counts. `Sum of`, `Collect of` and `Count elements for` follow their stated evaluation rules. Consult the bundled `specification/evolution/EVOLUTION-v0.0.2.md` and its `GRAMMAR.ebnf` for exact forms, limits and edge behavior.

### Input and debugging example

Save the following as `input.syl` in the working directory. Use a UTF-8 source file.

```syle
Read label as Text
outcome = Read line as Int End read
number = Match result outcome with Ok value then value Error code then -code End match
Display label, " = ", number
Yield 0
```

```powershell
& $syle build --edition evolution .\input.syl -o .\input.exe
.\input.exe
```

Enter `Points` and `7` on separate lines. The result is `Points = 7` and `0`, each ending in LF. Inspect the input rule and the `.syl` source when an input record is invalid. For machine-controlled tests, redirect exact raw UTF-8 input bytes and capture stdout, stderr and process status separately. The guide replay supplies this exact two-line record.

For a source error, run `check` with the same edition and target as the intended build. Located diagnostics give the source path, range and byte spans, a stable diagnostic code, and additional locations when the rule calls for them. Correct the first relevant source error and check again. For a runtime fault, reproduce the exact input, preserve earlier output, capture the stderr fault code and `$LASTEXITCODE`, and inspect the associated checked operation or authority boundary. Build each attempted fix at a new output filename. `Display` can expose intermediate values and execution order. The extension has no Syle debug adapter for breakpoints, stepping or runtime value inspection in this candidate.

| Outcome | Meaning and action |
| --- | --- |
| 0 | Successful check/build, or normal executable completion with expected output. |
| 1 | Source/compile/I/O/link failure or controlled program fault. Read stderr, confirm which command produced the status, and use its diagnostic family. |
| 2 | CLI usage error or unsupported target. Recheck `--help`, edition and target. |
| G… / applicable Evolution family | Locate the source span and correct grammar, resolution or static type/ownership failure. |
| R… | Controlled runtime fault. R001 checked overflow and R002 division by zero are frozen Genesis faults. Evolution adds resource and I/O faults under its rules. |
| TC001–TC007 | Toolchain/discovery failure. Review the explicit absolute linker/SDK pair, x64 architecture, selected SDK version, file permissions, or linker-reported error. |
| FMT001 | Canonical formatting needed. Run `fmt` without `--check` on writable source after committing or saving a copy. |
| K001–K008 | Package metadata, identity, pin, conflict, lock, import, authority or capacity problem. Review the exact source/manifest/lock identities and permitted grants. |

The compiler must preserve an existing destination on a failed or racing build. A controlled executable fault retains preceding completed effects and suppresses subsequent output, with exact channel behavior specified for each fault. Use the original source bytes when reasoning about diagnostic offsets. Core Genesis accepts no executable comments. Evolution's current grammar also has no comment productions. Keep the edition explicit and use the established language forms rather than assuming other-language syntax. The Genesis source limit is 2 MiB, 65,536 source tokens plus EOF and 48 nested active expression calls under its frozen rule. Imported graph and Evolution resource limits are specified in its revision; distinguish compiler capacity and generated-program runtime bounds.

## 4. Local modules and optional library

The staged `examples/evolution/modules` tree contains `main.syl` and `calculations.syl`. The entry imports `"calculations.syl" as calculations`, then calls the exported `total(values: borrow Array<Int>)` with `[10, 20, 30, 40, 50]`. Each relative import is downward into the owning source tree. Calls through a module alias require the exact exported name. Build from any current directory with explicit paths to the entry and fresh output.

```powershell
& $syle check --edition evolution .\examples\evolution\modules\main.syl --target p32
& $syle build --edition evolution .\examples\evolution\modules\main.syl -o .\modules.exe
.\modules.exe
```

The program prints `150` and LF. For the versioned optional library `0.0.1-candidate`, use the staged `library/core` files. Copy `VERSION`, `math.syl`, `arrays.syl` and `text.syl` under a new project's `core` directory, or run the example's matching vendored copy. Imports and library effects remain subject to ordinary Evolution rules. The 22-export API contract covers checked integer math, scalar array queries/mutators and byte-oriented Text helpers; see the bundled library API for signatures and boundary behavior.

```powershell
& $syle check --edition evolution .\examples\evolution\library-demo\statistics.syl --target p32
& $syle build --edition evolution .\examples\evolution\library-demo\statistics.syl -o .\statistics.exe
.\statistics.exe
```

It reports 5 readings, integer mean 4, largest deviation 8 and final 0 with the source's exact labels. Core-only Genesis requires no library tree. Standalone Evolution supports scoped directional byte I/O through the explicit `syle run <trusted.exe> --input key=relative/path --output key=relative/path` host launcher, fresh target output and the approved `Require` declarations. Optional native scalar C adapters require the declared Windows x64 ABI and an explicit `--adapter name=relative/path.obj` grant for a P64 build. Adapter code runs with the executable's host process authority. Review the supplier and object digest before granting access. P15 release-authority acceptance and the proposed Syle-authored source path for native interoperability remain open.

## 5. Package v1 — explicitly pinned offline dependencies

Create `demo` in the working directory with exactly this shape, using local ASCII manifest fields with one space and LF. Dependency source belongs under its vendored `src` directory. The root imports the dependency entry only through its direct exact pin.

```text
demo/Syle.package
demo/main.syl
demo/packages/arithmetic/Syle.package
demo/packages/arithmetic/src/lib.syl
```

Set up the example with PowerShell. `WriteAllText` uses UTF-8 without a BOM and the strings below add an LF after every record.

```powershell
$demo = Join-Path $work 'demo'
$vendored = Join-Path $demo 'packages\arithmetic'
New-Item -ItemType Directory -Path (Join-Path $vendored 'src') -Force | Out-Null
$utf8 = [Text.UTF8Encoding]::new($false)
$libSource = Join-Path $vendored 'src\lib.syl'
[IO.File]::WriteAllText($libSource, "Export Function twice(value: Int) returns Int`n    Return value * 2`nEnd function`n", $utf8)
$libSha = (Get-FileHash -LiteralPath $libSource -Algorithm SHA256).Hash.ToLowerInvariant()
$libManifest = Join-Path $vendored 'Syle.package'
[IO.File]::WriteAllText($libManifest, "syle-package 1`nkind library`nname arithmetic`nversion 1.0.0`nedition evolution`nentry lib.syl`nauthority none`nsource lib.syl $libSha`n", $utf8)
$manifestSha = (Get-FileHash -LiteralPath $libManifest -Algorithm SHA256).Hash.ToLowerInvariant()
[IO.File]::WriteAllText((Join-Path $demo 'Syle.package'), "syle-package 1`nkind project`nname demo`nversion 1.0.0`nedition evolution`nentry main.syl`nrequires arithmetic 1.0.0 $manifestSha`n", $utf8)
[IO.File]::WriteAllText((Join-Path $demo 'main.syl'), ('Import "packages/arithmetic/lib.syl" as arithmetic' + "`nYield arithmetic::twice(21)`n"), $utf8)
& $syle package lock $demo
& $syle package check $demo --target p32
& $syle package check $demo --target p64
& $syle package build $demo -o .\demo.exe
.\demo.exe
& $syle package lock $demo --lock Review.lock
& $syle package check $demo --lock Review.lock --target p64
Get-FileHash -Algorithm SHA256 -LiteralPath (Join-Path $demo 'Syle.lock'),(Join-Path $demo 'Review.lock')
```

The pure arithmetic program prints `42` and LF, and the two locks match byte for byte. A lock publishes only to a fresh basename. Use the alternate name to review updates, compare actual hashes and replace the selected lock deliberately after review. Every listed dependency member is verified, including unused files. Hashes pin exact bytes; trust the publisher or local source provider separately. Exact direct pins determine import visibility. Check and build reread the stored lock and snapshots before any adaptive reuse. Ordinary root source changes are permitted within its project. Dependency edits require intentionally updating pins and reviewing a new lock.

The root can grant console channels to an exact dependency using `grant <name> <version> <manifest-sha256> <channels>` within its declared `authority none|stdin|stdout|stdin+stdout` ceiling. Dependency console authority defaults to denial. Every dependency with a reachable console effect, even a dormant/private helper, requires its own matching grant. Package v1 denies file capabilities and foreign adapters through the entire closure. It bounds the closure to 32 libraries, 16 edges of depth, 128 members, 2 MiB per source, 8 MiB total vendored sources and 1 MiB combined manifest/lock data. Physical source identity restrictions apply. See the bundled offline package v1 guide for precise metadata and the ADR-approved grant policy.

## 6. Canonical formatter

Create a writable ordinary `.syl` file containing the single line `Let left be 7 right=5 Yield left plus right` and LF. In PowerShell:

```powershell
[IO.File]::WriteAllText((Join-Path $work 'format.syl'), "Let left be 7 right=5 Yield left plus right`n", $utf8)
& $syle fmt --check .\format.syl
& $syle fmt .\format.syl
& $syle fmt --check .\format.syl
Get-Content -LiteralPath .\format.syl
```

The first command exits 1 with FMT001 and leaves the source unchanged. Formatting succeeds and produces:

```syle
Let left be 7
right = 5
Yield left plus right
```

The second `--check` succeeds. Choose `fmt --edition evolution --target p64 project.syl` for an Evolution entry. Formatting preserves original tokens, significant gaps, Text, operators and semantic meaning. It uses LF, a final LF and canonical indentation. Imports are snapshotted for validation and their bytes are retained. Invalid sources and `--check` keep the original bytes. In-place Windows formatting requires the documented file identity and ACL boundary and a trusted stable path. See `docs/FORMATTER.md` for its full contract.

## 7. VS Code and browser preview

For Desktop VS Code on Windows, launch the staged source extension with `code --new-window --extensionDevelopmentPath="$install\editor\vscode" "$work"`. In VS Code User Settings set **Syle: Compiler Path** to the absolute `$syle` path. Only trust a workspace you intend the compiler to read. Open the copied `.syl` source, set **Syle: Edition** (`genesis` or `evolution`) and **Syle: Target** (`p32` or `p64`), use the Problems panel, Go to Definition, symbols, semantic highlighting and Format Document. **Syle: Check Source** runs the native check, prompting to save modified sources. **Syle: Build Executable** asks for a fresh output path and requires P64. Read the **Syle** Output channel; launch the generated executable separately. Restricted Mode leaves the native-backed extension inactive. A source-only user install, if desired, copies `package.json` and `extension.cjs`, `native.cjs`, `rpc.cjs`, `server.cjs` to a new `syle-preview.syle-0.0.1` directory beneath the local VS Code extensions directory and reloads. No Marketplace installation is needed. Use the ordinary terminal/input/diagnostic workflow for debugging.

The separate Development Preview browser playground uses a bounded single-file Genesis/Evolution P64 profile in local WebAssembly. It accepts up to 32 KiB UTF-8 source, 64 KiB console input and bounded execution/output; formatting has a 32 KiB output limit. It runs validated supported operations using the worker, with no remote compiler or AI. It has no local module or package loader, no Windows native build output or native adapter/file authority, and no P32 selector in the current preview. A successful browser example is useful source-level evidence within that profile. Native conformance, owned-resource accounting and release qualification require their corresponding exact native receipts.

## 8. Release provenance, compatibility and removal

The Genesis v0.0.1 and opt-in Evolution v0.0.2 specifications, scoped ADRs and diagnostic references govern the corresponding edition. Keep edition, target, dependencies, source and compiler identities with any reproducible report. Compile supported unchanged programs under the same declared edition/target. Proposed compatibility changes and permanent release promises require explicit founder approval. The candidate uses the SYL-051 Rust reference compiler. M09's proposed qualifying ordinary check/build path requires qualified Syle-authored frontend phases for both editions, full active corpus and successor-producer evidence. The native V23 tagged ownership and Decimal gates, P08 candidate library replay, P15 authority policy, clean-host and separately authored implementation remain separately qualified or open according to their ledgers. A local candidate replay provides evidence for its exact artifact only.

To remove the copied source extension, close the development window, or remove the exact `syle-preview.syle-0.0.1` directory you created from the local extensions directory and reload VS Code. Clear the compiler path setting if that installation is being removed. Close any running program, move your own working projects and wanted build artifacts elsewhere, and remove the installed reference directory you created using File Explorer. The staged folder contains the compiler and its notices. Provision the linker and SDK separately.

The guide rehearsal uses the verified staged root, its manifest digest and the exact installed linker and SDK. It records raw stdout, stderr, exit status and artifact identities. The product needs a signed scope, a versioned published guide and a complete rehearsal for P09. P11 also requires the approved complete product corpus and replay against the designated artifact.
