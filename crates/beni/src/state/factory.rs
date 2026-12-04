//! String / Array / Hash / Range factories on `Mrb`.
//!
//! `str_new` / `str_from_c_str` construct mruby Strings from Rust byte
//! slices or a NUL-terminated `&CStr`; `str_new_static` aliases a
//! `'static` buffer without copying. `ary_new` / `hash_new` return
//! typed `RArray` / `RHash` newtypes, and `range_new` returns a typed
//! `Range` — per-collection operations (`push`, `aset`, `aref`, `keys`,
//! the range bound reads) live on the value newtype rather than on
//! `Mrb` so the call shape mirrors Ruby (`arr.push(x)`, not
//! `mrb.ary_push(arr, x)`). `range_new` is the one factory that can
//! raise — comparing incomparable bounds — so it returns a `Result`.

use crate::{
    sys::AsRawValue, Error, IntoValue, Mrb, RArray, RHash, RString, Range, ReprValue, Value,
};
use beni_sys as sys;

impl Mrb {
    /// `mrb_str_new(mrb, p, len)` — construct an mruby `String` from
    /// `bytes`. The buffer is copied into the mruby heap; the slice
    /// only has to live for the duration of the call.
    ///
    /// `bytes.len()` saturates to `sys::mrb_int::MAX` (the archive's
    /// configured integer width). Real callers stay far below that.
    ///
    /// Takes bytes where magnus's `Ruby::str_new` takes `&str`: CRuby fixes
    /// a string's encoding when it is made, so magnus makes UTF-8 from
    /// `&str` and binary from bytes, while mruby's embedder API makes
    /// every string in the build's default encoding and offers no other
    /// (`mrb_str_new`, `vendor/mruby/src/string.c`), so one byte-taking
    /// constructor covers both.
    #[inline]
    pub fn str_new(&self, bytes: &[u8]) -> RString {
        let len = crate::value::narrow_len(bytes.len());
        // SAFETY: `self` is alive by the `&self` borrow; `bytes`
        // outlives the synchronous call. `mrb_str_new` always returns
        // a String-tagged value, so the unchecked wrap is sound.
        unsafe {
            RString::from_value_unchecked(Value::from_raw_unchecked(sys::mrb_str_new(
                self.as_ptr(),
                bytes.as_ptr() as *const core::ffi::c_char,
                len,
            )))
        }
    }

    /// `mrb_str_new_cstr(mrb, s)` — construct an mruby `String` from
    /// a NUL-terminated C string. The `&CStr` borrow guarantees the
    /// terminator. Mirrors magnus's `Ruby::str_from_c_str`.
    #[inline]
    pub fn str_from_c_str(&self, s: &core::ffi::CStr) -> RString {
        // SAFETY: `self` is alive; `s.as_ptr()` is NUL-terminated by
        // the `&CStr` contract. `mrb_str_new_cstr` always returns a
        // String-tagged value, so the unchecked wrap is sound.
        unsafe {
            RString::from_value_unchecked(Value::from_raw_unchecked(sys::mrb_str_new_cstr(
                self.as_ptr(),
                s.as_ptr(),
            )))
        }
    }

    /// `mrb_str_new_capa(mrb, capa)` — construct an empty mruby `String`
    /// with `capa` bytes of buffer reserved up front, sparing the
    /// reallocs a run of `cat` onto a fresh string would otherwise
    /// trigger (Ruby's `String.new(capacity:)`). The string starts empty;
    /// `capa` is a hint, not content. `capa` saturates to the archive's
    /// `mrb_int` width, as `ary_new_capa` does. Mirrors magnus's
    /// `Ruby::str_buf_new`.
    #[inline]
    pub fn str_buf_new(&self, capa: usize) -> RString {
        let capa = crate::value::narrow_len(capa);
        // SAFETY: `self` is alive; `mrb_str_new_capa` always returns
        // a String-tagged value, so the unchecked wrap is sound.
        unsafe {
            RString::from_value_unchecked(Value::from_raw_unchecked(sys::mrb_str_new_capa(
                self.as_ptr(),
                capa,
            )))
        }
    }

