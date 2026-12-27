//! GC arena bracketing on `Mrb`.
//!
//! mruby's GC does not scan the C stack; values created from C
//! frames stay alive through the fixed-size GC arena, which nothing
//! on the Rust side ever shrinks. A loop that allocates per
//! iteration therefore grows the arena until it overflows;
//! `Mrb::arena_scope` brackets such a region so its allocations are
//! released together.
//!
//! The safety contract is the spec's GC validity rule: a value
//! handed to Rust inside an arena scope is not used after that
//! scope ends, and a survivor carried out through `ArenaScope::escape`
//! counts as handed out where the scope was opened. The type system
//! does not enforce the rule; the consumer upholds it.

use crate::{sys::AsRawValue, Mrb, Value};
use beni_sys as sys;

/// RAII guard over a GC arena region. Dropping it restores the
/// arena index recorded at `Mrb::arena_scope`, releasing arena
/// protection for every value created inside; `escape` instead
/// carries a survivor out still protected. Scopes end in any
/// order: one ending after a scope opened before it releases nothing
/// more.
///
/// The guard borrows the interpreter, so it stays on the thread that
/// made it:
///
/// ```compile_fail
/// fn assert_send<T: Send>() {}
/// assert_send::<beni::ArenaScope<'static>>();
/// ```
pub struct ArenaScope<'mrb> {
    mrb: &'mrb Mrb,
    idx: core::ffi::c_int,
}

impl Mrb {
    /// Open an arena scope: record the current arena index and
    /// return the guard that restores it. A raise long-jumping out
    /// of the region skips the restore along with the whole C
    /// frame — mruby unwinds the arena with its own handler.
    pub fn arena_scope(&self) -> ArenaScope<'_> {
        ArenaScope {
            mrb: self,
            // SAFETY: `self` is alive; the save helper only reads
            // the index.
            idx: unsafe { sys::mrb_gc_arena_save_func(self.as_ptr()) },
        }
    }

    /// Protect `v` in the arena as it is handed to Rust, so it stays
    /// reachable after the object it was read out of lets it go.
    pub(crate) fn gc_protect(&self, v: Value) -> Value {
        // SAFETY: `self` is alive; `v` originates from the same VM, and
        // protecting an immediate is a no-op.
        unsafe { sys::mrb_gc_protect(self.as_ptr(), v.as_raw()) };
        v
    }
}

impl ArenaScope<'_> {
    /// End the scope letting `v` escape it: restore the arena index, then
    /// re-protect what `v` carries so it stays alive past the scope —
    /// restoring first is what frees the slot the survivor is
    /// re-protected into.
    ///
    /// `v` is a value, an `Error`, `()`, or a `Result` of these. A `?`
    /// inside the region drops the scope with the error still in hand,
    /// releasing the exception it carries, so gather the region's
    /// `Result` and let that escape:
    ///
    /// ```
    /// use beni::{prelude::*, Error, IntoValue, Mrb, Value};
    ///
    /// fn inspect_length(mrb: &Mrb, value: Value) -> Result<Value, Error> {
    ///     let scope = mrb.arena_scope();
    ///     let length = value
    ///         .funcall::<_, _, Value>(mrb, c"inspect", ())
    ///         .and_then(|text| text.funcall(mrb, c"length", ()));
    ///     scope.escape(length)
    /// }
    /// # let mrb = Mrb::open().unwrap();
    /// # let length = inspect_length(&mrb, 12i32.into_value(&mrb)).unwrap();
    /// # assert_eq!(length.inspect(&mrb), "2");
    /// ```
    pub fn escape<T: private::Escape>(self, v: T) -> T {
        let mrb = self.mrb;
        let idx = self.idx;
        // The release below replaces the one Drop would run.
        core::mem::forget(self);
        release_to(mrb, idx);
        v.protect(mrb);
        v
    }
}

mod private {
    use crate::{Error, Mrb, ReprValue};

    /// What `ArenaScope::escape` carries out of a scope.
    pub trait Escape {
        /// Protect the value this carries, if any, in the open arena.
        fn protect(&self, mrb: &Mrb);
    }

    impl<T: ReprValue> Escape for T {
        fn protect(&self, mrb: &Mrb) {
            mrb.gc_protect(self.as_value());
        }
    }

    impl Escape for () {
        fn protect(&self, _mrb: &Mrb) {}
    }

    impl Escape for Error {
        fn protect(&self, mrb: &Mrb) {
            if let Error::Exception(exc) = self {
                mrb.gc_protect(*exc);
            }
        }
    }

    impl<T: Escape> Escape for Result<T, Error> {
        fn protect(&self, mrb: &Mrb) {
            match self {
                Ok(v) => v.protect(mrb),
                Err(err) => err.protect(mrb),
            }
        }
    }
}

impl Drop for ArenaScope<'_> {
    fn drop(&mut self) {
        release_to(self.mrb, self.idx);
    }
}

/// Lower the arena index to `idx`, the index a scope recorded as it
/// opened. A scope opened before it and ended first has already lowered
/// the index past `idx`; raising it back would protect slots that no
/// longer hold anything live.
fn release_to(mrb: &Mrb, idx: core::ffi::c_int) {
    // SAFETY: `mrb` is alive; the shim only lowers the index.
    unsafe { sys::mrb_gc_arena_release_func(mrb.as_ptr(), idx) };
}
