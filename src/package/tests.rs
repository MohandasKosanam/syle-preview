use super::*;

type Files = BTreeMap<String, Vec<u8>>;

// The production caller supplies the platform SHA-256 provider. These tests
// isolate resolution, using deterministic synthetic digests for fixtures.
fn test_digest(bytes: &[u8]) -> io::Result<String> {
    let value = bytes.iter().fold(0xcbf29ce484222325u64, |value, &b| {
        (value ^ u64::from(b)).wrapping_mul(0x100000001b3)
    });
    Ok(format!("{value:016x}").repeat(4))
}

fn pin(name: &str, files: &Files) -> String {
    format!(
        "{name} 1.2.3 {}",
        test_digest(&files[&format!("packages/{name}/Syle.package")]).unwrap()
    )
}

fn library(files: &mut Files, name: &str, ceiling: &str, dependencies: &[&str], members: &[&str]) {
    let mut contents = format!(
        "syle-package 1\nkind library\nname {name}\nversion 1.2.3\nedition evolution\nentry lib.syl\nauthority {ceiling}\n"
    );
    for dependency in dependencies {
        writeln!(contents, "requires {}", pin(dependency, files)).unwrap();
    }
    for member in members {
        let bytes = format!("{name}/{member}").into_bytes();
        writeln!(contents, "source {member} {}", test_digest(&bytes).unwrap()).unwrap();
        files.insert(format!("packages/{name}/src/{member}"), bytes);
    }
    files.insert(
        format!("packages/{name}/Syle.package"),
        contents.into_bytes(),
    );
}

fn project(files: &mut Files, deps: &[&str], grants: &[(&str, &str)]) {
    let mut contents = String::from(
        "syle-package 1\nkind project\nname demo\nversion 1.0.0-preview\nedition evolution\nentry dir/main.syl\n",
    );
    for dependency in deps {
        writeln!(contents, "requires {}", pin(dependency, files)).unwrap();
    }
    for (name, channels) in grants {
        writeln!(contents, "grant {} {channels}", pin(name, files)).unwrap();
    }
    files.insert(ROOT_MANIFEST.to_owned(), contents.into_bytes());
}

fn diamond() -> Files {
    let mut files = BTreeMap::new();
    library(&mut files, "c", "stdout", &[], &["lib.syl"]);
    library(
        &mut files,
        "a",
        "stdin+stdout",
        &["c"],
        &["helpers.syl", "lib.syl"],
    );
    library(&mut files, "b", "none", &["c"], &["lib.syl"]);
    project(&mut files, &["a", "b"], &[("a", "stdin"), ("c", "stdout")]);
    files
}

fn plan(files: &Files) -> Result<Plan, Error> {
    resolve(
        |path, _limit| {
            files
                .get(path)
                .cloned()
                .ok_or(io::ErrorKind::NotFound.into())
        },
        test_digest,
    )
}

