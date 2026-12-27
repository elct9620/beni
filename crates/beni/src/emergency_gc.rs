//! `EmergencyGcAllocator` and `Mrb::with_emergency_gc`: a collection and
//! a second try for a Rust allocation that finds no memory, as mruby
//! gives its own (`mrb_realloc_simple`, `vendor/mruby/src/gc.c`).
//!
//! The allocator is one per process and interpreters are many, so a
//! closure makes one of them current on its thread.

use crate::{sys::AsRawValue, Error, Mrb};
use beni_sys as sys;
use core::cell::Cell;
use core::mem::ManuallyDrop;
use core::ptr::null_mut;
use std::alloc::{GlobalAlloc, Layout, System};
use std::panic::AssertUnwindSafe;

thread_local! {
    /// The interpreter a failed allocation on this thread collects, or
    /// NULL. Reading it allocates nothing: it is const-initialized and
    /// needs no drop.
    static CURRENT: Cell<*mut sys::mrb_state> = const { Cell::new(null_mut()) };

    /// The interpreter a failed allocation is collecting now, or NULL.
    static COLLECTING: Cell<*mut sys::mrb_state> = const { Cell::new(null_mut()) };

    /// The drops such collections deferred, newest first.
    static DEFERRED: Cell<*mut DeferredDrop> = const { Cell::new(null_mut()) };

    /// The interpreter whose deferred drops are running, or NULL.
    static DROPPING: Cell<*mut sys::mrb_state> = const { Cell::new(null_mut()) };
}

/// The deferred `Drop` of a payload whose data object a failed allocation
/// collected. A `Drop` is the consumer's code, and the allocation may be
/// anywhere in it, so the `Drop` waits until that code uses the interpreter.
pub(crate) struct DeferredDrop {
    mrb: *mut sys::mrb_state,
    next: *mut DeferredDrop,
    drop: unsafe fn(*mut DeferredDrop, &Mrb),
}

/// Whether a failed allocation is collecting `mrb`.
pub(crate) fn is_collecting(mrb: *mut sys::mrb_state) -> bool {
    COLLECTING.try_with(Cell::get).unwrap_or(null_mut()) == mrb
}

/// Defer a payload's `Drop` until `drop_deferred` passes it to `drop`.
///
/// # Safety
///
/// `deferred` is writable, and stays in place until `drop` takes it.
pub(crate) unsafe fn defer_drop(
    deferred: *mut DeferredDrop,
    mrb: *mut sys::mrb_state,
    drop: unsafe fn(*mut DeferredDrop, &Mrb),
) {
    let next = DEFERRED.replace(deferred);
    // SAFETY: forwarded from the caller.
    unsafe { deferred.write(DeferredDrop { mrb, next, drop }) };
}

/// Run the drops deferred for `mrb`. A failed allocation collecting it, or
/// a deferred `Drop` already running, leaves them for the next call.
#[inline]
pub(crate) fn drop_deferred(mrb: &Mrb) {
    if !DEFERRED.try_with(Cell::get).unwrap_or(null_mut()).is_null() {
        drop_deferred_slow(mrb);
    }
}

#[cold]
fn drop_deferred_slow(mrb: &Mrb) {
    if is_collecting(mrb.as_ptr()) || DROPPING.get() == mrb.as_ptr() {
        return;
    }
    let prev_dropping = DROPPING.replace(mrb.as_ptr());
    while let Some(deferred) = pop_deferred(mrb.as_ptr()) {
        // SAFETY: `defer_drop` stored `drop` for this payload, now taken
        // off the list.
        unsafe { ((*deferred).drop)(deferred, mrb) };
    }
    DROPPING.set(prev_dropping);
}

/// Take the newest drop deferred for `mrb` off the list.
fn pop_deferred(mrb: *mut sys::mrb_state) -> Option<*mut DeferredDrop> {
    let mut previous: *mut DeferredDrop = null_mut();
    let mut deferred = DEFERRED.get();
    while !deferred.is_null() {
        // SAFETY: a listed drop stays in place until it is taken off.
        let next = unsafe { (*deferred).next };
        // SAFETY: as above.
        if unsafe { (*deferred).mrb } == mrb {
            if previous.is_null() {
                DEFERRED.set(next);
            } else {
                // SAFETY: as above.
                unsafe { (*previous).next = next };
            }
            return Some(deferred);
        }
        previous = deferred;
        deferred = next;
    }
    None
}

/// A global allocator that collects when `A` has no memory for a request,
/// then asks `A` once more. What it collects is the interpreter whose
/// `Mrb::with_emergency_gc` closure is running on the thread; outside one
/// it is `A` alone.
///
/// ```
/// use beni::{EmergencyGcAllocator, Mrb};
/// use std::alloc::System;
///
/// #[global_allocator]
/// static ALLOCATOR: EmergencyGcAllocator = EmergencyGcAllocator::new(System);
///
/// let mrb = Mrb::open().unwrap();
/// let bytes = mrb.with_emergency_gc(|| vec![0_u8; 1024]);
/// # assert_eq!(bytes.len(), 1024);
/// ```
pub struct EmergencyGcAllocator<A = System>(A);

