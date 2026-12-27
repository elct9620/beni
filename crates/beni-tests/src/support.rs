//! What every test here needs before it can ask anything.

use beni::{FromValue, IntoValue, Mrb, RString, ReprValue, Value};

/// A fresh interpreter. Every test opens one, and a failure here is
/// the archive missing rather than the case failing, so the message
/// names that rather than the file name one toolchain gives it.
pub fn open_mrb() -> Mrb {
    Mrb::open().expect("Mrb::open failed — is an mruby archive linked?")
}

/// The exception the interpreter holds pending, or `nil` when none is.
/// A typed operation clears the slot before it returns, so a test reads
/// it to prove nothing leaked, or after a raw `beni::sys` call that
/// leaves its raise there. The slot keeps the exception alive until it
/// is cleared.
pub fn pending_exception(mrb: &Mrb) -> Value {
    // SAFETY: `mrb` is a live interpreter, and a non-null `exc` is the
    // exception object mruby left pending.
    let exc = unsafe { (*mrb.as_ptr()).exc };
    if exc.is_null() {
        beni::value::qnil().as_value()
    } else {
        // SAFETY: `exc` points at a live exception object (see above).
        unsafe {
            <Value as beni::sys::FromRawValue>::from_raw(beni::sys::mrb_obj_value(exc.cast()))
        }
    }
}

/// How many fresh dynamic symbols interning runs the interpreter's
/// symbol sweep: one past mruby 4.1's `MRB_SYMBOL_MAX`.
#[cfg(mruby_gte_4_1)]
pub const SWEEPING_INTERNS: usize = beni_sys::MRB_SYMBOL_MAX as usize + 1;

/// mruby 4.0 frees no symbol before the interpreter closes, so no
/// number of interns sweeps one.
#[cfg(mruby_lt_4_1)]
pub const SWEEPING_INTERNS: usize = 0;

/// Held by every test that sweeps symbols, so no two sweep at once.
/// mruby 4.1 guards its sweep with one process-wide flag
/// (`mrb_symbol_gc`, `vendor/mruby/src/symbol.c`): a sweep on one
/// thread makes another interpreter's sweep return without freeing,
/// and that interpreter's intern then raises "symbol table overflow".
pub fn sweep_lock() -> std::sync::MutexGuard<'static, ()> {
    static SWEEP: std::sync::Mutex<()> = std::sync::Mutex::new(());
    SWEEP
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Collect, then allocate enough to reuse every slot the collection
/// freed, so a value read after its object was reclaimed shows another's.
pub fn reuse_freed_slots(mrb: &Mrb) {
    mrb.gc_start();
    for _ in 0..50 {
        mrb.str_new(b"unrelated").unwrap();
    }
}

/// Whether two handles name the same object — identity through the
/// values they stand for, the comparison a consumer has for handles
/// that carry no raw pointer of their own.
pub fn same_object(mrb: &Mrb, a: impl IntoValue, b: impl IntoValue) -> bool {
    a.into_value(mrb).is_equal(mrb, b.into_value(mrb))
}

/// The Hashes the heap holds, live or not yet collected.
pub fn hashes_on_the_heap(mrb: &Mrb) -> usize {
    unsafe extern "C" fn count(
        _mrb: *mut beni::sys::mrb_state,
        obj: *mut beni::sys::RBasic,
        data: *mut core::ffi::c_void,
    ) -> core::ffi::c_int {
        // SAFETY: the iteration hands each heap object, boxed as the value it
        // is.
        let value = unsafe {
            <Value as beni::sys::FromRawValue>::from_raw(beni::sys::mrb_obj_value(obj.cast()))
        };
        if beni::RHash::from_value(value).is_some() {
            // SAFETY: `data` is the counter the caller passed.
            unsafe { *data.cast::<usize>() += 1 };
        }
        beni::sys::MRB_EACH_OBJ_OK as core::ffi::c_int
    }
    let mut hashes = 0usize;
    // SAFETY: `mrb` is alive; the callback reads each object and writes
    // only the counter, which outlives the iteration.
    unsafe {
        beni::sys::mrb_objspace_each_objects(
            mrb.as_ptr(),
            Some(count),
            (&mut hashes as *mut usize).cast(),
        )
    };
    hashes
}

/// A string's bytes as an owned `Vec<u8>`, the way a consumer without
/// the `bytes` feature reads them — through the `FromValue` conversion.
pub trait OwnedBytes {
    fn owned_bytes(self, mrb: &Mrb) -> Vec<u8>;
}

impl OwnedBytes for RString {
    fn owned_bytes(self, mrb: &Mrb) -> Vec<u8> {
        // SAFETY: the bytes are copied before any further mruby call.
        unsafe { self.as_slice(mrb) }.to_vec()
    }
}

/// Whether a value converts into the handle `T` — a downcast's result for
/// "what type is this?", read postfix in an assertion.
pub trait Is {
    fn is<T: FromValue>(self) -> bool;
}

impl Is for Value {
    fn is<T: FromValue>(self) -> bool {
        T::from_value(self).is_some()
    }
}
