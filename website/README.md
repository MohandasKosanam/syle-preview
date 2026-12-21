# Syle website

Build the site and playground with Node.js 24 or newer and Rust 1.100.1 with the `wasm32-unknown-unknown` target. With that toolchain installed, the build runs offline without npm or Cargo registry dependencies. From the repository root, run the following with Rust 1.100.1 active.

~~~text
node website/build-browser.mjs
node website/verify.mjs
node website/verify-browser.mjs
~~~

Serve `website/dist/` over HTTP for local development. Relative links work at the site root and under a GitHub Pages project path. The Pages workflow sets `SYLE_PUBLIC_REPOSITORY` for canonical URLs and GitHub links. If needed, set `SYLE_BROWSER_CARGO` to an absolute path to the local Cargo executable or `SYLE_BROWSER_TARGET_DIR` to a custom build-output directory.

To review a built preview with Chrome or Edge, pass the browser executable and an artifact directory outside `website/dist/`.

~~~text
node website/browser-check.mjs "<Chrome or Edge executable path>" "<artifact directory>"
~~~

The check serves the site locally under a project subpath and exercises navigation, responsive layout, search, keyboard controls, reduced motion and live playground runs. It saves screenshots and `browser-receipt.json` in the artifact directory. The playground checks and runs edited source in a browser worker using the WebAssembly compiler and runtime.

To compare the applicable playground fixtures with a local Windows P64 compiler, pass the absolute path to `syle.exe`. The command prints the path to its temporary verification receipt.

~~~text
node website/verify-browser.mjs "<absolute path to syle.exe>"
~~~

For the separate both-width frontend and Windows P64 native example checks, use the following command.

~~~text
node website/verify-examples.mjs "<absolute path to syle.exe>"
~~~

This check records evidence in a temporary directory.

The playground Format action uses the shared Rust edition-aware formatter through ABI v2. The browser verification command covers format, idempotence, invalid-source preservation and optional native CLI comparisons. [Formatting contract](../docs/FORMATTER.md)

## Publication workflow

1. Complete the engineering milestone and independent verification. Attach exact source, toolchain and output evidence to the private engineering record.
2. Update the progress ledger under the existing rubric. Update website copy, the changelog and any example sources that the milestone changes. Use the maturity labels shown on the Progress page.
3. Audit the public source diff, visible history and generated site for private data, third-party terms and publication scope. Prepare a reviewed commit for the public branch. Keep private evidence, gated approvals and unqualified binaries in private custody.
4. Open a pull request against the public repository. The website job builds and validates the exact candidate. Merge on approval. A reviewed push to public main builds again and deploys only the generated website files to GitHub Pages.
5. CI checks all ten routes, the search index, the playground worker and its `.wasm` asset after deployment. Review the live site and evidence when the published capability, semantics, or qualification label changes. The publication artifact contains static site files and the WebAssembly module. Windows executables stay in local verification directories.

Use GitHub Actions as the publishing source in the repository's Pages settings. Protect the deployment environment so only main can deploy. See [GitHub Pages publishing configuration](https://docs.github.com/en/pages/getting-started-with-github-pages/configuring-a-publishing-source-for-your-github-pages-site).