impl<A> EmergencyGcAllocator<A> {
    /// Serve every request through `alloc`.
    pub const fn new(alloc: A) -> Self {
        Self(alloc)
    }
}

// SAFETY: every block comes from `A` and returns to it under the layout
// the caller gave, and a second request is made only after the first
// returned no block.
unsafe impl<A: GlobalAlloc> GlobalAlloc for EmergencyGcAllocator<A> {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        // SAFETY: forwarded from the caller.
        retry_after_gc(|| unsafe { self.0.alloc(layout) })
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        // SAFETY: forwarded from the caller.
        retry_after_gc(|| unsafe { self.0.alloc_zeroed(layout) })
    }

    unsafe fn realloc(&self, block: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        // SAFETY: forwarded from the caller; a `realloc` that returns no
        // block leaves the old one as it was.
        retry_after_gc(|| unsafe { self.0.realloc(block, layout, new_size) })
    }

    unsafe fn dealloc(&self, block: *mut u8, layout: Layout) {
        // SAFETY: forwarded from the caller.
        unsafe { self.0.dealloc(block, layout) }
    }
}

/// The block `alloc` returns, asked once more after a collection when it
/// returns none.
#[inline]
fn retry_after_gc(alloc: impl Fn() -> *mut u8) -> *mut u8 {
    let block = alloc();
    if block.is_null() && collect() {
        alloc()
    } else {
        block
    }
}

/// Collect this thread's current interpreter, returning whether it has
/// one.
#[cold]
fn collect() -> bool {
    let mrb = CURRENT.try_with(Cell::get).unwrap_or(null_mut());
    if mrb.is_null() {
        return false;
    }
    // SAFETY: a named interpreter is alive: `with_emergency_gc` borrows it
    // while it is named, and `forget` ends a name that outlasts the borrow.
    let mrb = unsafe { Mrb::borrow_raw(&mrb) };
    let prev_collecting = COLLECTING.replace(mrb.as_ptr());
    mrb.gc_start();
    COLLECTING.set(prev_collecting);
    true
}

/// Leave nothing of `mrb` on this thread as it closes. A closure another
/// interpreter's exception left keeps `mrb` current and its drops deferred.
pub(crate) fn clear(mrb: &Mrb) {
    let _ = CURRENT.try_with(|current| {
        if current.get() == mrb.as_ptr() {
            current.set(null_mut());
        }
    });
    drop_deferred(mrb);
}

impl Mrb {
    /// Run `f`, and while it runs, run one complete collection of this
    /// interpreter whenever a Rust allocation on this thread finds no
    /// memory, then try the allocation once more. It takes effect where
    /// the process's global allocator is an `EmergencyGcAllocator`;
    /// without one it only runs `f`.
    ///
    /// An allocation may be anywhere in `f`, under a lock too, so the `Drop`
    /// of a payload collected there is deferred. It runs once `f` ends, or
    /// sooner as another payload is wrapped or `Mrb::gc_start` runs. `DataType::free_immediately` declares a type
    /// not to wait. A collector disabled or busy ignores the request, as it
    /// does `Mrb::gc_start`.
    ///
    /// The value `f` returns, a panic in it, and an exception it leaves to
    /// mruby all continue to the caller. Where another interpreter's
    /// exception leaves `f`, close this interpreter on the thread that ran
    /// it.
    pub fn with_emergency_gc<R>(&self, f: impl FnOnce() -> R) -> R {
        // MSVC's long-jump runs the cleanups of the frames it crosses, and
        // one in an `extern "C"` frame aborts. This body may be inlined into
        // such a frame, so nothing in it needs dropping when it raises.
        let mut ended = ManuallyDrop::new(None);
        let mut arena = 0;
        let prev_current = CURRENT.replace(self.as_ptr());
        // Neither a raise nor a panic leaves this frame, so what was
        // current outside is current again however `f` ends.
        let raised = match self.protect_unit(|mrb| {
            *ended = Some(std::panic::catch_unwind(AssertUnwindSafe(f)));
            // SAFETY: `mrb` is alive; the helper only reads the index.
            arena = unsafe { sys::mrb_gc_arena_save_func(mrb.as_ptr()) };
        }) {
            Err(Error::Exception(exc)) => Some(exc),
            _ => None,
        };
        CURRENT.set(prev_current);
        if let Some(exc) = raised {
            drop_deferred(self);
            // SAFETY: `exc` is the exception `f` left to the frame outside
            // this one, and `ended` holds `None`, as `f` never returned.
            unsafe { sys::mrb_exc_raise(self.as_ptr(), exc.as_raw()) }
        }
        // SAFETY: the protected frame lowered the index and wrote no slot,
        // so raising it back protects what `f` handed out again.
        unsafe { sys::mrb_gc_arena_restore_func(self.as_ptr(), arena) };
        drop_deferred(self);
        match ManuallyDrop::into_inner(ended) {
            Some(Ok(value)) => value,
            Some(Err(panic)) => std::panic::resume_unwind(panic),
            None => unreachable!("a body that raised nothing ran to its end"),
        }
    }
}