#[test]
fn exact_diamond_and_import_policy() {
    let files = diamond();
    let mut reads = Vec::new();
    let plan = resolve(
        |path, _limit| {
            reads.push(path.to_owned());
            files
                .get(path)
                .cloned()
                .ok_or(io::ErrorKind::NotFound.into())
        },
        test_digest,
    )
    .unwrap();
    assert_eq!(
        reads,
        [
            "Syle.package",
            "packages/a/Syle.package",
            "packages/a/src/helpers.syl",
            "packages/a/src/lib.syl",
            "packages/c/Syle.package",
            "packages/c/src/lib.syl",
            "packages/b/Syle.package",
            "packages/b/src/lib.syl",
        ]
    );
    let mut expected = format!(
        "syle-lock 1\nroot {}\n",
        test_digest(&files[ROOT_MANIFEST]).unwrap()
    );
    for name in ["a", "b", "c"] {
        writeln!(expected, "package {}", pin(name, &files)).unwrap();
    }
    expected.push_str("edge a c\nedge b c\nedge project a\nedge project b\n");
    for (name, member) in [
        ("a", "helpers.syl"),
        ("a", "lib.syl"),
        ("b", "lib.syl"),
        ("c", "lib.syl"),
    ] {
        writeln!(
            expected,
            "source {name} {member} {}",
            test_digest(&files[&format!("packages/{name}/src/{member}")]).unwrap()
        )
        .unwrap();
    }
    writeln!(expected, "grant {} stdin", pin("a", &files)).unwrap();
    writeln!(expected, "grant {} stdout", pin("c", &files)).unwrap();
    assert_eq!(plan.lock(), expected.as_bytes());
    let locked = plan.verify_lock(expected.as_bytes()).unwrap();
    assert_eq!(locked.plan().entry(), "dir/main.syl");
    assert_eq!(plan.verify_lock(b"syle-lock 1\n").unwrap_err().code, "K005");
    assert_eq!(
        plan.member("packages/a/helpers.syl"),
        Some(b"a/helpers.syl".as_slice())
    );
    assert_eq!(
        plan.physical("packages/a/helpers.syl"),
        "packages/a/src/helpers.syl"
    );
    let policy = plan.policy();
    assert_eq!(policy.grant("a"), 1);
    assert_eq!(policy.grant("b"), 0);
    assert_eq!(policy.grant("c"), 2);
    assert_eq!(
        policy.resolve_import("dir/main.syl", "local.syl").unwrap(),
        "dir/local.syl"
    );
    assert!(policy.allows_edge("dir/main.syl", "dir/local.syl"));
    assert!(policy.allows_edge("dir/main.syl", "packages/a/lib.syl"));
    assert!(policy.allows_edge("packages/a/lib.syl", "packages/c/lib.syl"));
    assert!(policy.allows_edge("packages/a/lib.syl", "packages/a/helpers.syl"));
    for (owner, target) in [
        ("dir/main.syl", "packages/c/lib.syl"),
        ("dir/main.syl", "packages/a/helpers.syl"),
        ("dir/main.syl", "Packages/a/lib.syl"),
        ("packages/a/lib.syl", "missing.syl"),
    ] {
        assert_eq!(
            policy.resolve_import(owner, target).unwrap_err().code,
            "K006"
        );
    }
    assert!(!policy.allows_edge("packages/a/lib.syl", "dir/main.syl"));
    assert!(!policy.allows_edge("dir/main.syl", "local.syl"));
    assert!(!policy.valid_source("packages/a/unlisted.syl"));
    assert_eq!(
        policy
            .resolve_import("dir/main.syl", "../local.syl")
            .unwrap_err()
            .code,
        "M001"
    );
}

#[test]
fn strict_manifest_record_order_and_identity() {
    let mut files = BTreeMap::new();
    project(&mut files, &[], &[]);
    assert!(plan(&files).is_ok());
    let original = String::from_utf8(files[ROOT_MANIFEST].clone()).unwrap();
    for bad in [
        original.trim_end().to_owned(),
        original.replace('\n', "\r\n"),
        original.replace("name demo", "name  demo"),
        original.replace("name demo", "name con"),
        original.replace("name demo", "name Demo"),
        original.replace("version 1.", "version 01."),
        original.replace("version 1.", "version 4294967296."),
        original.replace("preview", "Preview"),
        original.replace("entry dir/main.syl", "entry Packages/demo/lib.syl"),
        original.replace("edition evolution\n", ""),
        original.replace(
            "entry dir/main.syl",
            "entry dir/main.syl\nentry dir/main.syl",
        ),
        format!("{original}authority none\n"),
        format!("{original}# ignored?\n"),
    ] {
        files.insert(ROOT_MANIFEST.to_owned(), bad.as_bytes().to_vec());
        assert_eq!(plan(&files).unwrap_err().code, "K001", "{bad}");
    }

    let mut files = diamond();
    let mut root = String::from_utf8(files[ROOT_MANIFEST].clone()).unwrap();
    writeln!(root, "requires {}", pin("c", &files)).unwrap();
    files.insert(ROOT_MANIFEST.to_owned(), root.into_bytes());
    assert_eq!(plan(&files).unwrap_err().code, "K001");
}

#[test]
fn unused_members_and_all_grants_are_verified() {
    let mut files = diamond();
    files.remove("packages/a/src/helpers.syl");
    assert_eq!(plan(&files).unwrap_err().code, "K002");
    files.insert("packages/a/src/helpers.syl".to_owned(), b"changed".to_vec());
    assert_eq!(plan(&files).unwrap_err().code, "K003");
    files = diamond();
    project(&mut files, &["a", "b"], &[("b", "stdout")]);
    assert_eq!(plan(&files).unwrap_err().code, "K007");
    files = diamond();
    files.remove("packages/c/Syle.package");
    assert_eq!(plan(&files).unwrap_err().code, "K002");
}

