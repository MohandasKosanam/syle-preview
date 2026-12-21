# Syle for VS Code

This source extension recognizes `.syl` files and provides compiler diagnostics, Go to Definition, document symbols, semantic highlighting and Format Document in the Windows desktop version of VS Code. It uses the Syle compiler installed on your machine.

## Try the extension from source

1. Build or obtain a trusted `syle.exe` from a Syle revision that includes the editor protocol.
2. In VS Code User Settings, search for **Syle: Compiler Path** and enter the full local path to that executable.
3. From PowerShell in this checkout, launch a development window for the extension. Replace the example workspace path with the folder you want to edit.

   ~~~powershell
   code --new-window --extensionDevelopmentPath="$PWD\editor\vscode" "C:\path\to\your\Syle project"
   ~~~

4. Trust the workspace if you intend to allow the compiler to read source files and their imports, then open a `.syl` file. The extension defaults to **Genesis** and **P64**. Set **Syle: Edition** to `evolution` for an Evolution project. Set **Syle: Target** to `p32` to analyze a source using the P32 integer bounds.

To keep the extension available in ordinary windows, copy `package.json`, `extension.cjs`, `native.cjs`, `rpc.cjs` and `server.cjs` into a new folder named `syle-preview.syle-0.0.1` under your local VS Code extensions directory (usually `%USERPROFILE%\.vscode\extensions`). Reload VS Code after copying the files. No package installation or Marketplace account is required.

## Use the editor and native commands

- Diagnostics and navigation follow the selected edition and target. For sources opened outside a workspace folder, open imported files in the editor to keep their changes in sync. Format Document returns editor edits for the current file using its VS Code line endings. Use the normal editor save and undo actions to manage those edits.
- Run **Syle: Check Source** from the Command Palette for the native CLI check of the active source. The command prompts before saving modified Syle input. Its output goes to the **Syle** Output channel.
- Run **Syle: Build Executable** to choose a new local `.exe` path and build the active source with P64. Building requires the compiler's Windows linker prerequisites. The extension passes the selected edition and target to the compiler, refuses an existing output and never launches the resulting program.

The language server starts in a trusted workspace when a compiler is configured in User Settings. The extension runs locally with the compiler and the VS Code runtime, without an AI service or network dependency.

## Extension-host verification

With Node available, run the integration checks against installed VS Code and a compiler from this revision.

~~~powershell
node editor/vscode/test/run.cjs "C:\path\to\Code.exe" "C:\path\to\syle.exe"
~~~

The runner creates separate temporary VS Code profiles for Restricted Mode and normal editor tests. It uses the installed desktop executable, keeps trust settings at their defaults and leaves the reports and VS Code logs in the temporary folders.
