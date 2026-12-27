//! `DataType<T>`, the data type a data object is tagged with, and what
//! makes a class a data class, allocating data objects (`CDATA`).
//!
//! A `DataType<T>` is a `'static` descriptor binding an mruby
//! `mrb_data_type` to the Rust type `T` it carries: its release hook
//! drops the boxed `T` when the data object is garbage-collected. mruby
//! compares descriptors by identity, so a data object's data type proves its
//! payload's Rust type; `typed_data` wraps and reads through it.

use crate::{Error, Mrb, RClass};
use beni_sys as sys;
use core::marker::PhantomData;

/// A `'static` descriptor binding an mruby data type to the Rust type
/// `T` it carries. Declare one per wrapped type as a `static`:
///
/// ```
/// use beni::DataType;
/// # struct MyRegex;
/// static REGEX_TYPE: DataType<MyRegex> = DataType::new(c"Regexp");
/// ```
///
/// The descriptor holds mruby's `mrb_data_type` — a release hook plus
/// a type name — beside the `T` marker that types the payload.
pub struct DataType<T> {
    raw: sys::mrb_data_type,
    _marker: PhantomData<T>,
}

// SAFETY: the descriptor carries no `T` value — only a release-hook
// function pointer and a `'static` type name, both immutable plain
// data. Reaching it from a thread reaches no `T`, so both markers hold
// regardless of `T`: one descriptor serves every interpreter, on
// whichever thread each is reached from.
unsafe impl<T> Send for DataType<T> {}
unsafe impl<T> Sync for DataType<T> {}

impl<T> DataType<T> {
    /// Construct a descriptor naming the wrapped type. `struct_name`
    /// labels the data type in mruby diagnostics; it is not the Ruby
    /// class name, which `TypedData::class` names.
    pub const fn new(struct_name: &'static core::ffi::CStr) -> Self {
        Self {
            raw: sys::mrb_data_type {
                struct_name: struct_name.as_ptr(),
                dfree: Some(Self::dfree),
            },
            _marker: PhantomData,
        }
    }

    /// mruby's release hook for this type: drop the boxed `T` the
    /// data object owned. Registered in the `mrb_data_type` and invoked by
    /// the GC (a C frame) in the middle of a collection.
    unsafe extern "C" fn dfree(mrb: *mut sys::mrb_state, ptr: *mut core::ffi::c_void) {
        if ptr.is_null() {
            return;
        }
        // SAFETY: `ptr` was produced by `Box::into_raw::<T>` by a wrap or a
        // copy against this same descriptor, so it is a live `Box<T>` the
        // GC is now releasing.
        let release = || unsafe { Self::release(ptr as *mut T) };
        if core::mem::needs_drop::<T>() {
            // SAFETY: mruby passes the live state that owns the object.
            unsafe { Mrb::borrow_raw(&mrb) }.isolate_release(release);
        } else {
            release();
        }
    }

    /// Drop the boxed payload in a frame of its own. A raise leaving `T`'s
    /// `Drop` crosses the box still to be freed; MSVC's long-jump frees it on
    /// the way, and aborts doing so inside an `extern "C"` frame, which this
    /// would otherwise be inlined into.
    ///
    /// # Safety
    ///
    /// `payload` came from `Box::into_raw` and is released once.
    #[inline(never)]
    unsafe fn release(payload: *mut T) {
        // SAFETY: forwarded from the caller.
        drop(unsafe { Box::from_raw(payload) });
    }

    /// Pointer to the underlying `mrb_data_type`. mruby stores this in
    /// each data object and compares it by identity at extraction, so it
    /// must outlive every wrapped object — which the `'static` data type
    /// `TypedData` names guarantees.
    #[inline]
    pub(crate) fn as_raw(&self) -> *const sys::mrb_data_type {
        &self.raw
    }

    /// The name mruby diagnostics show for this data type.
    pub(crate) fn name(&self) -> std::borrow::Cow<'static, str> {
        // SAFETY: `struct_name` came from the `&'static CStr` handed to
        // `DataType::new`.
        unsafe { core::ffi::CStr::from_ptr(self.raw.struct_name) }.to_string_lossy()
    }
}

impl Mrb {
    /// Run `release`, which runs a payload's `Drop`, so that it leaves the
    /// collection and any raise it interrupts as it found them. The object
    /// being released is still in the heap, so a collection started here
    /// would release it again; and the hook has no error channel, so a
    /// panic or a raise ends here.
    fn isolate_release(&self, release: impl FnOnce()) {
        let _scope = self.arena_scope();
        let mrb = self.as_ptr();
        // SAFETY: `self` is alive, and `exc` is NULL or the exception being
        // raised, which nothing reclaims while collection is off.
        let (was_disabled, prev_exc) = unsafe {
            (
                sys::mrb_gc_disable_func(mrb),
                core::mem::replace(&mut (*mrb).exc, core::ptr::null_mut()),
            )
        };
        let _ = self.protect_unit(|_| {
            let _ = crate::sys::catch_unwind(std::panic::AssertUnwindSafe(release));
        });
        // SAFETY: as above.
        unsafe {
            (*mrb).exc = prev_exc;
            if !was_disabled {
                sys::mrb_gc_enable_func(mrb);
            }
        }
    }
}

impl RClass {
    /// Make this class, and any class later defined from it, a data
    /// class: its instances allocate as data objects (`MRB_TT_CDATA`) for
    /// `typed_data`'s wraps. Only a class whose instances are plain objects
    /// or already data objects is accepted; a singleton class or a built-in
    /// layout (an exception, a string, a number, …) returns a
    /// `TypeError` and stays as it was, so mruby never reads a data object as
    /// that layout.
    pub fn set_instance_data_tt(self, mrb: &Mrb) -> Result<(), Error> {
        let tt = crate::class::instance_tt(self.as_internal());
        if tt != sys::MRB_TT_OBJECT && tt != sys::MRB_TT_CDATA {
            return Err(crate::try_convert::type_error(
                mrb,
                "can't make a class a data class unless its instances are plain objects or data objects",
            ));
        }
        // SAFETY: `self` originates from the live VM borrowed as `mrb`;
        // the shim only rewrites the class's instance-tt flag bits.
        unsafe { sys::mrb_set_instance_tt_func(self.as_internal(), sys::MRB_TT_CDATA) };
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_descriptor_crosses_threads_whatever_it_describes() {
        // The descriptor carries no `T`, so it is `Send` even where the
        // payload it names could not. A field of its own would end
        // that, and end it here.
        fn crosses<T: Send + Sync>() {}
        crosses::<crate::DataType<*const ()>>();
    }
}
