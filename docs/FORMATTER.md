# Canonical Syle formatting

SYL-048 defines an edition-aware, source-preserving formatter for frozen Genesis and ordinary opt-in Evolution. The founder approved this bounded formatter scope, including retaining the existing grammar's comment restrictions. The formatter changes layout only and does not introduce new language semantics.

## Usage

~~~text
syle fmt program.syl
syle fmt --check program.syl
syle fmt --edition evolution --target p64 program.syl
~~~

Genesis and P64 are the defaults. Choose Evolution explicitly. P32 selects the existing signed Int bounds for validation. The command formats one selected `.syl` file. For an Evolution entry, the normal project loader captures its imports, and both versions are checked against those same snapshots. A declaration-only Evolution module is validated through a synthetic entry that imports it. Dependencies are read for validation and keep their bytes.

An example of punctuation-free mixed notation:

~~~syle
Let left be 7 right=5 Yield left plus right
~~~

formats to

~~~syle
Let left be 7
right = 5
Yield left plus right
~~~

Exit 0 means formatting succeeded or the file already matched the canonical layout. With `--check`, exit 0 means that the existing file already matches; exit 1 reports required formatting or an ordinary source error. Invalid arguments return exit 2. Source bytes stay unchanged when a check is requested, the source fails validation, or no change is needed.

## Source-preservation contract

- The production lexer and parser supply every nontrivia token, declaration and statement boundary, block depth and significant joining location. The formatter keeps original token order, kinds and spelling, including all operators, English phrases, contextual identifiers, optional periods and quoted Text, paths and templates. It never adds a punctuation token or performs a style conversion.
- Use LF line endings, one final LF for nonempty units, four-space block indentation and normalized separation between tokens. Existing paragraph breaks retain a blank line; existing multiline expressions retain continuation breaks with deterministic indentation. Calls, subscripts, qualifiers and type punctuation use the parser's exact structural context.
- Preserve the presence or absence of a gap between minus and a following digit token. The distinction can affect signed minimum literals under Evolution even though both token kinds remain the same. Genesis signed literals retain their entire original token.
- Current approved Genesis and Evolution have no comment productions. Actual comment syntax is handled by the existing language diagnostics, while comment-like characters inside quoted Text remain byte-for-byte unchanged.
- Before accepting a transformation, re-lex and reparse in the same edition and unit role and compare exact tokens and significant gaps. The CLI and browser also compile both versions and compare canonical types, ordered instructions, signatures, literals, function and module identities and effect/capability metadata. Diagnostic source locations are independently generated for the actual input.

## Resource and filesystem boundary

The existing 2 MiB source, token, nesting and project limits apply before and after formatting. Expansion beyond an applicable limit is rejected. The Windows CLI selects a local regular file, refuses reparse/alternate identities and hard-linked source files, and stages complete output beside the source in a freshly created directory with a protected caller/SYSTEM-only inheritable DACL. Volumes without persistent ACL support refuse in-place formatting before source bytes are staged. It checks the captured file identity and bytes immediately before replacement. The native source directory and parent paths must remain trusted and stable during the operation, as in the project loader. Use the formatter on a file that is not being concurrently replaced. Replacement retains original Windows DACLs using the platform file-replacement API; a recoverable original backup is retained if replacement only partially succeeds. No new native emission authority is required or granted.

The [browser playground](https://mohandaskosanam.github.io/syle-preview/playground/) uses the same Rust formatter through WebAssembly. Format validates the selected single-file edition and P64 semantics, including constructs that may be outside browser execution's supported IR subset. Imports need a project loader and therefore cannot be validated in the single-file browser. Browser input and formatted output each have a 32 KiB UTF-8 limit. The source updates only on a matching successful response; Stop or edits cancel the current job. There is no remote formatter or AI dependency.

Separate Decimal revision qualification, self-hosting coverage, independent implementation support and production-release qualification retain their existing scope. Formatting is not native executable generation.
