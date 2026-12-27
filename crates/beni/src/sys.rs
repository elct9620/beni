//! Raw FFI escape hatch: every binding `beni-sys` carries, and the
//! helpers for code working at that layer — magnus's `rb_sys` module.
//!
//! Reach for `beni::sys::mrb_*` when the typed surface does not cover a
//! needed symbol; zeroing such a use is never the goal.

pub use beni_sys::*;

use crate::{Error, Mrb, Value};

/// Run `body` inside mruby's protected frame (`mrb_protect_error`),
/// returning its value, or `Err(Error::Exception)` carrying an exception
/// a raw binding raised inside it, the pending exception cleared.
///
/// Wrap a raw `mrb_*` call that can raise; typed operations already hand
/// their raise back as an `Err`. A raise leaves the body without returning
/// through it, and whether its destructors run on the way is not
/// guaranteed. The code making the raw call keeps nothing that could need
/// dropping alive in the body when it raises. There is no panic boundary:
/// a panic in `body` aborts the process.
pub fn protect<F>(mrb: &Mrb, body: F) -> Result<Value, Error>
where
    F: FnOnce(&Mrb) -> Value,
{
    mrb.protect(body)
}

/// Run `func`, returning its value, or `Err(Error::Panic)` carrying the
/// message of a panic inside it — magnus's `rb_sys::catch_unwind`.
///
/// Wrap the body of a Rust closure handed to a raw binding as a C
/// callback, so its panic stops here instead of unwinding into mruby's
/// frames.
pub fn catch_unwind<F, T>(func: F) -> Result<T, Error>
where
    F: FnOnce() -> T + std::panic::UnwindSafe,
{
    std::panic::catch_unwind(func)
        .map_err(|payload| Error::Panic(crate::error::panic_message(payload)))
}

/// As `catch_unwind`, for a `func` that can fail itself: its `Err` and a
/// panic come back alike. Unwind safety is asserted, for each caller reads
/// nothing `func` may have left half-changed once it returns an `Err`.
pub(crate) fn catch_unwind_result<F, T>(func: F) -> Result<T, Error>
where
    F: FnOnce() -> Result<T, Error>,
{
    catch_unwind(std::panic::AssertUnwindSafe(func)).and_then(|res| res)
}

/// Read the raw `mrb_value` out of any typed handle — magnus's
/// `rb_sys::AsRawValue`, over every `ReprValue`.
pub trait AsRawValue: Copy {
    /// The raw value this handle stands for.
    fn as_raw(self) -> mrb_value;
}

impl<T: crate::ReprValue> AsRawValue for T {
    #[inline]
    fn as_raw(self) -> mrb_value {
        self.as_value().0
    }
}

/// Cross a raw `mrb_value` back into its typed form — magnus's
/// `rb_sys::FromRawValue`.
pub trait FromRawValue {
    /// Wrap `value` as the typed form it carries.
    ///
    /// # Safety
    ///
    /// `value` must be one the interpreter it is used against produced.
    /// The typed surface trusts what it is handed rather than re-testing
    /// it, so a value from anywhere else reaches operations that read it
    /// as the thing its tag claims.
    unsafe fn from_raw(value: mrb_value) -> Self;
}

impl FromRawValue for Value {
    #[inline]
    unsafe fn from_raw(value: mrb_value) -> Self {
        // The wrap itself cannot fail; what the caller established is
        // the value's provenance, which nothing here re-tests.
        Value::from_raw_unchecked(value)
    }
}

/// Read the raw interned id out of an `Id` — magnus's `rb_sys::AsRawId`.
pub trait AsRawId: Copy {
    /// The raw id this `Id` carries.
    fn as_raw(self) -> mrb_sym;
}

impl AsRawId for crate::Id {
    #[inline]
    fn as_raw(self) -> mrb_sym {
        self.to_raw()
    }
}

/// Cross a raw interned id back into its typed `Id` — magnus's
/// `rb_sys::FromRawId`.
pub trait FromRawId {
    /// Wrap `id` as the typed `Id`.
    ///
    /// # Safety
    ///
    /// `id` must be one the interpreter the `Id` is used against
    /// interned. An id naming no symbol reifies its name as a value
    /// carrying no String, which the typed surface hands back as one.
    unsafe fn from_raw(id: mrb_sym) -> Self;
}

impl FromRawId for crate::Id {
    #[inline]
    unsafe fn from_raw(id: mrb_sym) -> Self {
        // As `FromRawValue`: the wrap cannot fail, and the id's
        // provenance is the caller's.
        crate::Id::from_raw_unchecked(id)
    }
}

/// Copy a C string mruby returned into an owned `String`, reading a byte
/// sequence that is not UTF-8 as U+FFFD; `None` for NULL. The copy is
/// made at once, so nothing borrows a buffer mruby may reuse or collect.
///
/// # Safety
///
/// `ptr` is NULL or a NUL-terminated string valid for this call.
pub(crate) unsafe fn c_str_to_string_lossy(ptr: *const core::ffi::c_char) -> Option<String> {
    // SAFETY: non-NULL, so valid and NUL-terminated by the caller.
    (!ptr.is_null()).then(|| {
        unsafe { core::ffi::CStr::from_ptr(ptr) }
            .to_string_lossy()
            .into_owned()
    })
}

/// The name bytes `id` spells, its length read alongside so an embedded
/// NUL stays in; `None` for an id the interpreter holds no name for. A
/// short name unpacks into a scratch buffer the next name read
/// overwrites (`mrb_sym_name_len`, `vendor/mruby/src/symbol.c`).
///
/// # Safety
///
/// `mrb` is live and interned `id`, and no other name read runs while
/// the bytes are borrowed.
pub(crate) unsafe fn sym_name_bytes<'a>(mrb: *mut mrb_state, id: mrb_sym) -> Option<&'a [u8]> {
    let mut len = 0;
    // SAFETY: forwarded from the caller; `&mut len` is a valid out-pointer.
    let ptr = unsafe { mrb_sym_name_len(mrb, id, &mut len) };
    // SAFETY: a non-NULL name spans the `len` bytes mruby reports, until
    // the next name read by the caller's guarantee.
    (!ptr.is_null()).then(|| unsafe { core::slice::from_raw_parts(ptr.cast::<u8>(), len as usize) })
}
