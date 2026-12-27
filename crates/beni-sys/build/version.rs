// The mruby release the discovered archive states, read from the header tree
// staged beside it to hold the minimum supported release, and from the
// bindings a build uses to publish it to the crates that depend on this one
// directly.
//
// A build script is outside `cargo test`'s reach, so the parse lives
// here and both `build.rs` and the library's test build include it.
// Names are written in full because the two including scopes import
// different ones.

/// The oldest final mruby release the crates build against. Nothing bounds
/// the other end: the FFI surface follows the discovered archive's own
/// headers, so a later release shows what it changed as a compile
/// failure rather than as something a declared ceiling foresaw.
const MIN_SUPPORTED_MRUBY: (u32, u32) = (4, 0);

/// The `(major, minor)` release the archive's headers state. The
/// version is the archive's own account of itself, so headers that
/// state none — absent, or declaring neither number — fail loudly
/// rather than letting the build proceed against an unknown release.
fn parse_mruby_release(include_root: &std::path::Path) -> (u32, u32) {
    let version_h = include_root.join("mruby").join("version.h");
    let unreadable = || {
        panic!(
            "beni-sys: {} states no mruby version. The discovered archive's \
             headers must declare MRUBY_RELEASE_MAJOR and \
             MRUBY_RELEASE_MINOR for the build to know what it is compiling \
             against.",
            version_h.display()
        )
    };
    let Ok(header) = std::fs::read_to_string(&version_h) else {
        unreadable()
    };
    let release_number = |key: &str| {
        header.lines().find_map(|line| {
            line.strip_prefix("#define")?
                .trim_start()
                .strip_prefix(key)?
                .split_whitespace()
                .next()?
                .parse::<u32>()
                .ok()
        })
    };
    match (
        release_number("MRUBY_RELEASE_MAJOR"),
        release_number("MRUBY_RELEASE_MINOR"),
    ) {
        (Some(major), Some(minor)) => (major, minor),
        _ => unreadable(),
    }
}

/// Stop a build whose archive predates what the crates build against, naming
/// the release it found. The check comes before bindgen runs so an old
/// archive is reported by its version rather than by whichever symbol the
/// wrapper reaches for first.
fn require_supported_mruby(include_root: &std::path::Path) {
    let (major, minor) = parse_mruby_release(include_root);
    let (min_major, min_minor) = MIN_SUPPORTED_MRUBY;
    if (major, minor) < (min_major, min_minor) {
        panic!(
            "beni-sys: the discovered archive is mruby {major}.{minor}, below \
             the minimum supported mruby {min_major}.{min_minor}. Build the \
             archive from mruby {min_major}.{min_minor} or later — for the \
             vendored chain, set the build config's `version` and re-run \
             `bundle exec rake beni:build`."
        );
    }
}

/// The `links` metadata key carrying the release the bindings declare,
/// written `major.minor`, which a direct dependent's build reads as
/// `DEP_MRUBY_RELEASE`.
const RELEASE_METADATA: &str = "release";

/// The `(major, minor)` release the bindings declare, read from the
/// `MRUBY_RELEASE_MAJOR` and `MRUBY_RELEASE_MINOR` constants. Bindings
/// that declare no release fail loudly rather than letting a dependent
/// build choose release-dependent behavior against a guess.
fn declared_release(bindings: &Bindings) -> (u32, u32) {
    let undeclared = || {
        panic!(
            "beni-sys: {} declares no mruby release. The bindings must carry \
             `MRUBY_RELEASE_MAJOR` and `MRUBY_RELEASE_MINOR` for the crates \
             above to know which release they build against.",
            bindings.path.display()
        )
    };
    match (
        declared_u32(&bindings.text, "MRUBY_RELEASE_MAJOR"),
        declared_u32(&bindings.text, "MRUBY_RELEASE_MINOR"),
    ) {
        (Some(major), Some(minor)) => (major, minor),
        _ => undeclared(),
    }
}

/// The build-script directive publishing the release `bindings` declare
/// as the release metadata.
fn release_directive(bindings: &Bindings) -> String {
    let (major, minor) = declared_release(bindings);
    format!("cargo:{RELEASE_METADATA}={major}.{minor}")
}

