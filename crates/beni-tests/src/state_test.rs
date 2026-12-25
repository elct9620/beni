use crate::support::open_mrb;
use crate::support::OwnedBytes;
use beni::prelude::*;

#[test]
fn open_boots_and_closes_a_live_interpreter() {
    // With the vendored archive linked, `open` boots a real
    // interpreter through `mrb_open`; the drop runs `mrb_close`.
    // This is the host-native smoke test of the whole link graph
    // (bindings + static wrappers + the archive).
    let mrb = open_mrb();
    drop(mrb);
}

#[test]
fn a_handle_crosses_threads_inside_an_opaque_with_its_interpreter() {
    use beni::value::Opaque;
    use beni::RString;

    let mrb = open_mrb();
    let text = mrb.str_new(b"carried").unwrap();
    mrb.gv_set(c"$opaque_held", text.as_value())
        .expect("a global accepts the string");
    let carried: Opaque<RString> = Opaque::from(text);

    let read = std::thread::spawn(move || {
        let text = mrb.get_inner(carried);
        let by_ref = *mrb.get_inner_ref(&carried);
        assert!(text.as_value().is_equal(&mrb, by_ref.as_value()));
        text.to_string(&mrb).expect("the carried string renders")
    })
    .join()
    .expect("the thread unwrapping the handle ran to completion");

    assert_eq!(read, "carried");
}

#[test]
fn an_interpreter_is_carried_between_threads() {
    use beni::TryConvert;

    // One interpreter, reached from two threads in turn: it opens
    // here, evaluates on the thread it is handed to, comes back,
    // and the state the far thread wrote is what this one reads.
    let mrb = open_mrb();
    let here = mrb
        .eval::<beni::Value>("1 + 2")
        .expect("evaluates on this thread");
    assert_eq!(i32::try_convert(here, &mrb).ok(), Some(3));

    let mrb = std::thread::spawn(move || {
        let there = mrb
            .eval::<beni::Value>("$carried = 40 + 2")
            .expect("evaluates on the thread it was handed to");
        assert_eq!(i32::try_convert(there, &mrb).ok(), Some(42));
        mrb
    })
    .join()
    .expect("the thread carrying the interpreter ran to completion");

    let back = mrb
        .eval::<beni::Value>("$carried")
        .expect("evaluates here again");
    assert_eq!(
        i32::try_convert(back, &mrb).ok(),
        Some(42),
        "the interpreter carried its own heap across both handovers"
    );
}

#[test]
fn gc_triggers_keep_a_reachable_value_valid() {
    use beni::{FromValue, RString};

    let mrb = open_mrb();

    // Anchor one survivor through a global so it stays reachable
    // across collection; pile up unreachable garbage around it.
    mrb.gv_set(c"$survivor", mrb.str_new(b"survivor").unwrap().as_value())
        .expect("the name interns");
    for _ in 0..64 {
        let _ = mrb.str_new(b"garbage").unwrap();
    }

    // Both triggers run without raising; the VM survives.
    mrb.gc_start();
    mrb.incremental_gc();

    // The reachable survivor is still a valid String afterwards.
    let kept = mrb
        .gv_get::<_, beni::Value>(c"$survivor")
        .expect("the global reads");
    let kept = RString::from_value(kept).expect("the survivor is String-tagged");
    assert_eq!(kept.owned_bytes(&mrb), b"survivor");
}

/// Counts the probes the collector reclaimed, apart from every other
/// test's counter.
#[cfg(mruby_gte_4_1)]
static STEPPED_DROPS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

#[cfg(mruby_gte_4_1)]
#[beni::wrap(class = "BeniSteppedHolder", name = "BeniSteppedProbe")]
struct SteppedProbe;

#[cfg(mruby_gte_4_1)]
impl Drop for SteppedProbe {
    fn drop(&mut self) {
        STEPPED_DROPS.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    }
}

