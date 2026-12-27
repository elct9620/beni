//! What a payload's `Drop` may do to the interpreter releasing it. The
//! `Drop` runs in the middle of a collection, so none of it may start
//! another, and none of it may leave the release.

use crate::support::{open_mrb, pending_exception};
use beni::prelude::*;
use beni::{Mrb, RClass, TypedData, Value};
use core::cell::Cell;

const PAYLOADS: usize = 5;

thread_local! {
    /// The interpreter a payload reaches from its `Drop`.
    static RELEASING: Cell<Option<&'static Mrb>> = const { Cell::new(None) };
    static RELEASES: Cell<usize> = const { Cell::new(0) };
}

/// A payload whose `Drop` counts itself, then runs what it holds.
#[beni::wrap(class = "BeniReleaseHolder", name = "BeniOnRelease")]
struct OnRelease(fn(&Mrb));
impl Drop for OnRelease {
    fn drop(&mut self) {
        RELEASES.set(RELEASES.get() + 1);
        // A payload released twice stops here, so the count reports it
        // instead of the stack running out.
        if let Some(mrb) = RELEASING.get().filter(|_| RELEASES.get() <= PAYLOADS) {
            (self.0)(mrb);
        }
    }
}

/// An interpreter for a payload to reach. It is never closed, as a payload
/// reaches it through a `'static` borrow.
fn open_releasing() -> (&'static Mrb, RClass) {
    let mrb: &'static Mrb = Box::leak(Box::new(open_mrb()));
    let class = mrb
        .define_class(c"BeniReleaseHolder", mrb.class_object())
        .expect("defining the data class must succeed");
    OnRelease::register_classes(mrb).expect("registering an ordinary class must succeed");
    RELEASING.set(Some(mrb));
    RELEASES.set(0);
    (mrb, class)
}

fn unreachable_payloads(mrb: &Mrb, class: RClass, count: usize, on_release: fn(&Mrb)) {
    let _scope = mrb.arena_scope();
    for _ in 0..count {
        mrb.wrap_as(OnRelease(on_release), class);
    }
}

/// Collect `PAYLOADS` payloads whose `Drop` runs `on_release`, then assert
/// each was released once and the interpreter still collects.
fn assert_released_once(on_release: fn(&Mrb)) {
    let (mrb, class) = open_releasing();
    unreachable_payloads(mrb, class, PAYLOADS, on_release);

    mrb.gc_start();
    assert_eq!(RELEASES.get(), PAYLOADS, "each payload is released once");

    unreachable_payloads(mrb, class, 1, |_| ());
    mrb.gc_start();
    assert_eq!(
        RELEASES.get(),
        PAYLOADS + 1,
        "collection goes on afterwards"
    );
    RELEASING.set(None);
}

fn raise(mrb: &Mrb) {
    // SAFETY: `mrb` is alive, the class is a core one, and this frame holds
    // nothing to drop when the raise long-jumps out of it.
    unsafe {
        let class = beni::sys::mrb_class_get(mrb.as_ptr(), c"RuntimeError".as_ptr());
        beni::sys::mrb_raise(mrb.as_ptr(), class, c"raised by a release".as_ptr());
    }
}

#[test]
fn a_release_asking_for_a_collection_starts_none() {
    assert_released_once(Mrb::gc_start);
    assert_released_once(Mrb::incremental_gc);
    assert_released_once(|mrb| {
        mrb.eval::<Value>("GC.start").expect("GC.start succeeds");
    });
}

#[cfg(mruby_gte_4_1)]
#[test]
fn a_release_stepping_the_collector_does_no_work() {
    assert_released_once(|mrb| assert_eq!(mrb.gc_step(), 0));
}

#[test]
fn a_release_allocating_starts_no_collection() {
    assert_released_once(|mrb| {
        for _ in 0..5000 {
            mrb.ary_new();
        }
    });
}

#[test]
fn a_raise_or_a_panic_stays_inside_its_release() {
    assert_released_once(raise);
    assert_released_once(|_| panic!("a payload's drop panics"));
}

#[test]
fn a_raise_ending_a_release_leaves_the_arena_as_it_was() {
    let (mrb, class) = open_releasing();
    unreachable_payloads(mrb, class, PAYLOADS, raise);
    // SAFETY: `mrb` is alive; the helper only reads the arena index.
    let arena = || unsafe { beni::sys::mrb_gc_arena_save_func(mrb.as_ptr()) };
    let before = arena();

    mrb.gc_start();

    assert_eq!(RELEASES.get(), PAYLOADS);
    assert_eq!(arena(), before);
    RELEASING.set(None);
}

#[test]
fn a_release_leaves_the_exception_being_raised() {
    let (mrb, class) = open_releasing();
    unreachable_payloads(mrb, class, 1, |mrb| {
        mrb.eval::<Value>("raise 'inside the release'")
            .expect_err("the program raises");
    });
    let raising: Value = mrb
        .eval("RuntimeError.new('raised before the collection')")
        .expect("the exception is built");
    // SAFETY: `mrb` is alive and `raising` is an exception object of its
    // own, which is what mruby stores here as it raises.
    unsafe {
        (*mrb.as_ptr()).exc =
            beni::sys::mrb_obj_ptr_func(beni::sys::AsRawValue::as_raw(raising)).cast();
    }

    mrb.gc_start();

    assert_eq!(RELEASES.get(), 1);
    assert!(pending_exception(mrb).is_equal(mrb, raising));
    // SAFETY: as above.
    unsafe { (*mrb.as_ptr()).exc = core::ptr::null_mut() };
    RELEASING.set(None);
}
