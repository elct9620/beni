//! String / Array / Hash / Range factories on `Mrb`.
//!
//! `str_new` / `str_from_c_str` construct mruby Strings from Rust byte
//! slices or a NUL-terminated `&CStr`; `str_new_static` aliases a
//! `'static` buffer without copying. `ary_new` / `hash_new` return
//! typed `RArray` / `RHash` newtypes, and `range_new` returns a typed
//! `Range` — per-collection operations (`push`, `aset`, `aref`, `keys`,
//! the range bound reads) live on the value newtype rather than on
//! `Mrb` so the call shape mirrors Ruby (`arr.push(x)`, not
//! `mrb.ary_push(arr, x)`).
//!
//! mruby bounds a string's and an array's length by build settings
//! CRuby lacks: `MRB_STR_LENGTH_MAX`, 1 MiB by default where mruby
//! builds for neither Linux, Apple, nor the BSDs, and
//! `MRB_ARY_LENGTH_MAX`, 131072 elements by default everywhere
//! (`str_check_length`, `vendor/mruby/src/string.c`;
//! `ary_check_too_big`, `vendor/mruby/src/array.c`). Every factory whose
//! length or capacity the caller sets therefore returns a `Result`
//! where magnus's cannot fail, its `Err` carrying the `ArgumentError`
//! mruby raises past the limit.

use crate::{
    sys::AsRawValue, Error, Mrb, RArray, RHash, RString, Range, ReprValue, TryIntoValue, Value,
};
use beni_sys as sys;

impl Mrb {
    /// `mrb_str_new(mrb, p, len)` — construct an mruby `String` from
    /// `bytes`. The buffer is copied into the mruby heap; the slice
    /// only has to live for the duration of the call. A slice past the
    /// archive's string length limit returns an `Err` carrying mruby's
    /// `ArgumentError`.
    ///
    /// Takes bytes where magnus's `Ruby::str_new` takes `&str`: CRuby fixes
    /// a string's encoding when it is made, so magnus makes UTF-8 from
    /// `&str` and binary from bytes, while mruby's embedder API makes
    /// every string in the build's default encoding and offers no other
    /// (`mrb_str_new`, `vendor/mruby/src/string.c`), so one byte-taking
    /// constructor covers both.
    #[inline]
    pub fn str_new(&self, bytes: &[u8]) -> Result<RString, Error> {
        let len = crate::value::saturating_len(bytes.len());
        self.protect(|mrb| {
            // SAFETY: `mrb` is alive inside the protect frame; `bytes`
            // outlives the synchronous call. `mrb_str_new` raises past the
            // length limit, caught by `protect`, and otherwise returns a
            // String-tagged value, so the unchecked wrap is sound.
            unsafe {
                RString::from_value_unchecked(Value::from_raw_unchecked(sys::mrb_str_new(
                    mrb.as_ptr(),
                    bytes.as_ptr() as *const core::ffi::c_char,
                    len,
                )))
            }
        })
    }

    /// `mrb_str_new_cstr(mrb, s)` — construct an mruby `String` from a
    /// NUL-terminated C string. The `&CStr` borrow guarantees the terminator.
    /// A string past the archive's length limit returns an `Err`, as
    /// `str_new`'s does. Mirrors magnus's `Ruby::str_from_c_str`.
    #[inline]
    pub fn str_from_c_str(&self, s: &core::ffi::CStr) -> Result<RString, Error> {
        self.protect(|mrb| {
            // SAFETY: `mrb` is alive inside the protect frame; `s.as_ptr()`
            // is NUL-terminated by the `&CStr` contract. `mrb_str_new_cstr`
            // raises past the length limit, caught by `protect`, and
            // otherwise returns a String-tagged value.
            unsafe {
                RString::from_value_unchecked(Value::from_raw_unchecked(sys::mrb_str_new_cstr(
                    mrb.as_ptr(),
                    s.as_ptr(),
                )))
            }
        })
    }

