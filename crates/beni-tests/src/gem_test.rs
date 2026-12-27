use crate::support::{open_mrb, pending_exception};
use beni::prelude::*;
use beni::{Error, Gem, Module, Mrb, TryConvert, Value};

fn answer(_mrb: &Mrb, _self: Value) -> i32 {
    42
}

/// A complete gem surface: module + class + method, all defined
/// inside `init`.
struct WidgetGem;

impl Gem for WidgetGem {
    fn init(mrb: &Mrb) -> Result<(), Error> {
        let outer = mrb.define_module(c"BeniGem")?;
        let class = outer.define_class(mrb, c"Widget", mrb.class_object())?;
        class.define_method(mrb, c"answer", beni::method!(answer, 0))?;
        Ok(())
    }
}

/// A gem whose `init` reports failure — stands in for any
/// definition mruby rejects.
struct RejectingGem;

impl Gem for RejectingGem {
    fn init(mrb: &Mrb) -> Result<(), Error> {
        // A real rejection: redefining Object's superclass
        // cannot succeed, so surface the resulting Err.
        let object = mrb.class_object();
        let base = mrb.define_class(c"BeniGemBase", object)?;
        mrb.define_class(c"BeniGemBase", base).map(|_| ())
    }
}

/// A gem whose `init` panics — the boundary must convert it.
struct PanickingGem;

impl Gem for PanickingGem {
    fn init(_mrb: &Mrb) -> Result<(), Error> {
        panic!("gem init went sideways");
    }
}

#[test]
fn init_gem_installs_the_gem_surface() {
    let mrb = open_mrb();

    mrb.init_gem::<WidgetGem>()
        .expect("installing the gem must succeed");

    // The surface must be reachable from plain Ruby source — the
    // embedder-shaped journey end to end.
    let mut cxt = beni::Ccontext::new(&mrb).expect("allocating the compiler context must succeed");
    cxt.filename(c"gem_test.rb");
    let got = cxt
        .load_nstring(b"BeniGem::Widget.new.answer")
        .expect("the test source must compile and run");
    assert!(
        pending_exception(&mrb).is_nil(),
        "evaluating the gem surface must not raise: {}",
        pending_exception(&mrb).to_string(&mrb)
    );
    assert_eq!(i32::try_convert(got, &mrb).ok(), Some(42));
}

#[test]
fn init_gem_surfaces_init_err_to_the_embedder() {
    let mrb = open_mrb();

    let err = mrb
        .init_gem::<RejectingGem>()
        .expect_err("the init failure must surface");
    assert!(
        err.message(&mrb).contains("superclass mismatch"),
        "the embedder must see init's own error: {}",
        err.message(&mrb)
    );
}

#[test]
fn init_gem_catches_init_panic() {
    let mrb = open_mrb();

    let err = mrb
        .init_gem::<PanickingGem>()
        .expect_err("the panic must surface as Err");
    match err {
        Error::Panic(msg) => assert!(msg.contains("gem init went sideways")),
        other => panic!("an init panic must surface as Error::Panic, got {other}"),
    }
}