/// With the task scheduler driving collection, neither allocation nor
/// the allocation path's own step advances the collector, so the steps
/// `gc_step` takes are the only ones — and enough of them still reclaim
/// garbage.
#[cfg(mruby_gte_4_1)]
#[test]
fn only_gc_step_collects_while_the_scheduler_drives_collection() {
    use beni::TypedData;

    let mrb = open_mrb();
    let class = mrb
        .define_class(c"BeniSteppedHolder", mrb.class_object())
        .expect("defining the data class must succeed");
    SteppedProbe::register_classes(&mrb).expect("registering an ordinary class must succeed");
    mrb.gc_scheduler_driven(true)
        .expect("an enabled collector hands over");
    {
        let _scope = mrb.arena_scope();
        for _ in 0..64 {
            let _ = mrb.wrap_as(SteppedProbe, class);
        }
    }

    for _ in 0..1000 {
        mrb.incremental_gc();
    }
    assert_eq!(
        STEPPED_DROPS.load(std::sync::atomic::Ordering::SeqCst),
        0,
        "the allocation path's step stays idle once collection is handed over"
    );

    let work: usize = (0..1000).map(|_| mrb.gc_step()).sum();

    assert!(work > 0, "the steps report the work they did");
    assert!(
        STEPPED_DROPS.load(std::sync::atomic::Ordering::SeqCst) > 0,
        "the requested steps must complete a cycle that frees the garbage"
    );
}

#[cfg(mruby_gte_4_1)]
#[test]
fn gc_step_on_a_disabled_collector_does_no_work() {
    let mrb = open_mrb();
    mrb.eval::<beni::Value>("GC.disable")
        .expect("GC.disable runs");

    assert_eq!(mrb.gc_step(), 0);
}

/// A buffer generous enough to carve several heap pages from; the
/// page struct is private to mruby's gc.c, so the size is chosen to
/// clear it rather than computed from it.
const REGION_BYTES: usize = 512 * 1024;

#[test]
fn a_generous_region_yields_pages_the_vm_then_allocates_into() {
    let mrb = open_mrb();
    let buf = Box::leak(vec![0u8; REGION_BYTES].into_boxed_slice());

    let pages = mrb.gc_add_region(buf);
    assert!(pages > 0, "a {REGION_BYTES}-byte buffer must yield pages");

    // The VM keeps working with the region linked in, and closing it
    // releases only the descriptors — never the caller's buffer.
    for _ in 0..2048 {
        let _ = mrb
            .str_new(b"allocated after the region was added")
            .unwrap();
    }
    mrb.gc_start();
    drop(mrb);
}

#[test]
fn a_region_too_small_for_one_page_yields_none() {
    let mrb = open_mrb();
    let buf = Box::leak(vec![0u8; 16].into_boxed_slice());

    assert_eq!(
        mrb.gc_add_region(buf),
        0,
        "a buffer too small to hold one page must add none"
    );

    // Adding nothing leaves the interpreter allocating as before.
    let kept = mrb.str_new(b"still allocating").unwrap();
    assert_eq!(kept.owned_bytes(&mrb), b"still allocating");
}

#[cfg(mruby_gte_4_1)]
#[test]
fn a_handed_over_collector_reports_pending_work_until_stepped() {
    let mrb = open_mrb();
    for _ in 0..64 {
        let _ = mrb
            .str_new(b"garbage before the handover")
            .expect("a short string allocates");
    }
    assert!(
        !mrb.is_gc_scheduler_pending(),
        "the allocation path drives collection, so no step is pending"
    );

    mrb.gc_scheduler_driven(true)
        .expect("an enabled collector hands over");
    for _ in 0..64 {
        let _ = mrb
            .str_new(b"garbage after the handover")
            .expect("a short string allocates");
    }
    assert!(
        mrb.is_gc_scheduler_pending(),
        "allocation leaves work pending"
    );

    mrb.gc_scheduler_driven(false)
        .expect("handing back never raises");
    assert!(!mrb.is_gc_scheduler_pending());
}

#[cfg(mruby_gte_4_1)]
#[test]
fn handing_over_a_disabled_collector_answers_err() {
    let mrb = open_mrb();
    mrb.eval::<beni::Value>("GC.disable")
        .expect("GC.disable runs");

    let err = mrb
        .gc_scheduler_driven(true)
        .expect_err("a disabled collector refuses the handover");
    let runtime_error = mrb
        .exc_get(c"RuntimeError")
        .expect("a core exception class");
    assert!(
        err.is_kind_of(&mrb, runtime_error),
        "got {}",
        err.message(&mrb)
    );
    assert!(!mrb.is_gc_scheduler_pending(), "the mode stays unchanged");
}
