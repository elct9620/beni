//! `EmergencyGcAllocator` as the process's global allocator, over one a
//! test tells to have no memory.

use crate::support::{open_mrb, reuse_freed_slots, OwnedBytes};
use beni::prelude::*;
use beni::{EmergencyGcAllocator, Mrb, RString, TryConvert, TypedData, Value};
use core::cell::Cell;
use std::alloc::{GlobalAlloc, Layout, System};
use std::collections::HashMap;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::{Arc, Mutex};

thread_local! {
    static EXHAUSTION: Cell<Exhaustion> = const { Cell::new(Exhaustion::None) };
    static RELEASES: Cell<usize> = const { Cell::new(0) };
    static RELEASE_FOUND_MEMORY: Cell<Option<bool>> = const { Cell::new(None) };
}

#[derive(Clone, Copy)]
enum Exhaustion {
    None,
    /// This many requests in a row find no memory.
    Next(usize),
    /// Every request finds none, and the one after it does.
    EveryOther {
        satisfied: bool,
    },
}

/// `System`, with no memory for the requests `EXHAUSTION` picks.
struct Exhaustible;

impl Exhaustible {
    fn has_memory(&self) -> bool {
        match EXHAUSTION.get() {
            Exhaustion::None | Exhaustion::Next(0) => true,
            Exhaustion::Next(left) => {
                EXHAUSTION.set(Exhaustion::Next(left - 1));
                false
            }
            Exhaustion::EveryOther { satisfied } => {
                EXHAUSTION.set(Exhaustion::EveryOther {
                    satisfied: !satisfied,
                });
                !satisfied
            }
        }
    }
}

