use crate::support::{open_mrb, Is};
use beni::prelude::*;
use beni::TryConvert;
use beni::{FromValue, IntoValue, RObject, TypedData};
use std::sync::atomic::{AtomicUsize, Ordering};

/// Payload with no observable drop — the value wrapped where only the
/// data object's class matters.
#[beni::wrap(class = "BeniDataClassBase", name = "BeniHolder")]
struct Holder {
    tag: i32,
}

/// Drop probe with its own counter — kept distinct from `Holder` so
/// the roundtrip test's VM teardown cannot perturb the assertion.
static PROBE_DROPS: AtomicUsize = AtomicUsize::new(0);

#[beni::wrap(class = "BeniDropHolder", name = "BeniDropProbe")]
struct DropProbe;
impl Drop for DropProbe {
    fn drop(&mut self) {
        PROBE_DROPS.fetch_add(1, Ordering::SeqCst);
    }
}

#[test]
fn release_hook_drops_the_boxed_value_on_close() {
    PROBE_DROPS.store(0, Ordering::SeqCst);
    {
        let mrb = open_mrb();
        let class = mrb
            .define_class(c"BeniDropHolder", mrb.class_object())
            .expect("defining the data class must succeed");
        DropProbe::register_classes(&mrb).expect("registering an ordinary class must succeed");

        // Root the data object so it survives until close, then let the
        // VM drop: `mrb_close` sweeps it and invokes the release hook.
        let obj = mrb.wrap_as(DropProbe, class).as_value();
        mrb.gv_set(c"$beni_data_probe", obj)
            .expect("the name interns");
    }
    assert_eq!(
        PROBE_DROPS.load(Ordering::SeqCst),
        1,
        "the release hook must drop the boxed payload exactly once"
    );
}

/// Records which thread released it, so a close on a thread the
/// interpreter was handed to can be told from a close at home.
static RELEASED_ON: std::sync::Mutex<Option<std::thread::ThreadId>> = std::sync::Mutex::new(None);

#[beni::wrap(class = "BeniThreadHolder", name = "BeniThreadProbe")]
struct ThreadProbe;
impl Drop for ThreadProbe {
    fn drop(&mut self) {
        *RELEASED_ON
            .lock()
            .expect("the probe mutex is never poisoned") = Some(std::thread::current().id());
    }
}

#[test]
fn release_hook_runs_on_the_thread_the_interpreter_was_carried_to() {
    let mrb = open_mrb();
    let class = mrb
        .define_class(c"BeniThreadHolder", mrb.class_object())
        .expect("defining the data class must succeed");
    ThreadProbe::register_classes(&mrb).expect("registering an ordinary class must succeed");

    // Root the data object so nothing collects it before the close that
    // happens on the far thread.
    let obj = mrb.wrap_as(ThreadProbe, class).as_value();
    mrb.gv_set(c"$beni_thread_probe", obj)
        .expect("the name interns");

    let closer = std::thread::spawn(move || {
        let id = std::thread::current().id();
        drop(mrb);
        id
    })
    .join()
    .expect("the thread carrying the interpreter ran to completion");

    assert_ne!(
        closer,
        std::thread::current().id(),
        "the close must have happened away from this thread"
    );
    assert_eq!(
        *RELEASED_ON
            .lock()
            .expect("the probe mutex is never poisoned"),
        Some(closer),
        "the payload is released wherever its interpreter is reached from"
    );
}

/// Records that its `Drop` ran, then panics — a consumer payload
/// whose destructor unwinds while the GC sweeps it from a C frame.
static PANIC_DROPS: AtomicUsize = AtomicUsize::new(0);

#[beni::wrap(class = "BeniPanicHolder", name = "BeniPanicOnDrop")]
struct PanicOnDrop;
impl Drop for PanicOnDrop {
    fn drop(&mut self) {
        PANIC_DROPS.fetch_add(1, Ordering::SeqCst);
        panic!("payload drop panics from the GC sweep");
    }
}