    /// `mrb_str_new_static(mrb, p, len)` — construct an mruby `String`
    /// that aliases `bytes` without copying them, the no-copy counterpart
    /// of `str_new`. The `'static` bound is what makes this safe: mruby
    /// never frees the borrowed buffer, so it must outlive the VM, which a
    /// `'static` slice guarantees. The string is copy-on-write — an
    /// in-place append or resize reallocates first, leaving the borrowed
    /// bytes untouched. A `b"..."` literal is a `&'static [u8]`, so this
    /// also serves mruby's `mrb_str_new_lit` convenience.
    ///
    /// `bytes.len()` saturates to `sys::mrb_int::MAX` (the archive's
    /// configured integer width). Real callers stay far below that.
    #[inline]
    pub fn str_new_static(&self, bytes: &'static [u8]) -> RString {
        let len = crate::value::narrow_len(bytes.len());
        // SAFETY: `self` is alive by the `&self` borrow; `bytes` is
        // `'static`, so the aliased buffer outlives the VM as mruby's
        // NOFREE contract requires. `mrb_str_new_static` always returns
        // a String-tagged value, so the unchecked wrap is sound.
        unsafe {
            RString::from_value_unchecked(Value::from_raw_unchecked(sys::mrb_str_new_static(
                self.as_ptr(),
                bytes.as_ptr() as *const core::ffi::c_char,
                len,
            )))
        }
    }

    /// `mrb_ary_new(mrb)` — construct a fresh empty mruby `Array` as
    /// a typed `RArray`. Element operations (`push`, `entry`) live
    /// on the returned newtype.
    #[inline]
    pub fn ary_new(&self) -> RArray {
        // SAFETY: `self` is alive; `mrb_ary_new` always returns an
        // Array-tagged value, so the unchecked wrap is sound.
        unsafe {
            RArray::from_value_unchecked(Value::from_raw_unchecked(sys::mrb_ary_new(self.as_ptr())))
        }
    }

    /// `mrb_ary_new_capa(mrb, capa)` — construct an empty mruby `Array`
    /// with room preallocated for `capa` elements, sparing the reallocs
    /// a run of `push` onto a fresh array would otherwise trigger.
    /// `capa` saturates to the archive's `mrb_int` width.
    #[inline]
    pub fn ary_new_capa(&self, capa: usize) -> RArray {
        let capa = crate::value::narrow_len(capa);
        // SAFETY: `self` is alive; `mrb_ary_new_capa` always returns
        // an Array-tagged value, so the unchecked wrap is sound.
        unsafe {
            RArray::from_value_unchecked(Value::from_raw_unchecked(sys::mrb_ary_new_capa(
                self.as_ptr(),
                capa,
            )))
        }
    }

    /// An empty Array with room for `capa` elements that no Ruby program
    /// reaches: it carries no class, so `ObjectSpace.each_object` passes
    /// over it, as mruby hides its own root table (`src/gc.c`,
    /// `mrb_gc_register`). Never handed to a caller.
    pub(crate) fn hidden_ary_new_capa(&self, capa: usize) -> RArray {
        let ary = self.ary_new_capa(capa);
        // SAFETY: `ary` is a live Array, and every Array operation the
        // crate runs on a hidden one reads no class.
        unsafe { (*sys::mrb_obj_ptr_func(ary.as_raw())).c = core::ptr::null_mut() };
        ary
    }

    /// Construct an mruby `Array` holding `values`, in order. Mirrors
    /// magnus's `Ruby::ary_new_from_values`.
    #[inline]
    pub fn ary_new_from_values<T: ReprValue>(&self, values: &[T]) -> RArray {
        let ary = self.ary_new_capa(values.len());
        for v in values {
            // SAFETY: `self` is alive and `ary` is the unfrozen Array just
            // built, its capacity reserved; the push raises nothing but the
            // out-of-memory error every allocation may.
            unsafe { sys::mrb_ary_push(self.as_ptr(), ary.as_raw(), v.as_value().as_raw()) };
        }
        ary
    }

