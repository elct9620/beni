//! Symbol intern + lookup on `Mrb`.
//!
//! Inherent methods that turn a name's bytes into the `Id` it interns
//! to, or find the `Id` it already has.

use crate::{Error, Id, Mrb, Symbol};
use beni_sys as sys;

impl Mrb {
    /// `mrb_intern(mrb, name, len)` — intern a borrowed byte slice as an
    /// `Id`, creating it when absent. The general byte-taking intern:
    /// it interns the exact bytes the slice spans, so a name that embeds
    /// a NUL or is not NUL-terminated interns whole. mruby copies the
    /// bytes, so the borrow need not outlive the call (unlike
    /// `intern_static`). A name of `UINT16_MAX` bytes or more is too long
    /// to be a symbol and surfaces as `Err` carrying mruby's
    /// `ArgumentError`, as for every creating intern. From mruby
    /// 4.1 a new name is a dynamic symbol the symbol sweep frees once Ruby
    /// no longer references it, leaving the `Id` naming nothing; a name a
    /// Rust holder keeps belongs to `intern_static`.
    ///
    /// Takes bytes where magnus's `Ruby::intern` takes `&str`: CRuby keys
    /// a symbol on its bytes and encoding, so magnus fixes UTF-8, while
    /// mruby keys it on the bytes alone (`find_symbol`,
    /// `vendor/mruby/src/symbol.c`).
    #[inline]
    pub fn intern(&self, name: &[u8]) -> Result<Id, Error> {
        self.protect(|mrb| {
            // SAFETY: `mrb` is alive inside the protect frame; `name` is a
            // valid byte slice and its length is passed alongside, so the
            // borrow need not be NUL-safe.
            Symbol::from(Id::from_raw_unchecked(unsafe {
                sys::mrb_intern(
                    mrb.as_ptr(),
                    name.as_ptr() as *const core::ffi::c_char,
                    name.len(),
                )
            }))
        })
        .map(Id::from)
    }

    /// `mrb_intern_static(mrb, name, len)` — intern `name` as an `Id`
    /// without copying its bytes, the no-copy counterpart of `intern`.
    /// mruby keeps the borrowed pointer and never frees it, so the buffer
    /// must outlive the VM, and reads the byte after the name to find its
    /// NUL; a `'static` C string guarantees both. A `c"..."` literal is a
    /// `&'static CStr`, so this also serves mruby's `mrb_intern_lit`
    /// convenience. Too long a name surfaces as `Err`, as `Mrb::intern`
    /// describes.
    ///
    /// A byte slice carries no terminator, so it does not fit:
    ///
    /// ```compile_fail
    /// fn intern(mrb: &beni::Mrb) -> Result<beni::Id, beni::Error> {
    ///     mrb.intern_static(b"name")
    /// }
    /// ```
    #[inline]
    pub fn intern_static(&self, name: &'static core::ffi::CStr) -> Result<Id, Error> {
        self.protect(|mrb| {
            // SAFETY: `mrb` is alive inside the protect frame; `name` is
            // `'static` and NUL-terminated, so the borrowed buffer outlives
            // the VM as mruby's no-free intern requires and the byte past
            // the name it reads is the terminator.
            Symbol::from(Id::from_raw_unchecked(unsafe {
                sys::mrb_intern_static(mrb.as_ptr(), name.as_ptr(), name.count_bytes())
            }))
        })
        .map(Id::from)
    }

    /// `mrb_intern_check(mrb, name, len)` — the non-creating counterpart
    /// of the interns: `Some` id when `name`'s bytes are already
    /// interned, `None` when no such symbol exists. A presence test that
    /// dispatches nothing and never raises, leaving the symbol table
    /// untouched. mruby reserves id 0 for "not interned", so a zero result
    /// maps to `None`. This is the byte-taking primitive mruby's
    /// `mrb_intern_check_cstr` (NUL-terminated) and `mrb_intern_check_str`
    /// (an mruby String value) both forward to. Takes bytes where magnus
    /// takes `&str`, for the reason `Mrb::intern` gives.
    #[inline]
    pub fn check_id(&self, name: &[u8]) -> Option<Id> {
        // mruby raises for a name of `UINT16_MAX` bytes or more
        // (`sym_validate_len`) and so never interns one.
        if name.len() >= u16::MAX as usize {
            return None;
        }
        // SAFETY: `self` is alive; `name` is a valid byte slice and its
        // length is passed alongside, so the borrow need not be NUL-safe.
        let sym = unsafe {
            sys::mrb_intern_check(
                self.as_ptr(),
                name.as_ptr() as *const core::ffi::c_char,
                name.len(),
            )
        };
        (sym != 0).then(|| Id::from_raw_unchecked(sym))
    }

    /// `Mrb::check_id` answered as the `Symbol` value boxing the id, as
    /// mruby's `mrb_check_intern` boxes `mrb_intern_check`'s: `Some` when
    /// `name`'s bytes are already interned, `None` otherwise. Like
    /// `check_id`, it never creates a symbol, dispatches nothing, and
    /// never raises. Takes bytes where magnus takes `&str`, for the reason
    /// `Mrb::intern` gives.
    #[inline]
    pub fn check_symbol(&self, name: &[u8]) -> Option<Symbol> {
        self.check_id(name).map(Symbol::from)
    }
}
