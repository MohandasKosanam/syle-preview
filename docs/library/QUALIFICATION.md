# Independent Windows qualification for the library candidate

**Status** — `SECOND_HOST_VERIFICATION_NOT_PERFORMED`. SYL-020 has no available authorized, independently provisioned Windows host. A separate process, output directory or checkout on the development machine does not establish second-host evidence. Obtain separate founder authorization and the host owner's permission before scheduling or running this procedure. [Genesis prerequisites and second-host baseline](../distribution/GENESIS-DISTRIBUTION.md#second-host-procedure)

## Provision and identify the test inputs

1. Use a genuinely independent Windows x64 installation. Record the run's UTC time, OS build and architecture, CPU, filesystem and drive type, Node version, MSVC x64 toolset and Windows SDK versions. Record Rust and Cargo versions if building the compiler there. Use a fixed local NTFS path for sources and a fresh scratch path outside synchronized directories on a volume that supports same-volume hard links.
2. Obtain the authorized SYL-020 source snapshot, exact acceptance manifest and supplied compiler through a trusted transfer. Verify their hashes against an approved provenance record received through a trusted channel. Record the source snapshot and dependency lock provenance. Check the library version and preserve all source bytes and exact file-name case. Copy normal files into the project and use trusted directories for both sources and toolchain components. The demo's `core` files must match the canonical candidate files.
3. Follow the Genesis guide for the VC runtime, x64 MSVC linker, x64 SDK `kernel32.lib` and optional `dumpbin.exe`. Provision Node for the audit. Building from source additionally requires the Windows x64 MSVC Rust target and the locked Cargo cache. Complete any authorized provisioning before going offline. For a fresh host build use the existing locked-offline gates and record the resulting local artifact digest separately. Preserve scope and results for the supplied artifact and any locally built artifact independently.
4. Disconnect the host from the network or use a trusted host policy that disables network access for the run and record which was used. Use exact absolute paths to the trusted MSVC linker, SDK import library, compiler executable and scratch directory. Capture SHA-256 for the exact `syle.exe` on that host before and after each run. For a transferred binary compare that value to the independently obtained expected digest. A fresh build may have a different image hash even when the source, lock and application behavior agree.

## Run the offline acceptance suite

From the verified source snapshot root in PowerShell, assign `$compiler020`, `$linker020`, `$kernel020`, `$dumpbin020` and `$scratch020` to the actual absolute paths on the second host. `$scratch020` must be an existing directory. `$dumpbin020` is optional for execution. Supply it to include independent image import inspection.

```powershell
$env:SYLE_LINK_EXE = $linker020
$env:SYLE_KERNEL32_LIB = $kernel020
Get-FileHash -Algorithm SHA256 -LiteralPath $compiler020
node tests/audit/library-native.cjs $compiler020 $scratch020 $dumpbin020
$auditExit020 = $LASTEXITCODE
Get-FileHash -Algorithm SHA256 -LiteralPath $compiler020
$auditExit020
```

The acceptance driver prints the absolute path of its `observations.json` on success. It creates a fresh work directory and starts compiler and program processes with an empty PATH. It expects silent successful P32 frontend checks and P64 native builds. It runs the previously verified two-module total and the library applications for statistics, student marks, integer-cent transactions, interactive duplicate and empty inputs, UTF-8 Text composition and controlled R001 propagation. The [manifest](../../tests/data/library-applications.tsv) specifies the exact input and expected output bytes in hexadecimal and the expected process exit for each row. The image checks cover Windows x64 PE32+ format and 1,048,576 bytes of stack reserve. With `dumpbin`, the driver additionally checks the `KERNEL32.dll` import dependency and retains the reports. This suite exercises frontend checking for P32 and execution for P64. [Target support](../../specification/evolution/EVOLUTION-v0.0.2.md#functions-and-calls)

Attach the host inventory, provenance, exact artifact and input hashes, actual invocation and exit, `observations.json`, and optional import reports to the qualification record. Record any discrepancies and which operations and host configurations were exercised. A successful run contributes independent clean-host evidence for the tested artifacts and cases. Public distribution and licensing remain separate decisions. Local SYL-020 evidence