    /// `mrb_hash_new(mrb)` — construct a fresh empty mruby `Hash` as
    /// a typed `RHash`. Element operations (`aset`, `aref`, `keys`)
    /// live on the returned newtype.
    #[inline]
    pub fn hash_new(&self) -> RHash {
        // SAFETY: `self` is alive; `mrb_hash_new` always returns a
        // Hash-tagged value, so the unchecked wrap is sound.
        unsafe {
            RHash::from_value_unchecked(Value::from_raw_unchecked(sys::mrb_hash_new(self.as_ptr())))
        }
    }

    /// `mrb_hash_new_capa(mrb, capa)` — construct an empty mruby `Hash`
    /// with room preallocated for `capa` entries, sparing the reallocs
    /// a run of `set` onto a fresh hash would otherwise trigger. `capa`
    /// saturates to the archive's `mrb_int` width.
    #[inline]
    pub fn hash_new_capa(&self, capa: usize) -> RHash {
        let capa = crate::value::narrow_len(capa);
        // SAFETY: `self` is alive; `mrb_hash_new_capa` always returns
        // a Hash-tagged value, so the unchecked wrap is sound.
        unsafe {
            RHash::from_value_unchecked(Value::from_raw_unchecked(sys::mrb_hash_new_capa(
                self.as_ptr(),
                capa,
            )))
        }
    }

    /// `mrb_assoc_new(mrb, car, cdr)` — construct the two-element mruby
    /// `Array` `[car, cdr]`. A pure allocation that copies the two values
    /// into a fresh array, so it never raises.
    #[inline]
    pub fn assoc_new<T: IntoValue, U: IntoValue>(&self, car: T, cdr: U) -> RArray {
        let car = car.into_value(self);
        let cdr = cdr.into_value(self);
        // SAFETY: `self` is alive; `car` and `cdr` share the VM by the
        // interpreter pairing. `mrb_assoc_new` always returns an
        // Array-tagged value, so the unchecked wrap is sound.
        unsafe {
            RArray::from_value_unchecked(Value::from_raw_unchecked(sys::mrb_assoc_new(
                self.as_ptr(),
                car.as_raw(),
                cdr.as_raw(),
            )))
        }
    }

    /// `mrb_range_new(mrb, begin, end, exclusive)` — construct an mruby
    /// `Range` from a begin value, an end value, and an exclusive-end
    /// flag, Ruby's `Range.new(begin, end, exclusive)`. mruby compares
    /// the two bounds and raises `ArgumentError` ("bad value for range")
    /// when they cannot be compared; the call runs under exception protection,
    /// so that surfaces as `Err` rather than long-jumping. `nil` bounds
    /// and a numeric pair always succeed. Mirrors magnus's
    /// `Ruby::range_new`.
    #[inline]
    pub fn range_new<T: IntoValue, U: IntoValue>(
        &self,
        begin: T,
        end: U,
        exclusive: bool,
    ) -> Result<Range, Error> {
        let begin = begin.into_value(self);
        let end = end.into_value(self);
        self.protect(|mrb| {
            // SAFETY: `mrb` is alive inside the protect frame; `begin`
            // and `end` share the VM by the interpreter pairing.
            // `mrb_range_new` compares the bounds and raises
            // `ArgumentError` on an incomparable pair — caught by
            // `protect` into `Err`.
            let v = Value::from_raw_unchecked(unsafe {
                sys::mrb_range_new(mrb.as_ptr(), begin.as_raw(), end.as_raw(), exclusive)
            });
            // SAFETY: `mrb_range_new` returns an initialized Range when it
            // does not raise.
            unsafe { Range::from_value_unchecked(v) }
        })
    }
}