#[test]
fn release_hook_contains_a_panicking_drop_on_close() {
    PANIC_DROPS.store(0, Ordering::SeqCst);
    {
        let mrb = open_mrb();
        let class = mrb
            .define_class(c"BeniPanicHolder", mrb.class_object())
            .expect("defining the data class must succeed");
        PanicOnDrop::register_classes(&mrb).expect("registering an ordinary class must succeed");

        // Root the data object so `mrb_close` sweeps it and invokes the
        // release hook, which drops a payload whose `Drop` panics.
        let obj = mrb.wrap_as(PanicOnDrop, class).as_value();
        mrb.gv_set(c"$beni_data_panic", obj)
            .expect("the name interns");
    }
    // Reaching here proves the panic was contained at the hook: had
    // it unwound across mruby's C sweep frame the process would have
    // aborted instead. The drop still ran.
    assert_eq!(
        PANIC_DROPS.load(Ordering::SeqCst),
        1,
        "the release hook must run the payload's drop even when it panics"
    );
}

/// `err` is the data-class refusal: a `TypeError` naming the layouts that
/// can become a data class.
fn assert_data_class_refused(mrb: &beni::Mrb, err: beni::Error) {
    let message = err.message(mrb);
    match err {
        beni::Error::Exception(exc) => assert_eq!(exc.class(mrb).name(mrb), "TypeError"),
        other => panic!("the refusal must carry an exception, got {other:?}"),
    }
    assert!(
        message.contains("plain objects or data objects"),
        "the refusal must name the layouts a data class can come from: {message}"
    );
}

#[test]
fn a_data_class_refuses_a_singleton_class_so_no_data_object_shares_it() {
    let mrb = open_mrb();
    let mut cxt = beni::Ccontext::new(&mrb).expect("allocating the compile context must succeed");
    cxt.filename(c"data_singleton_test.rb");
    let owner = cxt
        .load_nstring(b"Object.new")
        .expect("the test source must compile and run");
    let singleton = RObject::from_value(owner)
        .expect("Object.new answers a plain object")
        .singleton_class(&mrb)
        .expect("an ordinary object has a singleton class");

    mrb.define_class(c"BeniDataClassBase", mrb.class_object())
        .expect("defining the holder's class must succeed");
    Holder::register_classes(&mrb).expect("registering an ordinary class must succeed");

    let err = singleton
        .set_instance_data_tt(&mrb)
        .expect_err("a singleton class must refuse to become a data class");
    assert_data_class_refused(&mrb, err);

    // Left as it was, the singleton class allocates no data object that would
    // share it with the object it belongs to.
    let wrapped = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        mrb.wrap_as(Holder { tag: 1 }, singleton)
    }));
    assert!(wrapped.is_err());
}

#[test]
fn a_data_class_refuses_an_exception_class_so_its_instances_stay_exceptions() {
    let mrb = open_mrb();
    let exception = mrb
        .class_get(c"Exception")
        .expect("Exception is a core class");
    let runtime_error = mrb
        .class_get(c"RuntimeError")
        .expect("RuntimeError is a core class");
    let own = mrb
        .define_class(c"BeniDataRefusedError", runtime_error)
        .expect("defining the exception subclass must succeed");

    for class in [exception, runtime_error, own] {
        let err = class
            .set_instance_data_tt(&mrb)
            .expect_err("an exception class must refuse to become a data class");
        assert_data_class_refused(&mrb, err);
        let still = <beni::ExceptionClass as beni::FromValue>::from_value(class.as_value())
            .expect("the refused class is still an exception class");
        assert!(still
            .new_str(&mrb, mrb.str_new("still an exception".as_bytes()).unwrap())
            .as_value()
            .is::<beni::Exception>());
    }
}

#[test]
fn a_data_class_refuses_every_built_in_layout_so_its_instances_keep_it() {
    let mrb = open_mrb();
    mrb.eval::<beni::Value>("class BeniDataRefusedString < String; end")
        .expect("defining the String subclass must succeed");

    for name in [
        c"String",
        c"Array",
        c"Hash",
        c"Range",
        c"Proc",
        c"Float",
        c"Integer",
        c"Symbol",
        c"Module",
        c"Class",
        c"BeniDataRefusedString",
    ] {
        let class = mrb.class_get(name).expect("the class is defined");
        let err = class
            .set_instance_data_tt(&mrb)
            .expect_err("a built-in layout must refuse to become a data class");
        assert_data_class_refused(&mrb, err);
    }

    // Left as it was, each class still allocates in its own layout: strings
    // and floats box, and the subclass's instances are strings its
    // inherited methods read.
    assert_eq!(
        String::try_convert(mrb.str_new(b"box").unwrap().as_value(), &mrb).ok(),
        Some("box".to_string())
    );
    assert!(1.5f32.into_value(&mrb).is::<beni::Float>());
    let joined = mrb
        .eval::<beni::Value>("BeniDataRefusedString.new('abc') + 'def'")
        .expect("the subclass still builds strings");
    assert_eq!(
        String::try_convert(joined, &mrb).ok(),
        Some("abcdef".to_string())
    );
}

