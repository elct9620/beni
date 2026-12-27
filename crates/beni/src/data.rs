//! `DataType<T>`, the data type a data object is tagged with, and what
//! makes a class a data class, allocating data objects (`CDATA`).
//!
//! A `DataType<T>` is a `'static` descriptor binding an mruby
//! `mrb_data_type` to the Rust type `T` it carries: its release hook
//! drops the boxed `T` when the data object is garbage-collected. mruby
//! compares descriptors by identity, so a data object's data type proves its
//! payload's Rust type; `typed_data` wraps and reads through it.

use crate::emergency_gc::{self, DeferredDrop};
use crate::{Error, Mrb, RClass};
use beni_sys as sys;
use core::marker::PhantomData;
use core::mem::{needs_drop, offset_of, MaybeUninit};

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

    /// Drop a payload in the collection that releases it even where a
    /// failed Rust allocation started that collection, which otherwise
    /// defers the `Drop` until the interpreter is next used. Its memory is
    /// then there for the allocation.
    ///
    /// Such a collection starts wherever Rust allocates, so enable this
    /// where `T`'s `Drop` takes no lock and no `RefCell` borrow that code
    /// may hold while it allocates. Mirrors magnus's
    /// `DataTypeBuilder::free_immediately`, which CRuby reads in every
    /// collection; mruby's other collections drop every payload at once.
    pub const fn free_immediately(mut self) -> Self {
        self.raw.dfree = Some(Self::dfree_immediately);
        self
    }

    /// mruby's release hook for this type: drop the boxed `T` the
    /// data object owned. Registered in the `mrb_data_type` and invoked by
    /// the GC (a C frame) in the middle of a collection.
    unsafe extern "C" fn dfree(mrb: *mut sys::mrb_state, ptr: *mut core::ffi::c_void) {
        if needs_drop::<T>() && !ptr.is_null() && emergency_gc::is_collecting(mrb) {
            // SAFETY: a payload that needs dropping is a `Payload<T>`, which
            // nothing reaches once its data object is collected.
            unsafe {
                let deferred = ptr
                    .byte_add(offset_of!(Payload<T>, deferred))
                    .cast::<DeferredDrop>();
                emergency_gc::defer_drop(deferred, mrb, Self::free_deferred);
            }
            return;
        }
        // SAFETY: forwarded from mruby.
        unsafe { Self::dfree_immediately(mrb, ptr) };
    }

    /// `dfree` for a type declared `free_immediately`.
    unsafe extern "C" fn dfree_immediately(mrb: *mut sys::mrb_state, ptr: *mut core::ffi::c_void) {
        if ptr.is_null() {
            return;
        }
        // SAFETY: `ptr` came from `into_payload::<T>`, and the GC is now
        // releasing it.
        let free = || unsafe { Self::free(ptr.cast()) };
        if needs_drop::<T>() {
            // SAFETY: mruby passes the live state that owns the object.
            unsafe { Mrb::borrow_raw(&mrb) }.isolate_free(free);
        } else {
            free();
        }
    }

    /// Free the payload `deferred` sits in, once its interpreter is in use again.
    unsafe fn free_deferred(deferred: *mut DeferredDrop, mrb: &Mrb) {
        // SAFETY: `deferred` is the field `dfree` reached from the payload.
        let payload = unsafe { deferred.byte_sub(offset_of!(Payload<T>, deferred)) };
        // SAFETY: as above; a payload's `Drop` is deferred once.
        mrb.isolate_free(|| unsafe { Self::free(payload.cast()) });
    }

    /// Drop the boxed payload in a frame of its own. A raise leaving `T`'s
    /// `Drop` crosses the box still to be freed; MSVC's long-jump frees it on
    /// the way, and aborts doing so inside an `extern "C"` frame, which this
    /// would otherwise be inlined into.
    ///
    /// # Safety
    ///
    /// `payload` came from `into_payload` and is released once.
    #[inline(never)]
    unsafe fn free(payload: *mut T) {
        if needs_drop::<T>() {
            // SAFETY: forwarded from the caller; `into_payload` boxed it so.
            drop(unsafe { Box::from_raw(payload.cast::<Payload<T>>()) });
        } else {
            // SAFETY: as above.
            drop(unsafe { Box::from_raw(payload) });
        }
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

/// A payload that needs dropping, with the room to defer its `Drop` past its
/// data object. The room is part of the payload because it is used when no
/// memory is left. `value` comes first, so a pointer to one is a pointer
/// to the other.
#[repr(C)]
struct Payload<T> {
    value: T,
    deferred: MaybeUninit<DeferredDrop>,
}

/// Box `data` as the payload a `DataType<T>` frees. Any `Drop`
/// deferred before runs first, so none waits past the next payload made.
pub(crate) fn into_payload<T>(mrb: &Mrb, data: T) -> *mut core::ffi::c_void {
    if needs_drop::<T>() {
        emergency_gc::drop_deferred(mrb);
        Box::into_raw(Box::new(Payload {
            value: data,
            deferred: MaybeUninit::uninit(),
        }))
        .cast()
    } else {
        Box::into_raw(Box::new(data)).cast()
    }
}

impl Mrb {
    /// Run `free`, which runs a payload's `Drop`, so that it leaves the
    /// collection and any raise it interrupts as it found them. The object
    /// being freed is still in the heap, so a collection started here
    /// would free it again; and the hook has no error channel, so a
    /// panic or a raise ends here.
    fn isolate_free(&self, free: impl FnOnce()) {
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
            let _ = crate::sys::catch_unwind(std::panic::AssertUnwindSafe(free));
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
        fn assert_send_sync<T: Send + Sync>() {}
        assert_send_sync::<crate::DataType<*const ()>>();
    }
}
