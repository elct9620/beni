//! `EmergencyGcAllocator` and `Mrb::with_emergency_gc`: a collection and
//! a second try for a Rust allocation that finds no memory, as mruby
//! gives its own (`mrb_realloc_simple`, `vendor/mruby/src/gc.c`).
//!
//! The allocator is one per process and interpreters are many, so a
//! closure names the one its thread collects.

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
    static COLLECTED: Cell<*mut sys::mrb_state> = const { Cell::new(null_mut()) };

    /// The interpreter a failed allocation is collecting now, or NULL.
    static COLLECTING: Cell<*mut sys::mrb_state> = const { Cell::new(null_mut()) };

    /// The payloads such collections kept, newest first.
    static KEPT: Cell<*mut Kept> = const { Cell::new(null_mut()) };

    /// The interpreter whose kept payloads are being dropped, or NULL.
    static RELEASING: Cell<*mut sys::mrb_state> = const { Cell::new(null_mut()) };
}

/// A payload whose data object a failed allocation collected. Its `Drop`
/// is the consumer's code, and the allocation may stand anywhere in it, so
/// the `Drop` waits until that code uses the interpreter.
pub(crate) struct Kept {
    mrb: *mut sys::mrb_state,
    next: *mut Kept,
    release: unsafe fn(*mut Kept, &Mrb),
}

/// Whether a failed allocation is collecting `mrb`.
pub(crate) fn is_collecting(mrb: *mut sys::mrb_state) -> bool {
    COLLECTING.try_with(Cell::get).unwrap_or(null_mut()) == mrb
}

/// Keep a payload for `release_kept` to pass to `release`.
///
/// # Safety
///
/// `kept` is writable, and stays in place until `release` takes it.
pub(crate) unsafe fn keep(
    kept: *mut Kept,
    mrb: *mut sys::mrb_state,
    release: unsafe fn(*mut Kept, &Mrb),
) {
    let next = KEPT.replace(kept);
    // SAFETY: forwarded from the caller.
    unsafe { kept.write(Kept { mrb, next, release }) };
}

/// Drop the payloads kept for `mrb`. A failed allocation collecting it, or
/// a kept payload's own `Drop`, leaves them for the next call.
#[inline]
pub(crate) fn release_kept(mrb: &Mrb) {
    if !KEPT.try_with(Cell::get).unwrap_or(null_mut()).is_null() {
        release_each_kept(mrb);
    }
}

#[cold]
fn release_each_kept(mrb: &Mrb) {
    if is_collecting(mrb.as_ptr()) || RELEASING.get() == mrb.as_ptr() {
        return;
    }
    let prev_releasing = RELEASING.replace(mrb.as_ptr());
    while let Some(kept) = take_kept(mrb.as_ptr()) {
        // SAFETY: `keep` recorded `release` beside the payload, now taken
        // off the list.
        unsafe { ((*kept).release)(kept, mrb) };
    }
    RELEASING.set(prev_releasing);
}

/// Take the newest payload kept for `mrb` off the list.
fn take_kept(mrb: *mut sys::mrb_state) -> Option<*mut Kept> {
    let mut previous: *mut Kept = null_mut();
    let mut kept = KEPT.get();
    while !kept.is_null() {
        // SAFETY: a listed payload stays in place until it is taken off.
        let next = unsafe { (*kept).next };
        // SAFETY: as above.
        if unsafe { (*kept).mrb } == mrb {
            if previous.is_null() {
                KEPT.set(next);
            } else {
                // SAFETY: as above.
                unsafe { (*previous).next = next };
            }
            return Some(kept);
        }
        previous = kept;
        kept = next;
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
        request(|| unsafe { self.0.alloc(layout) })
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        // SAFETY: forwarded from the caller.
        request(|| unsafe { self.0.alloc_zeroed(layout) })
    }

    unsafe fn realloc(&self, block: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        // SAFETY: forwarded from the caller; a `realloc` that returns no
        // block leaves the old one as it was.
        request(|| unsafe { self.0.realloc(block, layout, new_size) })
    }

    unsafe fn dealloc(&self, block: *mut u8, layout: Layout) {
        // SAFETY: forwarded from the caller.
        unsafe { self.0.dealloc(block, layout) }
    }
}

/// The block `ask` returns, asked once more after a collection when it
/// returns none.
#[inline]
fn request(ask: impl Fn() -> *mut u8) -> *mut u8 {
    let block = ask();
    if block.is_null() && collect() {
        ask()
    } else {
        block
    }
}

/// Collect the interpreter this thread names, returning whether it names
/// one.
#[cold]
fn collect() -> bool {
    let mrb = COLLECTED.try_with(Cell::get).unwrap_or(null_mut());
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

/// Leave nothing of `mrb` on this thread as it closes. Its name and its
/// kept payloads outlast a closure another interpreter's exception left.
pub(crate) fn forget(mrb: &Mrb) {
    let _ = COLLECTED.try_with(|collected| {
        if collected.get() == mrb.as_ptr() {
            collected.set(null_mut());
        }
    });
    release_kept(mrb);
}

impl Mrb {
    /// Run `f`, and while it runs, run one complete collection of this
    /// interpreter whenever a Rust allocation on this thread finds no
    /// memory, then try the allocation once more. It takes effect where
    /// the process's global allocator is an `EmergencyGcAllocator`;
    /// without one it only runs `f`.
    ///
    /// An allocation may stand anywhere in `f`, under a lock too, so a
    /// payload with a `Drop` is kept rather than dropped there. It is
    /// dropped once `f` ends, or sooner as another is wrapped or
    /// `Mrb::gc_start` runs. `DataType::free_immediately` declares a type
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
        let prev_collected = COLLECTED.replace(self.as_ptr());
        // Neither a raise nor a panic leaves this frame, so what was named
        // outside is named again however `f` ends.
        let raised = match self.protect_unit(|mrb| {
            *ended = Some(std::panic::catch_unwind(AssertUnwindSafe(f)));
            // SAFETY: `mrb` is alive; the helper only reads the index.
            arena = unsafe { sys::mrb_gc_arena_save_func(mrb.as_ptr()) };
        }) {
            Err(Error::Exception(exc)) => Some(exc),
            _ => None,
        };
        COLLECTED.set(prev_collected);
        if let Some(exc) = raised {
            release_kept(self);
            // SAFETY: `exc` is the exception `f` left to the frame outside
            // this one, and `ended` holds `None`, as `f` never returned.
            unsafe { sys::mrb_exc_raise(self.as_ptr(), exc.as_raw()) }
        }
        // SAFETY: the protected frame lowered the index and wrote no slot,
        // so raising it back protects what `f` handed out again.
        unsafe { sys::mrb_gc_arena_restore_func(self.as_ptr(), arena) };
        release_kept(self);
        match ManuallyDrop::into_inner(ended) {
            Some(Ok(value)) => value,
            Some(Err(panic)) => std::panic::resume_unwind(panic),
            None => unreachable!("a body that raised nothing ran to its end"),
        }
    }
}
