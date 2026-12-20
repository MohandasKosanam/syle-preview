# Syle website

The website is generated with Node.js 24 or newer. It has no npm dependencies and its build works without network access. From the repository root, run:

~~~text
node website/build.mjs
node website/verify.mjs
~~~

The static output is in website/dist/. Serve that directory from an HTTP server for local development. Relative links work both at the site root and on a GitHub Pages project path. SYLE_PUBLIC_REPOSITORY sets canonical URLs and GitHub links. The Pages workflow supplies it using the actual repository identity.

To review a built preview on a machine with Chromium:

~~~text
node website/browser-check.mjs "<Chromium executable path>" "<screenshot output directory>"
~~~

The browser check starts a loopback server using a project subpath and checks navigation, responsive layout, search, keyboard controls, the example editor and reduced motion. It writes a local receipt and screenshots outside the published site. The browser editor shows recorded example output and never executes edited source.

On the supported Windows development host, bind the website's displayed examples to the exact preview compiler:

~~~text
node website/verify-examples.mjs "<absolute path to syle.exe>"
~~~

The check records both-width frontend checks and native P64 observations in a temporary directory. The website build and publication workflow do not ship those example executables.

## Publication workflow

1. Complete the engineering milestone and independent verification. Attach exact source, toolchain and output evidence to the private engineering record.
2. Update the progress ledger under the existing rubric. Update website copy, the changelog and any example sources that the milestone changes. Use the maturity labels shown on the Progress page.
3. Audit the public source diff, visible history and generated site for private data, third-party terms and publication scope. Prepare a reviewed commit for the public branch. Keep private evidence, gated approvals and unqualified binaries in private custody.
4. Open a pull request against the public repository. The website job builds and validates the exact candidate. Merge on approval. A reviewed push to public main builds again and deploys only the generated website files to GitHub Pages.
5. CI checks all ten live routes and the search index after deployment. Review the live site and evidence when the published capability, semantics, or qualification label changes. A website deployment carries no compiler binary or stable release designation.

Use GitHub Actions as the publishing source in the repository's Pages settings. Protect the deployment environment so only main can deploy. See [GitHub Pages publishing configuration](https://docs.github.com/en/pages/getting-started-with-github-pages/configuring-a-publishing-source-for-your-github-pages-site).
