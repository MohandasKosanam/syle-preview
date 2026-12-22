const repository = 'https://github.com/MohandasKosanam/syle-preview';
const source = (label, path) => ({ label, href: `${repository}/blob/main/${path}` });

export const englishExample =
  'Let left be 7 Let right be 5 Let total be left plus right Yield if total exceeds 10 then total else 0';
export const symbolicExample =
  'left = 7 right = 5 total = left + right Yield if total > 10 then total else 0';
export const mixedExample = `Let left be 7. right = 5
total = left plus right
Yield if total > 10 then total else 0.`;
export const factorialExample = `Function factorial(n: Int) returns Int
    Return if n <= 1 then 1
        else n * factorial(n - 1)
End function

Yield factorial(5)`;

export const pages = [
  {
    slug: 'get-started',
    title: 'Get Started',
    description: 'Build Syle from source on Windows x64 and run your first Genesis program.',
    kicker: 'Start with Genesis',
    heading: 'Run your first Syle program',
    intro: 'Build the compiler from the source checkout, then run a Genesis example that combines English and symbolic notation.',
    sections: [
      {
        heading: 'Set up Windows x64',
        text: 'Install stable Rust and Cargo for x86_64-pc-windows-msvc, the Visual Studio x64 C++ build tools and a Windows SDK. Run the commands from the repository root in PowerShell. The first fetch provisions locked dependencies. The build and test commands then run offline.',
        links: [
          { label: 'Syle repository', href: repository },
          source('Windows distribution and toolchain guide', 'docs/distribution/GENESIS-DISTRIBUTION.md'),
        ],
        code: String.raw`$env:CARGO_TARGET_DIR = Join-Path $env:TEMP 'syle-cargo-target'
cargo fetch --locked --target x86_64-pc-windows-msvc
cargo build --workspace --release --locked --offline
cargo test --workspace --locked --offline
$syle = Join-Path $env:CARGO_TARGET_DIR 'release\syle.exe'
& $syle --version`,
      },
      {
        heading: 'Read the program',
        text: 'The example binds two integers, adds them, and yields the total if it exceeds 10. A successful program prints its result to standard output.',
        code: mixedExample,
        links: [source('examples/mixed.syl', 'examples/mixed.syl')],
      },
      {
        heading: 'Check, build and run',
        text: 'The compiler checks the example, then builds a Windows x64 P64 executable at a fresh output path. Run it to print 12 followed by a newline. Genesis is the default edition.',
        code: `& $syle check examples/mixed.syl
$exe = Join-Path $env:TEMP ("syle-" + [guid]::NewGuid() + ".exe")
& $syle build examples/mixed.syl -o $exe
if ($LASTEXITCODE -eq 0) { & $exe }`,
        links: [{ label: 'Explore the language', href: '../language/' }],
      },
    ],
  },
  {
    slug: 'language',
    title: 'Language',
    description: 'Explore Syle syntax, editions and the verification status of Decimal.',
    kicker: 'Controlled English and notation',
    heading: 'One computation, several spellings',
    intro: 'Syle defines where English phrases, mathematical expressions and conventional code have the same meaning. Genesis v0.0.1 is the frozen default edition. Evolution v0.0.2 is an opt-in development edition.',
    sections: [
      {
        heading: 'English bindings and expressions',
        text: 'In Genesis, Let introduces a binding, plus performs checked integer addition, and exceeds compares two integers. The final Yield evaluates the selected branch. This example prints 12.',
        code: englishExample,
        links: [source('English fixture', 'examples/english.syl')],
      },
      {
        heading: 'Symbolic equivalents',
        text: 'The corresponding bindings and operators produce the same result. You can mix supported English and symbolic forms in one source file.',
        code: symbolicExample,
        links: [source('Symbolic fixture', 'examples/symbolic.syl')],
      },
      {
        heading: 'Functions and control flow',
        text: 'Select Evolution with --edition evolution for typed functions, bounded recursion, lexical blocks, statement conditionals and loops. This recursive function prints 120.',
        code: factorialExample,
        links: [source('Recursive factorial fixture', 'examples/evolution/recursive-factorial.syl')],
      },
      {
        heading: 'Text, ownership, collections and modules',
        text: 'Int and Bool values copy. Owned Text moves by value and can be borrowed for a call. Evolution also supports fixed-length scalar arrays, nominal scalar records, bounded typed alternatives and explicit local imports. Array loans can permit read-only or exclusive access within their defined scopes.',
        links: [source('Evolution development specification', 'specification/evolution/EVOLUTION-v0.0.2.md')],
      },
      {
        heading: 'Decimal checkpoint',
        text: 'The SYL-047 development checkpoint uses a fixed scale of six, exact plain arithmetic and explicit rounding or conversion. Both compiler paths have P32 and P64 semantic evidence. Native Decimal acceptance is deferred to SYL-047N, and release qualification remains open.',
        links: [{ label: 'Check project progress', href: '../progress/' }],
      },
    ],
  },
  {
    slug: 'docs',
    title: 'Documentation',
    description: 'Find Syle specifications, grammar references, examples and troubleshooting.',
    kicker: 'Specifications and guides',
    heading: 'Read the language contract',
    intro: 'Start with the specification for your edition, then use the grammar and example sources to look up individual forms.',
    sections: [
      {
        heading: 'Specifications',
        text: 'The Genesis specification defines the frozen scalar profile. The Evolution specification records the scoped additions available in the opt-in development edition.',
        links: [
          source('Genesis v0.0.1', 'specification/genesis/GENESIS-v0.0.1.md'),
          source('Evolution v0.0.2', 'specification/evolution/EVOLUTION-v0.0.2.md'),
          source('Design status', 'specification/STATUS.md'),
        ],
      },
      {
        heading: 'Syntax and tutorials',
        text: 'Use the grammars for exact syntax. Work through the source-build tutorial, then follow the repository examples for functions, text, arrays, modules and more.',
        links: [
          source('Genesis grammar', 'specification/genesis/GRAMMAR.ebnf'),
          source('Evolution grammar', 'specification/evolution/GRAMMAR.ebnf'),
          { label: 'Source-build tutorial', href: '../get-started/' },
          source('Repository walkthroughs', 'README.md'),
          source('Canonical formatter', 'docs/FORMATTER.md'),
          source('VS Code developer tooling', 'docs/DEVELOPER-TOOLING.md'),
          source('Adaptive compilation sessions', 'docs/ADAPTIVE-COMPILATION.md'),
          source('Offline package guide', 'docs/OFFLINE-PACKAGES.md'),
          source('Windows reference workflow', 'docs/distribution/SYL-052-REFERENCE-GUIDE.md'),
        ],
      },
      {
        heading: 'Diagnostics and limits',
        text: 'The Genesis specification defines compiler and runtime diagnostics for its frozen profile. The Windows guide covers linker and SDK errors. Genesis accepts at most 2 MiB of source, and native builds currently target Windows x64 P64.',
        links: [
          source('Genesis specification and diagnostics', 'specification/genesis/GENESIS-v0.0.1.md'),
          source('Windows toolchain troubleshooting', 'docs/distribution/GENESIS-DISTRIBUTION.md'),
          source('Open design questions', 'specification/OPEN-QUESTIONS.md'),
        ],
      },
    ],
  },
  {
    slug: 'architecture',
    title: 'Architecture',
    description: 'Follow Syle from source text through canonical IR to Windows native code.',
    kicker: 'Compiler design',
    heading: 'From source to native code',
    intro: 'Syle compiles offline from a selected edition and target profile. The compiler checks source before lowering it to a backend-independent representation.',
    sections: [
      {
        heading: 'Rust reference compiler',
        text: 'The frontend scans source into tokens, parses the selected edition, resolves names, and checks types and ownership. The compiler lowers the checked program to typed IR and validates it before native generation.',
        links: [source('Compiler architecture', 'ARCHITECTURE.md')],
      },
      {
        heading: 'Canonical IR and native backend',
        text: 'Canonical typed IR gives the bootstrap compiler and the reference route a common representation to validate and compare. On Windows x64 P64, Cranelift emits native code and the MSVC linker combines it with the Windows runtime. P32 is a checking and semantic profile.',
        links: [source('Genesis distribution guide', 'docs/distribution/GENESIS-DISTRIBUTION.md')],
      },
      {
        heading: 'Syle-authored compiler stages',
        text: 'A scanner, parser, analyzer and lowerer written in Syle generate typed IR for the bounded bootstrap profile. Native emission runs through the Rust-hosted validator and backend. SYL-045 verified three successive native rebuilds from G0 through G3 and reproduced eight compiler IR images across P32 and P64. SYL-046 verified a further scoped Windows x64 P64 native replay.',
        links: [
          source('Verified self-hosting and expression evidence', 'docs/PREVIEW-EVIDENCE.md'),
        ],
      },
    ],
  },
  {
    slug: 'playground',
    title: 'Playground',
    description: 'Edit, format, check and run Syle programs locally in a browser workspace.',
    kicker: 'Browser workspace',
    heading: 'Syle Playground',
    intro: 'Write, format and check Syle, then see what it does. The WebAssembly-powered compiler, formatter and execution stay in this browser.',
    sections: [
      {
        heading: 'Browser and Windows execution',
        text: 'The browser profile uses one source file and signed 64-bit Int. Genesis is the default. Opt in to the Evolution browser subset for additional features, including console input. Download your source as a .syl file to build and run it with the separate Windows x64 native toolchain.',
        links: [{ label: 'Build and run Syle on Windows', href: '../get-started/' }],
      },
      {
        heading: 'Browser limits',
        text: 'The workspace accepts up to 32 KiB of source and 64 KiB of console input. Formatting validates a single source file in the selected edition. Runs have bounded execution and output. File capabilities and calls to native functions are outside the browser execution profile.',
      },
    ],
  },
  {
    slug: 'progress',
    title: 'Progress',
    description: 'Review project metrics, verified milestones and the gates still open.',
    kicker: 'Engineering evidence',
    heading: 'Track what has been verified',
    intro: 'The project scores original-vision coverage, v0.1.0 readiness and provisional Mission readiness separately. Its maturity register tracks the evidence behind individual capabilities.',
    sections: [
      {
        heading: 'Completed milestones',
        text: 'Genesis has a frozen specification and local Windows x64 P64 native evidence. Evolution adds opt-in capabilities with scope-specific checks. The bounded Syle-authored chain reproduced G0 through G3, and SYL-046 added a verified native expression profile.',
        links: [
          source('Project progress ledger', 'docs/progress/SYLE-PROJECT-PROGRESS.md'),
          source('Engineering maturity dashboard', 'docs/progress/SYLE-ENGINEERING-MATURITY-DASHBOARD.md'),
        ],
      },
      {
        heading: 'Browser compiler and playground',
        text: 'The local Rust frontend compiles Genesis and the bounded Evolution browser profile into validated typed instructions. A WebAssembly worker runs those instructions with local console input, output and explicit resource limits. The browser profile has independent execution checks; native qualification remains separate.',
        links: [{ label: 'Open the executable Playground', href: '../playground/' }],
      },
      {
        heading: 'Canonical source formatter',
        text: 'SYL-048 provides a shared edition-aware formatter for the Windows CLI and browser playground. It preserves English, symbolic and mixed source forms, checks canonical typed meaning and retains approved language restrictions.',
        links: [source('Formatting contract', 'docs/FORMATTER.md'), source('Transformation ledger', 'tests/specification/FORMATTER-CORPUS.tsv')],
      },
      {
        heading: 'Desktop VS Code tooling',
        text: 'The Windows source extension uses the local compiler for diagnostics, navigation, semantic highlighting and formatting. Desktop checks exercised Genesis and Evolution editing, trusted native commands and Restricted Mode.',
        links: [source('Source installation and verification', 'docs/DEVELOPER-TOOLING.md')],
      },
      {
        heading: 'Adaptive compilation sessions',
        text: 'The Windows CLI offers full, incremental, cached and parallel compilation in a local session. Each request rereads the project. Reuse stays in the session, and parallel function checking reports results in source order.',
        links: [source('Session protocol and examples', 'docs/ADAPTIVE-COMPILATION.md')],
      },
      {
        heading: 'Offline packages',
        text: 'SYL-051 adds local Evolution packages on Windows x64. The compiler verifies exact versions, dependency digests and the canonical lock before each check or build. Dependencies need explicit console grants.',
        links: [source('Manifest, lock and authority guide', 'docs/OFFLINE-PACKAGES.md')],
      },
      {
        heading: 'SYL-047 engineering verified',
        text: 'The engineering checkpoint matched 504 parser comparisons, 904 V23 observations, and 1,280 seeded Decimal arithmetic observations. All four compiler stages reproduced their typed IR at both semantic widths. All six offline gates passed, with 306 tests each in debug and release, and all ten Mission fixtures passed. Native Decimal and V23 ownership acceptance are deferred to SYL-047N. Independent Windows qualification remains open.',
        links: [
          source('Development Preview evidence', 'docs/PREVIEW-EVIDENCE.md'),
          source('Release critical path', 'docs/progress/SYLE-RELEASE-CRITICAL-PATH.md'),
        ],
      },
      {
        heading: 'How to read the evidence',
        text: 'Experimental work explores a proposed capability. Implemented work has an identifiable code path. Semantic verification checks behavior for a named profile. Native verification records execution on a named target. Qualification requires acceptance evidence for the package and environment in scope.',
        links: [source('Progress methodology', 'docs/progress/SYLE-PROGRESS-METHODOLOGY.md')],
      },
    ],
  },
  {
    slug: 'roadmap',
    title: 'Roadmap',
    description: 'Follow Syle from the current checkpoint toward a qualified product and wider language coverage.',
    kicker: 'Development direction',
    heading: 'The path beyond the preview',
    intro: 'Language and compiler engineering lead. In parallel, specification, packaging and independent-host work prepare an initial product candidate for qualification.',
    sections: [
      {
        heading: 'Current milestone',
        text: 'SYL-047 engineering verification is complete. The remaining gates include Decimal and V23 ownership native acceptance in SYL-047N and independent release qualification. January 10, 2027 is the engineering target, with Sankranti as the qualification fallback. Delivery depends on the acceptance gates.',
        links: [
          source('Project roadmap', 'ROADMAP.md'),
          source('Mission Sankranti checklist', 'docs/progress/MISSION-SANKRANTI.md'),
        ],
      },
      {
        heading: 'Initial product and Evolution',
        text: 'Qualify a bounded, source-reproducible product candidate. Continue extending controlled-English expressiveness, typed general-purpose computation and self-hosted coverage under explicit edition and compatibility rules.',
        links: [{ label: 'See the current release scope', href: '../releases/' }],
      },
      {
        heading: 'Long-term language vision',
        text: 'Syle aims for near-human-level programming with precise semantics, static checking, ownership safety, native offline compilation, optional interoperability and full self-hosting. The long-term direction includes independent implementations and versioned evolution within a lightweight to midweight architecture. Core programs require no AI.',
        links: [
          source('Original vision', 'VISION.md'),
          source('Master requirements', 'REQUIREMENTS.md'),
        ],
      },
    ],
  },
  {
    slug: 'releases',
    title: 'Releases',
    description: 'Read the Syle Development Preview changelog and understand target coverage.',
    kicker: 'Syle Development Preview',
    heading: 'Preview scope and compatibility',
    intro: 'The Development Preview documents the language, provides a source-build path and reports compiler evidence. Stable v0.1.0 release qualification remains open.',
    sections: [
      {
        heading: 'Development Preview changelog',
        text: 'Genesis v0.0.1 supplies the frozen scalar edition and the Windows x64 P64 native baseline. Opt-in Evolution v0.0.2 includes scoped language additions and bounded self-hosting evidence. The preview provides browser compilation, canonical formatting, Windows desktop VS Code tooling, adaptive compilation sessions and offline package projects. Decimal native acceptance and V23 native ownership verification remain with SYL-047N.',
        links: [
          source('Development Preview evidence', 'docs/PREVIEW-EVIDENCE.md'),
          source('Windows reference workflow', 'docs/distribution/SYL-052-REFERENCE-GUIDE.md'),
          { label: 'Read the language overview', href: '../language/' },
        ],
      },
      {
        heading: 'Target and qualification status',
        text: 'The reference compiler builds Windows x64 P64 executables. P32 has source-checking and semantic evidence. The conditional M09 release scope keeps Genesis as the default and Evolution as an opt-in. Decimal v1 may be offered as a separate opt-in after qualification. M09 qualification remains open. Review GitHub Releases for any separately authorized distribution. The source guide covers the local build path.',
        links: [
          { label: 'GitHub Releases', href: `${repository}/releases` },
          { label: 'Build from source', href: '../get-started/' },
        ],
      },
    ],
  },
  {
    slug: 'community',
    title: 'Community',
    description: 'Find the Syle repository and learn how to file issues or report a security concern.',
    kicker: 'Work with Syle',
    heading: 'Join the development discussion',
    intro: 'Use GitHub to follow development, ask about the current specification or report a reproducible compiler issue.',
    sections: [
      {
        heading: 'Contribute a focused change',
        text: 'Read the current specification and repository guidance. Keep changes scoped, link the requirement or issue and include the checks you ran. For a compiler issue, share a minimal .syl file, the edition, target profile, commit, build command and exact diagnostic.',
        links: [
          { label: 'GitHub repository', href: repository },
          { label: 'GitHub Issues', href: `${repository}/issues` },
          source('Language requirements', 'REQUIREMENTS.md'),
        ],
      },
      {
        heading: 'Report security concerns privately',
        text: 'Check the repository Security tab for a private reporting option. If that option is unavailable, contact a maintainer privately for a reporting channel. Keep sensitive details, credentials and private evidence out of public issues.',
        links: [{ label: 'GitHub Security', href: `${repository}/security` }],
      },
    ],
  },
];
