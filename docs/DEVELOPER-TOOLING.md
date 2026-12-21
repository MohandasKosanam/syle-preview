# Syle tooling for VS Code

The SYL-049 source extension provides compiler diagnostics, Go to Definition, document symbols, semantic highlighting and Format Document for `.syl` files in desktop VS Code on Windows. It runs locally with a trusted `syle.exe` built from a checkout that includes the editor protocol. It uses the VS Code runtime and has no AI or network dependency. [Build the compiler](../README.md#build-on-windows-x64) · [Preview evidence](PREVIEW-EVIDENCE.md#desktop-vs-code-tooling)

## Install from source

1. Build `syle.exe` from this checkout. Open VS Code User Settings, search for **Syle: Compiler Path**, and enter the absolute local path to the trusted executable.
2. From the checkout in PowerShell, open an extension development window. Replace the example project path with your local workspace folder.

   ~~~powershell
   code --new-window --extensionDevelopmentPath="$PWD\editor\vscode" "C:\path\to\your\Syle project"
   ~~~

3. Trust the workspace if you want the local compiler to read its Syle sources and resolved imports. Open a local `.syl` file. **Syle: Edition** defaults to `genesis`. Choose `evolution` for opt-in Evolution. **Syle: Target** defaults to `p64`. Choose `p32` to check sources with P32 integer bounds.

For use in an ordinary VS Code window, copy `package.json`, `extension.cjs`, `native.cjs`, `rpc.cjs` and `server.cjs` from `editor/vscode` into a new folder named `syle-preview.syle-0.0.1` under the local VS Code extensions directory, usually `%USERPROFILE%\.vscode\extensions`. Reload VS Code after copying the files. This preview is distributed as source. Marketplace and Decimal v1 support are outside its scope. [Extension source and setup](../editor/vscode/README.md)

## Edit and navigate

- Compiler errors appear in the editor and Problems panel with source ranges and related locations when available. Analysis uses current versions of open local Syle files. Outside a workspace folder, open imported files to keep their edits in sync.
- Use **Go to Definition** on lexically resolved names, imported paths, module aliases, qualified exported calls and resolved scoped vocabulary phrases. A phrase operand follows its own lexical binding. Use document symbols to browse declarations and semantic highlighting to see compiler-classified tokens.
- When a source or its project fails validation, the compiler reports the error and withholds navigation results for that analysis. For example, a qualified call to a private imported function receives a diagnostic and gives no definition target. Correct the error and let analysis refresh.
- **Format Document** applies the canonical formatter to the current file, preserving its VS Code line endings. Review, save or undo the edit using the editor. [Formatting contract](FORMATTER.md)

## Check or build on Windows

Run **Syle: Check Source** from the Command Palette to invoke the native CLI for the active file in a trusted workspace. The extension prompts before saving modified Syle inputs for native commands and reports results in the **Syle** Output channel.

Run **Syle: Build Executable** with `p64` selected and the Windows x64 linker and SDK prerequisites available. Choose a new local `.exe` path. The extension refuses an existing output and leaves execution to you. Restricted Mode keeps the extension inactive. [Windows prerequisites and troubleshooting](distribution/GENESIS-DISTRIBUTION.md)

## Reproduce the desktop checks

With Node available, launch the extension-host checks from the repository root using the absolute paths to installed VS Code and the compiler from this revision.

~~~powershell
node editor/vscode/test/run.cjs "C:\path\to\Code.exe" "C:\path\to\syle.exe"
~~~

The runner creates temporary VS Code profiles and stores each host report and log in its corresponding temporary folder. The verified development configuration used desktop VS Code 1.151.1 on Windows. [Extension-host fixtures](../editor/vscode/test/host.cjs) · [Observed results](PREVIEW-EVIDENCE.md#desktop-vs-code-tooling)