#[test]
fn conflicts_cycles_and_bounds() {
    // A digest substitution isolates graph behavior even for cyclic exact pins
    // that cannot readily be constructed using a production SHA-256 provider.
    let digest = "a".repeat(64);
    let root = format!(
        "syle-package 1\nkind project\nname demo\nversion 1.0.0\nedition evolution\nentry main.syl\nrequires a 1.0.0 {digest}\n"
    );
    let header = "syle-package 1\nkind library\nname a\nversion 1.0.0\nedition evolution\nentry lib.syl\nauthority none\n";
    let mut files = BTreeMap::from([
        (ROOT_MANIFEST.to_owned(), root.into_bytes()),
        (
            "packages/a/Syle.package".to_owned(),
            format!("{header}requires a 1.0.0 {digest}\nsource lib.syl {digest}\n").into_bytes(),
        ),
        ("packages/a/src/lib.syl".to_owned(), Vec::new()),
    ]);
    let graph = |files: &Files| {
        resolve(
            |path, _limit| {
                files
                    .get(path)
                    .cloned()
                    .ok_or(io::ErrorKind::NotFound.into())
            },
            |_| Ok(digest.clone()),
        )
    };
    assert_eq!(graph(&files).unwrap_err().code, "K004");
    files.insert(
        "packages/a/Syle.package".to_owned(),
        format!("{header}requires a 2.0.0 {digest}\nsource lib.syl {digest}\n").into_bytes(),
    );
    assert_eq!(graph(&files).unwrap_err().code, "K004");
    assert_eq!(
        resolve(|_, limit| Ok(vec![0; limit + 1]), test_digest)
            .unwrap_err()
            .code,
        "K008"
    );
    files = diamond();
    files.insert(
        "packages/a/src/helpers.syl".to_owned(),
        vec![0; MAX_SOURCE_BYTES + 1],
    );
    assert_eq!(plan(&files).unwrap_err().code, "K008");
}
#[cfg(windows)]
#[test]
fn relocated_checked_projects_keep_exact_typed_ir_and_object() {
    use crate::{Timings, backend, ir::Profile};
    use std::{fs, path::PathBuf};
    use syle_windows_host::sha256;

    struct Scratch(PathBuf);
    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    let dir = std::env::temp_dir().join(format!("syle-package-ir-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let scratch = Scratch(dir);
    let roots = [scratch.0.join("original"), scratch.0.join("relocated copy")];
    let dependency =
        b"Export Function twice(value: Int) returns Int Return value * 2 End function\n";
    let dependency_hash = sha256(dependency).unwrap();
    let library = format!(
        "syle-package 1\nkind library\nname math\nversion 1.0.0\nedition evolution\nentry lib.syl\nauthority none\nsource lib.syl {dependency_hash}\n"
    );
    let library_hash = sha256(library.as_bytes()).unwrap();
    let project = format!(
        "syle-package 1\nkind project\nname demo\nversion 1.0.0\nedition evolution\nentry main.syl\nrequires math 1.0.0 {library_hash}\n"
    );
    for root in &roots {
        let vendor = root.join("packages/math");
        fs::create_dir_all(vendor.join("src")).unwrap();
        fs::write(root.join("Syle.package"), &project).unwrap();
        fs::write(
            root.join("main.syl"),
            b"Import \"packages/math/lib.syl\" as math\nYield math::twice(21)\n",
        )
        .unwrap();
        fs::write(vendor.join("Syle.package"), &library).unwrap();
        fs::write(vendor.join("src/lib.syl"), dependency).unwrap();
        super::write_lock(root, "Syle.lock").unwrap();
    }
    assert_eq!(
        fs::read(roots[0].join("Syle.lock")).unwrap(),
        fs::read(roots[1].join("Syle.lock")).unwrap()
    );
    for profile in [Profile::P32, Profile::P64] {
        let programs = roots.each_ref().map(|root| {
            super::compile_project(root, "Syle.lock", profile, &mut Timings::default(), None)
                .unwrap()
        });
        let [original, relocated] = programs.each_ref().map(|result| result.program());
        // Compare all typed instructions, original spans, module identities and
        // validated package provenance. None should depend on the host root.
        assert_eq!(format!("{original:?}"), format!("{relocated:?}"));
        if profile == Profile::P64 {
            let objects = [original, relocated]
                .map(|program| backend::object(program, &mut Timings::default()).unwrap());
            assert_eq!(objects[0], objects[1]);
            println!(
                "package relocated COFF SHA-256 {}",
                sha256(&objects[0]).unwrap()
            );
        }
    }
}