    /// `mrb_str_new_capa(mrb, capa)` — construct an empty mruby `String`
    /// with `capa` bytes of buffer reserved up front, sparing the
    /// reallocs a run of `cat` onto a fresh string would otherwise
    /// trigger (Ruby's `String.new(capacity:)`). The string starts empty;
    /// `capa` is a hint, not content. A capacity past the archive's
    /// string length limit returns an `Err`. Mirrors magnus's
    /// `Ruby::str_buf_new`.
    #[inline]
    pub fn str_buf_new(&self, capa: usize) -> Result<RString, Error> {
        let capa = crate::value::saturating_len(capa);
        self.protect(|mrb| {
            // SAFETY: `mrb` is alive inside the protect frame;
            // `mrb_str_new_capa` raises past the length limit, caught by
            // `protect`, and otherwise returns a String-tagged value.
            unsafe {
                RString::from_value_unchecked(Value::from_raw_unchecked(sys::mrb_str_new_capa(
                    mrb.as_ptr(),
                    capa,
                )))
            }
        })
    }

    /// `mrb_str_new_static(mrb, p, len)` — construct an mruby `String`
    /// that aliases `bytes` without copying them, the no-copy counterpart
    /// of `str_new`. The `'static` bound is what makes this safe: mruby
    /// never frees the borrowed buffer, so it must outlive the VM, which a
    /// `'static` slice guarantees. The string is copy-on-write — an
    /// in-place append or resize reallocates first, leaving the borrowed
    /// bytes untouched. A `b"..."` literal is a `&'static [u8]`, so this
    /// also serves mruby's `mrb_str_new_lit` convenience. mruby checks no
    /// length for a string it does not copy, so this never fails.
    #[inline]
    pub fn str_new_static(&self, bytes: &'static [u8]) -> RString {
        let len = crate::value::saturating_len(bytes.len());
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
    /// a run of `push` onto a fresh array would otherwise trigger. A
    /// capacity past the archive's array length limit returns an `Err`
    /// carrying mruby's `ArgumentError`. Mirrors magnus's
    /// `Ruby::ary_new_capa`.
    #[inline]
    pub fn ary_new_capa(&self, capa: usize) -> Result<RArray, Error> {
        let capa = crate::value::saturating_len(capa);
        self.protect(|mrb| {
            // SAFETY: `mrb` is alive inside the protect frame;
            // `mrb_ary_new_capa` raises past the length limit, caught by
            // `protect`, and otherwise returns an Array-tagged value.
            unsafe {
                RArray::from_value_unchecked(Value::from_raw_unchecked(sys::mrb_ary_new_capa(
                    mrb.as_ptr(),
                    capa,
                )))
            }
        })
    }

    /// An empty Array that no Ruby program reaches: it carries no class,
    /// so `ObjectSpace.each_object` passes over it, as mruby hides its own
    /// root table (`mrb_gc_register`, `vendor/mruby/src/gc.c`). Never
    /// handed to a caller.
    pub(crate) fn ary_hidden_new(&self) -> RArray {
        Self::hide(self.ary_new())
    }

    /// As `ary_hidden_new`, with room for `capa` elements, or the `Err`
    /// `ary_new_capa` returns past the length limit.
    pub(crate) fn ary_hidden_new_capa(&self, capa: usize) -> Result<RArray, Error> {
        self.ary_new_capa(capa).map(Self::hide)
    }

    fn hide(ary: RArray) -> RArray {
        // SAFETY: `ary` is a live Array, and every Array operation the
        // crate runs on a hidden one reads no class.
        unsafe { (*sys::mrb_obj_ptr_func(ary.as_raw())).c = core::ptr::null_mut() };
        ary
    }

    /// Construct an mruby `Array` holding `values`, in order, or the `Err`
    /// `ary_new_capa` returns past the length limit. Mirrors magnus's
    /// `Ruby::ary_new_from_values`.
    #[inline]
    pub fn ary_new_from_values<T: ReprValue>(&self, values: &[T]) -> Result<RArray, Error> {
        let ary = self.ary_new_capa(values.len())?;
        for v in values {
            // SAFETY: `self` is alive and `ary` is the unfrozen Array just
            // built with room for every value, a length the limit already
            // admitted; the push raises nothing but the out-of-memory error
            // every allocation may.
            unsafe { sys::mrb_ary_push(self.as_ptr(), ary.as_raw(), v.as_value().as_raw()) };
        }
        Ok(ary)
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
    /// a run of `set` onto a fresh hash would otherwise trigger. A
    /// capacity past what mruby's table holds returns an `Err` carrying
    /// the `ArgumentError` "hash too big" (`mrb_hash_new_capa`,
    /// `vendor/mruby/src/hash.c`). Mirrors magnus's `Ruby::hash_new_capa`.
    #[inline]
    pub fn hash_new_capa(&self, capa: usize) -> Result<RHash, Error> {
        // mruby sizes the entry table as `sizeof(hash_entry) * capa` in a
        // `size_t` (`ea_resize`, `vendor/mruby/src/hash.c`): on a 32-bit
        // target a capacity it accepts can wrap that product, leaving a
        // table smaller than the capacity it records. Such a capacity gets
        // the error mruby raises for one its table cannot hold.
        if capa
            .checked_mul(core::mem::size_of::<[sys::mrb_value; 2]>())
            .is_none()
        {
            return Err(crate::try_convert::argument_error(self, "hash too big"));
        }
        let capa = crate::value::saturating_len(capa);
        self.protect(|mrb| {
            // SAFETY: `mrb` is alive inside the protect frame;
            // `mrb_hash_new_capa` raises past its capacity bound, caught by
            // `protect`, and otherwise returns a Hash-tagged value.
            unsafe {
                RHash::from_value_unchecked(Value::from_raw_unchecked(sys::mrb_hash_new_capa(
                    mrb.as_ptr(),
                    capa,
                )))
            }
        })
    }

    /// `mrb_assoc_new(mrb, car, cdr)` — construct the two-element mruby
    /// `Array` `[car, cdr]`. The allocation copies the two values into a
    /// fresh array and never raises; only converting `car` or `cdr` may
    /// fail, returning that conversion's `Err`.
    #[inline]
    pub fn assoc_new<T: TryIntoValue, U: TryIntoValue>(
        &self,
        car: T,
        cdr: U,
    ) -> Result<RArray, Error> {
        let car = car.try_into_value(self)?;
        let cdr = cdr.try_into_value(self)?;
        // SAFETY: `self` is alive; `car` and `cdr` share the VM by the
        // interpreter pairing. `mrb_assoc_new` always returns an
        // Array-tagged value, so the unchecked wrap is sound.
        Ok(unsafe {
            RArray::from_value_unchecked(Value::from_raw_unchecked(sys::mrb_assoc_new(
                self.as_ptr(),
                car.as_raw(),
                cdr.as_raw(),
            )))
        })
    }

    /// `mrb_range_new(mrb, begin, end, exclusive)` — construct an mruby
    /// `Range` from a begin value, an end value, and an exclusive-end flag,
    /// Ruby's `Range.new(begin, end, exclusive)`. mruby compares the two
    /// bounds and raises `ArgumentError` ("bad value for range") when they
    /// cannot be compared; the call runs under exception protection, so that
    /// raise is returned as `Err` rather than long-jumping. `nil` bounds and
    /// a numeric pair always succeed. Mirrors magnus's `Ruby::range_new`.
    #[inline]
    pub fn range_new<T: TryIntoValue, U: TryIntoValue>(
        &self,
        begin: T,
        end: U,
        exclusive: bool,
    ) -> Result<Range, Error> {
        let begin = begin.try_into_value(self)?;
        let end = end.try_into_value(self)?;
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