// SAFETY: every block comes from `System` and returns to it.
unsafe impl GlobalAlloc for Exhaustible {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if self.has_memory() {
            // SAFETY: forwarded from the caller.
            unsafe { System.alloc(layout) }
        } else {
            core::ptr::null_mut()
        }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        if self.has_memory() {
            // SAFETY: forwarded from the caller.
            unsafe { System.alloc_zeroed(layout) }
        } else {
            core::ptr::null_mut()
        }
    }

    unsafe fn realloc(&self, block: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        if self.has_memory() {
            // SAFETY: forwarded from the caller.
            unsafe { System.realloc(block, layout, new_size) }
        } else {
            core::ptr::null_mut()
        }
    }

    unsafe fn dealloc(&self, block: *mut u8, layout: Layout) {
        // SAFETY: forwarded from the caller.
        unsafe { System.dealloc(block, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: EmergencyGcAllocator<Exhaustible> = EmergencyGcAllocator::new(Exhaustible);

/// Whether an allocation succeeds when the first `failures` requests for
/// it find no memory.
fn finds_memory(failures: usize) -> bool {
    let mut bytes: Vec<u8> = Vec::new();
    EXHAUSTION.set(Exhaustion::Next(failures));
    let found = bytes.try_reserve_exact(64).is_ok();
    EXHAUSTION.set(Exhaustion::None);
    found
}

#[beni::wrap(class = "BeniEmergencyHolder", name = "BeniGarbage", free_immediately)]
struct Garbage {
    allocates: bool,
}
impl Drop for Garbage {
    fn drop(&mut self) {
        RELEASES.set(RELEASES.get() + 1);
        if self.allocates {
            RELEASE_FOUND_MEMORY.set(Some(finds_memory(1)));
        }
    }
}

/// Leave one payload only a collection releases.
fn leave_garbage(mrb: &Mrb, allocates: bool) {
    let class = mrb
        .define_class(c"BeniEmergencyHolder", mrb.class_object())
        .expect("defining the data class must succeed");
    Garbage::register_classes(mrb).expect("registering an ordinary class must succeed");
    RELEASES.set(0);
    let _scope = mrb.arena_scope();
    mrb.wrap_as(Garbage { allocates }, class);
}

fn raise(mrb: &Mrb, message: &'static core::ffi::CStr) {
    // SAFETY: `mrb` is alive, the class is a core one, and no frame the
    // raise leaves holds anything that needs dropping.
    unsafe {
        let class = beni::sys::mrb_class_get(mrb.as_ptr(), c"RuntimeError".as_ptr());
        beni::sys::mrb_raise(mrb.as_ptr(), class, message.as_ptr());
    }
}

#[test]
fn an_allocation_finding_no_memory_collects_and_succeeds() {
    let mrb = open_mrb();
    leave_garbage(&mrb, false);

    assert!(mrb.with_emergency_gc(|| finds_memory(1)));

    assert_eq!(RELEASES.get(), 1);
}

#[test]
fn an_allocation_still_finding_no_memory_fails() {
    let mrb = open_mrb();

    assert!(!mrb.with_emergency_gc(|| finds_memory(2)));
}

#[test]
fn growing_and_zeroed_allocations_are_tried_again() {
    let mrb = open_mrb();

    mrb.with_emergency_gc(|| {
        let mut grown = vec![7_u8; 8];
        EXHAUSTION.set(Exhaustion::Next(1));
        grown.reserve_exact(4096);
        EXHAUSTION.set(Exhaustion::Next(1));
        let zeroed = vec![0_u8; 4096];
        EXHAUSTION.set(Exhaustion::None);

        assert_eq!(grown, [7; 8]);
        assert!(zeroed.iter().all(|byte| *byte == 0));
    });
}

#[test]
fn outside_the_closure_nothing_is_collected() {
    let mrb = open_mrb();
    leave_garbage(&mrb, false);
    mrb.with_emergency_gc(|| ());

    assert!(!finds_memory(1));

    assert_eq!(RELEASES.get(), 0);
}

#[test]
fn on_another_thread_nothing_is_collected() {
    let mrb = open_mrb();

    let found = mrb.with_emergency_gc(|| std::thread::spawn(|| finds_memory(1)).join());

    assert!(!found.expect("the thread ends"));
}

#[test]
fn a_nested_closure_collects_its_own_interpreter_then_the_outer_again() {
    let (outer, inner) = (open_mrb(), open_mrb());
    leave_garbage(&outer, false);

    outer.with_emergency_gc(|| {
        assert!(inner.with_emergency_gc(|| finds_memory(1)));
        assert_eq!(RELEASES.get(), 0, "the inner closure names its own");

        assert!(finds_memory(1));
        assert_eq!(RELEASES.get(), 1, "the outer one is named again");
    });
}

#[test]
fn a_release_finding_no_memory_starts_no_collection() {
    let mrb = open_mrb();
    leave_garbage(&mrb, true);
    leave_garbage(&mrb, true);

    mrb.with_emergency_gc(|| finds_memory(1));

    assert_eq!(RELEASES.get(), 2, "each payload is released once");
    assert_eq!(RELEASE_FOUND_MEMORY.take(), Some(true));
}

#[test]
fn a_disabled_collector_stays_disabled() {
    let mrb = open_mrb();
    leave_garbage(&mrb, false);
    mrb.eval::<Value>("GC.disable").expect("GC.disable runs");

    mrb.with_emergency_gc(|| finds_memory(1));

    assert_eq!(RELEASES.get(), 0);
    let was_disabled: bool = mrb.eval("GC.enable").expect("GC.enable runs");
    assert!(was_disabled);
}

fn allocate(_mrb: &Mrb, _self: Value) -> bool {
    finds_memory(1)
}

#[test]
fn an_object_space_iteration_goes_on_past_an_allocation_finding_no_memory() {
    let mrb = open_mrb();
    leave_garbage(&mrb, false);
    mrb.class_object()
        .define_method(&mrb, c"allocate_now", beni::method!(allocate, 0))
        .expect("defining a method must succeed");

    let result: bool = mrb
        .with_emergency_gc(|| {
            mrb.eval("n = 0; ObjectSpace.each_object(Class) { allocate_now; n += 1 }; n > 5")
        })
        .expect("the iteration ends");

    assert!(result);
}

/// mruby 4.0's own allocation collects nothing once the collector is
/// sweeping; a Rust one does at whatever step it stands.
#[test]
fn a_collector_part_way_through_a_cycle_completes_one() {
    let mrb = open_mrb();
    for steps in 0..60 {
        {
            let _scope = mrb.arena_scope();
            for _ in 0..3000 {
                mrb.ary_new();
            }
        }
        mrb.gc_start();
        for _ in 0..steps {
            mrb.incremental_gc();
        }
        leave_garbage(&mrb, false);

        assert!(mrb.with_emergency_gc(|| finds_memory(1)));

        assert_eq!(RELEASES.get(), 1, "after {steps} steps");
    }
}

#[cfg(mruby_gte_4_1)]
#[test]
fn a_collector_handed_over_still_collects() {
    let mrb = open_mrb();
    leave_garbage(&mrb, false);
    mrb.gc_scheduler_driven(true)
        .expect("an enabled collector hands over");

    assert!(mrb.with_emergency_gc(|| finds_memory(1)));

    assert_eq!(RELEASES.get(), 1);
}

#[test]
fn a_value_handed_out_stays_reachable_after_the_closure() {
    let mrb = open_mrb();

    let (text, err) = mrb.with_emergency_gc(|| {
        let text = mrb.str_new(b"handed out").expect("a short string builds");
        let err = mrb
            .eval::<Value>("raise 'handed out too'")
            .expect_err("the program raises");
        (text, err)
    });

    reuse_freed_slots(&mrb);
    assert_eq!(text.owned_bytes(&mrb), b"handed out");
    assert_eq!(err.message(&mrb), "handed out too");
}

#[test]
fn a_panic_reaches_the_caller_and_clears_the_current_interpreter() {
    let mrb = open_mrb();

    let caught = catch_unwind(AssertUnwindSafe(|| {
        mrb.with_emergency_gc(|| std::panic::resume_unwind(Box::new("panicked")))
    }));

    assert_eq!(caught.unwrap_err().downcast_ref(), Some(&"panicked"));
    assert!(!finds_memory(1));
}

fn raise_inside(mrb: &Mrb, _self: Value) {
    mrb.with_emergency_gc(|| raise(mrb, c"left the closure"));
}

#[test]
fn an_exception_reaches_the_caller_and_clears_the_current_interpreter() {
    let mrb = open_mrb();
    mrb.class_object()
        .define_method(&mrb, c"raise_inside", beni::method!(raise_inside, 0))
        .expect("defining a method must succeed");

    let rescued: RString = mrb
        .eval("begin; raise_inside; rescue => e; e.message; end")
        .expect("the program rescues the exception");

    assert_eq!(rescued.owned_bytes(&mrb), b"left the closure");
    assert!(!finds_memory(1));
}

#[test]
fn closing_an_interpreter_another_ones_exception_left_current_clears_it() {
    let (outer, inner) = (open_mrb(), open_mrb());

    let left = beni::sys::protect(&outer, |outer| {
        inner.with_emergency_gc(|| raise(outer, c"left both"));
        beni::value::qnil().as_value()
    });
    assert!(left.is_err());
    drop(inner);

    assert!(!finds_memory(1));
}

#[test]
fn a_conversion_holds_what_it_reads_through_a_collection_at_every_allocation() {
    let mrb = open_mrb();

    let (list, map) = mrb.with_emergency_gc(|| {
        EXHAUSTION.set(Exhaustion::EveryOther { satisfied: true });
        let list = mrb
            .eval::<Value>("Array.new(40) { |i| 's' * i }")
            .and_then(|list| <Vec<String>>::try_convert(list, &mrb));
        let map = mrb
            .eval::<Value>("h = {}; 40.times { |i| h[i.to_s] = 'v' * i }; h")
            .and_then(|map| <HashMap<String, String>>::try_convert(map, &mrb));
        EXHAUSTION.set(Exhaustion::None);
        (list, map)
    });

    let (list, map) = (list.expect("strings convert"), map.expect("pairs convert"));
    assert!((0..40).all(|i| list[i] == "s".repeat(i)));
    assert!((0..40).all(|i| map[&i.to_string()] == "v".repeat(i)));
}

/// What code under test and a payload's `Drop` both lock.
type Table = Arc<Mutex<usize>>;

/// A payload whose `Drop` takes a lock.
#[beni::wrap(class = "BeniEmergencyHolder", name = "BeniLocking")]
struct Locking {
    dropped: Table,
}
impl Drop for Locking {
    fn drop(&mut self) {
        *self.dropped.lock().expect("no holder panicked") += 1;
    }
}

/// Leave `count` payloads only a collection releases, each counting its
/// `Drop` under the lock returned.
fn leave_locking(mrb: &Mrb, count: usize) -> Table {
    let class = mrb
        .define_class(c"BeniEmergencyHolder", mrb.class_object())
        .expect("defining the data class must succeed");
    Locking::register_classes(mrb).expect("registering an ordinary class must succeed");
    let dropped = Table::default();
    let _scope = mrb.arena_scope();
    for _ in 0..count {
        let dropped = dropped.clone();
        mrb.wrap_as(Locking { dropped }, class);
    }
    dropped
}

fn dropped(table: &Table) -> usize {
    *table.lock().expect("no holder panicked")
}

#[test]
fn an_allocation_under_a_lock_a_drop_takes_returns() {
    let mrb = open_mrb();
    let table = leave_locking(&mrb, 3);

    mrb.with_emergency_gc(|| {
        let held = table.lock().expect("no holder panicked");
        assert!(finds_memory(1));
        assert_eq!(*held, 0, "no payload is dropped under the lock");
    });

    assert_eq!(dropped(&table), 3, "each is dropped once the closure ends");
}

#[test]
fn a_proc_bodys_drop_is_deferred_like_any_payloads() {
    let mrb = open_mrb();
    let table = Table::default();
    let counted = Locking {
        dropped: table.clone(),
    };
    {
        let _scope = mrb.arena_scope();
        mrb.proc_from_fn(move |_, _, _| dropped(&counted.dropped) as i32);
    }

    mrb.with_emergency_gc(|| {
        let _held = table.lock().expect("no holder panicked");
        finds_memory(1);
    });

    assert_eq!(dropped(&table), 1);
}

#[test]
fn a_deferred_drop_runs_as_the_closure_uses_the_interpreter() {
    type Uses = fn(&Mrb);
    let uses: [(&str, Uses); 2] = [
        ("wraps", |mrb| drop(leave_locking(mrb, 1))),
        ("collects", |mrb| mrb.gc_start()),
    ];
    for (name, uses) in uses {
        let mrb = open_mrb();
        let table = leave_locking(&mrb, 2);

        mrb.with_emergency_gc(|| {
            finds_memory(1);
            assert_eq!(dropped(&table), 0, "{name}");
            uses(&mrb);
            assert_eq!(dropped(&table), 2, "{name}");
        });
    }
}

#[test]
fn a_deferred_drop_runs_on_the_interpreter_that_deferred_it() {
    let (outer, inner) = (open_mrb(), open_mrb());
    let table = leave_locking(&outer, 1);

    outer.with_emergency_gc(|| {
        finds_memory(1);
        inner.with_emergency_gc(|| finds_memory(1));
        inner.gc_start();
        assert_eq!(dropped(&table), 0);
    });

    assert_eq!(dropped(&table), 1);
}

fn collect_then_raise(mrb: &Mrb, _self: Value) {
    mrb.with_emergency_gc(|| {
        finds_memory(1);
        raise(mrb, c"left");
    });
}

#[test]
fn an_exception_leaving_the_closure_passes_the_payloads_it_drops() {
    let mrb = open_mrb();
    let table = leave_locking(&mrb, 2);
    mrb.class_object()
        .define_method(
            &mrb,
            c"collect_then_raise",
            beni::method!(collect_then_raise, 0),
        )
        .expect("defining a method must succeed");

    let message: RString = mrb
        .eval("begin; collect_then_raise; rescue => e; e.message; end")
        .expect("the exception is rescued");

    assert_eq!(message.owned_bytes(&mrb), b"left");
    assert_eq!(dropped(&table), 2);
}

#[test]
fn a_deferred_drop_outliving_its_closure_runs_as_the_interpreter_closes() {
    let (outer, inner) = (open_mrb(), open_mrb());
    let table = leave_locking(&inner, 1);

    let left = beni::sys::protect(&outer, |outer| {
        inner.with_emergency_gc(|| {
            finds_memory(1);
            raise(outer, c"past the inner closure");
        });
        beni::value::qnil().as_value()
    });
    assert!(left.is_err());
    assert_eq!(dropped(&table), 0);
    drop(inner);

    assert_eq!(dropped(&table), 1);
}
