// build.rs — reads the metadata `beni-sys` publishes as `beni` reads it,
// so a test compiles exactly where `beni` carries what it reaches: the
// `mrb_debug_hook` cfg gates the hook tests, `mrb_bigint` the
// arbitrary-width cases, `mrb_int64` the cases a 32-bit `mrb_int`
// alone can reach, and the `mruby_*` release cfgs the cases a release
// answers in its own way. The float width gates no test; it is read so
// the suite stops where the crate stops without it.

include!("../beni/build/bigint.rs");
include!("../beni/build/debug_hook.rs");
include!("../beni/build/metadata.rs");
include!("../beni/build/release.rs");
include!("../beni/build/width.rs");

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=../beni/build/bigint.rs");
    println!("cargo:rerun-if-changed=../beni/build/debug_hook.rs");
    println!("cargo:rerun-if-changed=../beni/build/metadata.rs");
    println!("cargo:rerun-if-changed=../beni/build/release.rs");
    println!("cargo:rerun-if-changed=../beni/build/width.rs");
    println!("cargo:rerun-if-env-changed={DEBUG_HOOK_METADATA}");
    println!("cargo:rerun-if-env-changed={BIGINT_METADATA}");
    println!("cargo:rerun-if-env-changed={INTEGER_WIDTH_METADATA}");
    println!("cargo:rerun-if-env-changed={FLOAT_WIDTH_METADATA}");
    println!("cargo:rerun-if-env-changed={RELEASE_METADATA}");
    println!("cargo:rustc-check-cfg=cfg(mrb_debug_hook)");
    println!("cargo:rustc-check-cfg=cfg(mrb_bigint)");
    println!("cargo:rustc-check-cfg=cfg(mrb_int64)");

    let debug_hook = std::env::var(DEBUG_HOOK_METADATA).ok();
    if configured_mrb_debug_hook(debug_hook.as_deref()) {
        println!("cargo:rustc-cfg=mrb_debug_hook");
    }

    let bigint = std::env::var(BIGINT_METADATA).ok();
    if configured_mrb_bigint(bigint.as_deref()) {
        println!("cargo:rustc-cfg=mrb_bigint");
    }

    let integer = std::env::var(INTEGER_WIDTH_METADATA).ok();
    if configured_mrb_int64(integer.as_deref()) {
        println!("cargo:rustc-cfg=mrb_int64");
    }

    let float = std::env::var(FLOAT_WIDTH_METADATA).ok();
    configured_mrb_float32(float.as_deref());

    println!(
        "cargo:rustc-check-cfg=cfg({})",
        release_cfg_names().join(", ")
    );
    let release = std::env::var(RELEASE_METADATA).ok();
    for cfg in release_cfgs(configured_release(release.as_deref())) {
        println!("cargo:rustc-cfg={cfg}");
    }
}
