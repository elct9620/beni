//! GC roots on `Mrb`.
//!
//! The arena reaches only as far as the C frame that opened it, so a
//! value a Rust caller holds past that frame needs a root — a hold that
//! keeps it reachable for the collector independently of the arena and
//! of any Ruby reference to it.
//!
//! `Mrb::gc_register_mark_object` is the shape whose root is never released.
//! Never releasing is what makes it safe on every release: before mruby
//! 4.1 the registry is keyed by value rather than by registration, so a
//! removal drops every root over that value, and a shape that never
//! removes cannot drop another holder's.
//!
//! `BoxValue` is the releasable shape. From mruby 4.1 the registry counts
//! registrations, so each guard registers once and removes once. Before
//! 4.1 the guard takes a slot in a table the interpreter holds instead,
//! the per-root identity the registry lacks there.

#[cfg(mruby_lt_4_1)]
use crate::Error;
use crate::{sys::AsRawValue, Mrb, ReprValue};
use beni_sys as sys;

impl Mrb {
    /// Root `value` for this interpreter's remaining lifetime, so it stays
    /// reachable for the collector however the arena moves and whether
    /// or not Ruby references it. The root is never released, so the
    /// value is never reclaimed — the shape for a value an embedder
    /// holds as long as the VM itself, such as a cached class handle.
    /// Rooting an immediate value is a no-op, immediates being values
    /// the collector never reclaims. Mirrors magnus's
    /// `Ruby::gc_register_mark_object`.
    #[cfg(mruby_gte_4_1)]
    pub fn gc_register_mark_object<T: ReprValue>(&self, value: T) {
        // SAFETY: `self` is alive by the `&self` borrow and `value`
        // originates from the same VM; the registry only records the
        // value, and this shape never removes it again.
        unsafe { sys::mrb_gc_register(self.as_ptr(), value.as_value().as_raw()) };
    }

    /// Root `value` for this interpreter's remaining lifetime, so it stays
    /// reachable for the collector however the arena moves and whether
    /// or not Ruby references it. The root is never released, so the
    /// value is never reclaimed — the shape for a value an embedder
    /// holds as long as the VM itself, such as a cached class handle.
    /// Rooting an immediate value is a no-op, immediates being values
    /// the collector never reclaims. Mirrors magnus's
    /// `Ruby::gc_register_mark_object`, but answers a `Result`: before
    /// mruby 4.1 the registry is an Array, which refuses a root past its
    /// length limit with an `ArgumentError`, surfaced as `Err`
    /// (`mrb_gc_register`, `vendor/mruby/src/gc.c`).
    #[cfg(mruby_lt_4_1)]
    pub fn gc_register_mark_object<T: ReprValue>(&self, value: T) -> Result<(), Error> {
        self.protect_unit(|mrb| {
            // SAFETY: `mrb` is alive inside the protect frame, which
            // catches the refusal, and `value` originates from the same VM;
            // this shape never removes the root again.
            unsafe { sys::mrb_gc_register(mrb.as_ptr(), value.as_value().as_raw()) };
        })
    }
}

/// A value rooted until this guard drops, so it stays reachable for the
/// collector however the arena moves and whether or not Ruby references
/// it. Each guard owns one root: dropping it releases that root alone,
/// leaving any other root over the same value standing. Mirrors magnus's
/// `value::BoxValue`, taking the interpreter its root lives in, since an
/// mruby process runs many. It dereferences to the value but never
/// replaces it: mruby roots a value, not a place a value is stored.
///
/// The guard borrows the interpreter, so it stays on the thread that
/// made it:
///
/// ```compile_fail
/// fn carried<T: Send>() {}
/// carried::<beni::value::BoxValue<'static, beni::Value>>();
/// ```
pub struct BoxValue<'mrb, T: ReprValue> {
    mrb: &'mrb Mrb,
    value: T,
    #[cfg(mruby_lt_4_1)]
    root: slots::RootIndex,
}

impl<'mrb, T: ReprValue> BoxValue<'mrb, T> {
    /// Root `value` in `mrb` until the guard drops.
    pub fn new(mrb: &'mrb Mrb, value: T) -> Self {
        #[cfg(mruby_gte_4_1)]
        // SAFETY: `mrb` is alive by the borrow and `value` originates from
        // the same VM; the guard's drop removes this one registration.
        unsafe {
            sys::mrb_gc_register(mrb.as_ptr(), value.as_value().as_raw())
        };
        BoxValue {
            mrb,
            value,
            #[cfg(mruby_lt_4_1)]
            root: slots::register(mrb, value.as_value()),
        }
    }
}

impl<T: ReprValue> core::ops::Deref for BoxValue<'_, T> {
    type Target = T;

    fn deref(&self) -> &T {
        &self.value
    }
}

impl<T: ReprValue> AsRef<T> for BoxValue<'_, T> {
    fn as_ref(&self) -> &T {
        &self.value
    }
}

impl<T: ReprValue> Drop for BoxValue<'_, T> {
    fn drop(&mut self) {
        #[cfg(mruby_gte_4_1)]
        // SAFETY: `self.mrb` is alive by the borrow, and this guard made
        // exactly one registration of the value, which this undoes.
        unsafe {
            sys::mrb_gc_unregister(self.mrb.as_ptr(), self.value.as_value().as_raw())
        };
        #[cfg(mruby_lt_4_1)]
        // SAFETY: `BoxValue::new` registered the root with this
        // interpreter, and only the drop unregisters it.
        unsafe {
            slots::unregister(self.mrb, &self.root)
        };
    }
}

/// The guarded value, held in the converting frame's arena before the
/// guard releases its root. Mirrors magnus's `IntoValue` for `BoxValue`,
/// whose value the conservative stack scan keeps instead.
impl<T: ReprValue> crate::IntoValue for BoxValue<'_, T> {
    #[inline]
    fn into_value(self, _: &Mrb) -> crate::Value {
        self.mrb.gc_protect(self.value.as_value())
    }
}

#[cfg(mruby_lt_4_1)]
mod slots;