#[test]
fn a_class_defined_from_a_data_class_is_one_and_accepts_again() {
    let mrb = open_mrb();
    let base = mrb
        .define_class(c"BeniDataClassBase", mrb.class_object())
        .expect("defining the base class must succeed");
    Holder::register_classes(&mrb).expect("registering an ordinary class must succeed");
    let derived = mrb
        .define_class(c"BeniDataClassDerived", base)
        .expect("defining the subclass must succeed");

    // A class defined from a data class is one too.
    let obj = mrb.wrap_as(Holder { tag: 3 }, derived);
    assert_eq!(obj.get::<Holder>(&mrb).map(|h| h.tag).ok(), Some(3));
    derived
        .set_instance_data_tt(&mrb)
        .expect("a class whose instances are data objects accepts again");
}

/// `err` is mruby's allocator refusal for `class`.
fn assert_allocator_undefined(mrb: &beni::Mrb, err: beni::Error, class: &str) {
    let message = err.message(mrb);
    match err {
        beni::Error::Exception(exc) => assert_eq!(exc.class(mrb).name(mrb), "TypeError"),
        other => panic!("the refusal must carry an exception, got {other:?}"),
    }
    assert_eq!(message, format!("allocator undefined for {class}"));
}

#[test]
fn an_undefined_allocator_refuses_new_and_allocate_but_not_a_wrap_or_copy() {
    let mrb = open_mrb();
    let class = mrb
        .define_class(c"BeniDataClassBase", mrb.class_object())
        .expect("defining the class must succeed");
    Holder::register_classes(&mrb).expect("registering an ordinary class must succeed");

    for src in ["BeniDataClassBase.new", "BeniDataClassBase.allocate"] {
        let err = mrb
            .eval::<beni::Value>(src)
            .expect_err("Ruby cannot allocate the class");
        assert_allocator_undefined(&mrb, err, "BeniDataClassBase");
    }

    // A wrap and mruby's copies allocate without the default allocator.
    let wrapped = mrb.wrap_as(Holder { tag: 5 }, class);
    assert_eq!(wrapped.get::<Holder>(&mrb).map(|h| h.tag).ok(), Some(5));
    for copy in [c"dup", c"clone"] {
        let copied = wrapped
            .as_value()
            .funcall::<_, _, beni::Value>(&mrb, copy, ())
            .expect("copying a data object still allocates");
        assert!(copied.is_kind_of(&mrb, class));
    }
}

#[test]
fn only_a_class_defined_after_the_allocator_is_undefined_inherits_it() {
    let mrb = open_mrb();
    let base = mrb
        .define_class(c"BeniDataAllocBase", mrb.class_object())
        .expect("defining the base class must succeed");
    let earlier = mrb
        .define_class(c"BeniDataAllocEarlier", base)
        .expect("defining the earlier subclass must succeed");
    base.undef_default_alloc_func(&mrb);
    mrb.define_class(c"BeniDataAllocLater", base)
        .expect("defining the later subclass must succeed");

    let err = mrb
        .eval::<beni::Value>("BeniDataAllocLater.new")
        .expect_err("a later subclass takes the undefined allocator");
    assert_allocator_undefined(&mrb, err, "BeniDataAllocLater");
    let instance = mrb
        .eval::<beni::Value>("BeniDataAllocEarlier.new")
        .expect("an earlier subclass keeps its allocator");
    assert!(instance.is_kind_of(&mrb, earlier));
}

#[test]
fn a_payload_reads_back_as_a_raw_pointer_through_either_handle() {
    let mrb = open_mrb();
    let class = mrb
        .define_class(c"BeniDataClassBase", mrb.class_object())
        .expect("defining the class must succeed");
    Holder::register_classes(&mrb).expect("registering an ordinary class must succeed");

    let obj = mrb.obj_wrap_as(Holder { tag: 9 }, class);
    let raw = beni::typed_data::Obj::as_ptr(obj);
    assert!(core::ptr::eq(raw, &*obj));
    let untyped = beni::RTypedData::from_value(obj.as_value()).expect("a data object");
    assert_eq!(untyped.as_ptr::<Holder>(&mrb).ok(), Some(raw));
    assert!(untyped.as_ptr::<DropProbe>(&mrb).is_err());
}
