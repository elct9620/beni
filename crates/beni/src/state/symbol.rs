//! Symbol intern + lookup on `Mrb`.
//!
//! Inherent methods that turn a name — a NUL-terminated `&CStr`, a
//! borrowed byte slice, or an `mrb_value` String — into the `Id` it
//! interns to.

use crate::{sys::AsRawValue, Error, Id, Mrb, Symbol, Value};
use beni_sys as sys;

impl Mrb {
    /// `mrb_intern_cstr(mrb, s)` — intern a NUL-terminated C string
    /// as an `Id`. A name of `UINT16_MAX` bytes or more is too long
    /// to be a symbol and surfaces as `Err` carrying mruby's
    /// `ArgumentError`, as for every creating intern.
    #[inline]
    pub fn intern_cstr(&self, s: &core::ffi::CStr) -> Result<Id, Error> {
        self.protect(|mrb| {
            // SAFETY: `mrb` is alive inside the protect frame;
            // `s.as_ptr()` is NUL-terminated by the `&CStr` contract.
            Symbol::from(Id::from_raw_unchecked(unsafe {
                sys::mrb_intern_cstr(mrb.as_ptr(), s.as_ptr())
            }))
        })
        .map(Id::from)
    }

    /// `mrb_intern_str(mrb, str)` — intern the bytes of an mruby
    /// String value as an `Id`. Use this when the name arrives as
    /// arbitrary bytes that may not be NUL-safe; otherwise prefer
    /// `Mrb::intern_cstr`. Too long a name surfaces as `Err`, as
    /// `Mrb::intern_cstr` describes.
    #[inline]
    pub fn intern_str(&self, s: Value) -> Result<Id, Error> {
        self.protect(|mrb| {
            // SAFETY: `mrb` is alive inside the protect frame; `s`
            // originates from the same VM.
            Symbol::from(Id::from_raw_unchecked(unsafe {
                sys::mrb_intern_str(mrb.as_ptr(), s.as_raw())
            }))
        })
        .map(Id::from)
    }

    /// `mrb_intern(mrb, name, len)` — intern a borrowed byte slice as an
    /// `Id`, creating it when absent. The general byte-taking intern:
    /// it interns the exact bytes the slice spans, so a name that embeds
    /// a NUL or is not NUL-terminated interns whole where `intern_cstr`
    /// would stop at the first NUL. mruby copies the bytes, so the borrow
    /// need not outlive the call (unlike `intern_static`). Too long a
    /// name surfaces as `Err`, as `Mrb::intern_cstr` describes. From mruby
    /// 4.1 a new name is a dynamic symbol the symbol sweep frees once Ruby
    /// no longer references it, leaving the `Id` naming nothing; a name a
    /// Rust holder keeps belongs to `intern_static`.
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
    /// without copying its bytes, the no-copy counterpart of `intern_cstr`
    /// / `intern_str`. mruby keeps the borrowed pointer and never frees it,
    /// so the buffer must outlive the VM; the `'static` bound is what makes
    /// this safe. A `b"..."` literal is a `&'static [u8]`, so this also
    /// serves mruby's `mrb_intern_lit` convenience. Too long a name
    /// surfaces as `Err`, as `Mrb::intern_cstr` describes.
    #[inline]
    pub fn intern_static(&self, name: &'static [u8]) -> Result<Id, Error> {
        self.protect(|mrb| {
            // SAFETY: `mrb` is alive inside the protect frame; `name` is
            // `'static`, so the borrowed buffer outlives the VM as mruby's
            // no-free intern requires.
            Symbol::from(Id::from_raw_unchecked(unsafe {
                sys::mrb_intern_static(
                    mrb.as_ptr(),
                    name.as_ptr() as *const core::ffi::c_char,
                    name.len(),
                )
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
    /// (an mruby String value) both forward to.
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
    /// never raises.
    #[inline]
    pub fn check_symbol(&self, name: &[u8]) -> Option<Symbol> {
        self.check_id(name).map(Symbol::from)
    }
}
