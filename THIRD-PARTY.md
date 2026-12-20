# Third-party material

The Development Preview is a source distribution. Cargo resolves the locked compiler dependencies from their upstream registry packages. Those packages retain their upstream licenses and notices. The preview does not bundle a Cargo registry, Rust or Microsoft toolchains, a Windows SDK, upstream dependency binaries, or a Syle executable.

The native compiler uses Cranelift from the Wasmtime project. The versions and registry identities used for source builds are in [Cargo.lock](Cargo.lock). Consult the license and notice files provided with each resolved package. Windows x64 native builds require separately provisioned Microsoft build tools and SDK under their applicable terms.

The website uses system-installed fonts, draws its presentation with project-owned CSS and JavaScript, and ships no third-party font or runtime package. The publication workflow uses separately licensed GitHub Actions at pinned commit identities. Their source and terms are maintained by the respective upstream repositories.

An eventual compiler binary distribution needs a fresh notice inventory for its actual dependency closure, toolchain and runtime. The [distribution documentation](docs/distribution/GENESIS-DISTRIBUTION.md) describes evidence for that separate boundary.