#[cfg(test)]
mod tests {
    use super::{bindings, parse_mruby_release, release_directive, require_supported_mruby};

    /// An include root holding one `mruby/version.h` with the given
    /// body, named after the case so concurrent tests cannot collide.
    fn include_root(case: &str, contents: &str) -> CaseRoot {
        let root = CaseRoot::new(case);
        let mruby = root.join("mruby");
        std::fs::create_dir_all(&mruby).expect("the case directory is creatable");
        std::fs::write(mruby.join("version.h"), contents).expect("the header is writable");
        root
    }

    /// An include root with no `mruby/version.h` in it at all.
    fn headerless_root(case: &str) -> CaseRoot {
        let root = CaseRoot::new(case);
        std::fs::create_dir_all(root.join("mruby")).expect("the case directory is creatable");
        root
    }

    /// A case's include root under the temporary directory, removed with
    /// the case.
    struct CaseRoot(std::path::PathBuf);

    impl CaseRoot {
        fn new(case: &str) -> Self {
            let root = std::env::temp_dir().join(format!(
                "beni-sys-version-{}-{}",
                std::process::id(),
                case
            ));
            let _ = std::fs::remove_dir_all(&root);
            Self(root)
        }
    }

    impl core::ops::Deref for CaseRoot {
        type Target = std::path::Path;

        fn deref(&self) -> &std::path::Path {
            &self.0
        }
    }

    impl Drop for CaseRoot {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    const VERSION_H: &str = concat!(
        "#ifndef MRUBY_VERSION_H\n",
        "#define MRUBY_VERSION_H\n",
        "#define MRUBY_RELEASE_MAJOR 4\n",
        "#define MRUBY_RELEASE_MINOR 0\n",
        "#define MRUBY_RELEASE_TEENY 0\n",
    );

    #[test]
    fn the_archives_release_is_read_from_its_headers() {
        let root = include_root("read", VERSION_H);
        assert_eq!(parse_mruby_release(&root), (4, 0));
    }

    #[test]
    fn the_minimum_release_builds() {
        require_supported_mruby(&include_root("minimum", VERSION_H));
    }

    #[test]
    fn a_release_above_the_minimum_builds() {
        let root = include_root(
            "above",
            "#define MRUBY_RELEASE_MAJOR 5\n#define MRUBY_RELEASE_MINOR 2\n",
        );
        require_supported_mruby(&root);
    }

    #[test]
    #[should_panic(expected = "is mruby 3.4, below the minimum supported mruby 4.0")]
    fn a_release_below_the_minimum_stops_the_build_naming_itself() {
        let root = include_root(
            "below",
            "#define MRUBY_RELEASE_MAJOR 3\n#define MRUBY_RELEASE_MINOR 4\n",
        );
        require_supported_mruby(&root);
    }

    #[test]
    #[should_panic(expected = "states no mruby version")]
    fn headers_declaring_no_release_stop_the_build() {
        let root = include_root("no-define", "#define MRUBY_VERSION_H\n");
        require_supported_mruby(&root);
    }

    #[test]
    #[should_panic(expected = "states no mruby version")]
    fn a_header_tree_without_the_version_header_stops_the_build() {
        require_supported_mruby(&headerless_root("absent"));
    }

    #[test]
    fn the_release_is_published_from_the_bindings() {
        let path = bindings(
            "4-1",
            "pub const MRUBY_RELEASE_MAJOR: u32 = 4;\n\
             pub const MRUBY_RELEASE_MINOR: u32 = 1;\n\
             pub const MRUBY_RELEASE_TEENY: u32 = 0;\n",
        );
        assert_eq!(release_directive(&path), "cargo:release=4.1");
    }

    #[test]
    #[should_panic(expected = "declares no mruby release")]
    fn bindings_declaring_no_release_stop_the_build() {
        release_directive(&bindings(
            "no-release",
            "pub const MRUBY_RELEASE_MAJOR: u32 = 4;\npub const MRUBY_RELEASE_NO: u32 = 40000;\n",
        ));
    }
}
