# Offline packages

Package v1 is an explicit Windows x64 Development Preview workflow for Evolution. It uses the same compiler frontend, ownership checks and typed IR as ordinary Evolution projects. Existing local imports, Genesis defaults, the browser playground and the VS Code extension keep their existing entry points.

## Set up a project

Place `Syle.package` and your entry source in a fixed local project directory with trusted, stable ancestors. Provision each dependency under `packages/<name>/`, with its manifest at `Syle.package` and its listed sources beneath `src/`. Establish trust in the exact manifests and files through a channel you control. A digest pins bytes. Publisher identity and permission to use the console require separate decisions.

Use this manifest format with one ASCII space between fields and LF at the end of each record. Replace the angle-bracketed values with SHA-256 digests of the exact files. The example application imports a pure arithmetic library.

```text
demo/
  Syle.package
  main.syl
  packages/
    arithmetic/
      Syle.package
      src/
        lib.syl
```

### Root manifest

```text
syle-package 1
kind project
name demo
version 1.0.0
edition evolution
entry main.syl
requires arithmetic 1.0.0 <arithmetic-manifest-sha256>
```

### Library manifest

```text
syle-package 1
kind library
name arithmetic
version 1.0.0
edition evolution
entry lib.syl
authority none
source lib.syl <lib-source-sha256>
```

### Library source

```syle
Export Function twice(value: Int) returns Int
    Return value * 2
End function
```

### Root source

```syle
Import "packages/arithmetic/lib.syl" as arithmetic
Yield arithmetic::twice(21)
```

Hash the library source first, write its library manifest, then hash that manifest and write the root pin. PowerShell's `(Get-FileHash <path> -Algorithm SHA256).Hash.ToLowerInvariant()` reports the required lowercase digest. Use three exact version components, optionally followed by a lowercase prerelease suffix. Sort each `requires`, `source` and `grant` group by its package name or source path.

```powershell
syle package lock .\demo
syle package check .\demo --target p32
syle package check .\demo --target p64
syle package build .\demo -o .\demo-out.exe
.\demo-out.exe
```

The executable prints `42` and a newline. The compiler reads only local files. It reports missing or altered declarations, refuses conflicts and cycles and checks all dependency members listed by the resolved manifests. Each library must list its exported entry. Another package may import that entry only with a direct exact pin. Ordinary imports stay downward and local to their owner. Add a separate direct pin when you need a dependency reached through another package.

## Review dependency changes

The lock records the resolved graph, source digests and grants in canonical order. Check and build verify the selected lock against freshly checked manifests and sources. Use a fresh alternate name to review updates.

```powershell
syle package lock .\demo --lock Review.lock
syle package check .\demo --lock Review.lock --target p64
```

Compare the locks and replace the old one deliberately after your review. Lock publication requires a new basename. Build to a fresh executable path in a trusted local directory using your provisioned Windows x64 linker and SDK. A locked project still allows ordinary edits to its own local Syle files. Dependency source edits require intentionally updating source and manifest pins and reviewing a new lock.

## Dependency authority

A library declares its console ceiling as `none`, `stdin`, `stdout` or `stdin+stdout`. Only the root can grant access, with `grant <name> <version> <manifest-sha256> <channels>`. The grant applies to that exact dependency identity and must fit within the library's declared ceiling. The default is denial of both channels. A dependency calling another dependency that can reach a console operation needs its own matching grant. This rule also applies to private, dormant and recursive functions. The root retains its ordinary console channels, and runtime faults follow the existing stderr and exit contracts. Package mode denies file capability declarations and foreign adapters throughout the compile.

The resolver bounds the declared closure to 32 dependency libraries, 16 edges in depth, 128 members, 2 MiB per source, 8 MiB total vendored source and 1 MiB combined manifest and lock metadata. Existing reachable compiler graph limits also apply. Frozen package sources are read from checked local snapshots. Reparse points, recalled files, alternate streams and hard-linked inputs are rejected.

Package commands report diagnostics in the K001–K008 range for metadata, local source identity, pin mismatch, conflict, lock, imports, authority and capacity. Language diagnostics retain source spans. Package sessions use the same validation rules on every request. [Adaptive compilation protocol](ADAPTIVE-COMPILATION.md) · [Qualification runner](../tests/audit/package-qualification.cjs)

Run the Windows qualification corpus from the checkout with `node tests/audit/package-qualification.cjs $syle`. You can supply the linker and SDK import library as the second and third arguments to record their exact identities with the results.
