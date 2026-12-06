//! Typed `RString` newtype around a String-tagged `Value`.
//!
//! `RString` is `#[repr(transparent)]` over `Value` (which is itself
//! `#[repr(transparent)]` over `mrb_value`). The two share their
//! in-memory layout — `RString` is exactly an `mrb_value` known to
//! carry an mruby `String`. The String tag the newtype guarantees is
//! what lets `cat` and the owned reads be safe and frees `as_slice` of the
//! tag obligation `Value` could not discharge.
//!
//! Mirrors magnus's `src/r_string.rs`: string factories live on `Mrb`
//! (`str_new`, `str_from_c_str`), per-string ops (`cat`, `as_slice`,
//! `to_string`, and `to_bytes` with the `bytes` feature) live here.

use crate::{sys::AsRawValue, value::private::ReprValue as _, Error, Mrb, ReprValue, Value};
use beni_sys as sys;

/// Typed handle on an mruby `String`. `#[repr(transparent)]` over
/// `Value` so the C ABI is preserved.
///
/// Construct via `Mrb::str_new` / `Mrb::str_from_c_str` (fresh string),
/// the checked `FromValue` downcast (`RString::from_value`,
/// tag-discriminated), or `RString::from_value_unchecked` (assert that
/// a `Value` you already hold is String-tagged). Round-trip back to a
/// generic `Value` via `ReprValue::as_value` for APIs that take any
/// value.
#[repr(transparent)]
#[derive(Copy, Clone)]
pub struct RString(pub(crate) Value);

impl RString {
    /// Wrap a `Value` that the caller has already determined to be
    /// String-tagged (e.g. via a `classname` check or because it came
    /// straight from `mrb_str_new`).
    ///
    /// # Safety
    ///
    /// `v` must be String-tagged. Operating on a non-String value
    /// through this newtype is undefined per mruby's macro contract
    /// (the underlying `mrb_str_*` calls assume String layout).
    #[inline]
    pub unsafe fn from_value_unchecked(v: Value) -> Self {
        Self(v)
    }

    /// `mrb_str_cat(mrb, self, p, len)` — append `bytes` to this string
    /// in place, the way Ruby's `String#<<` extends its receiver. The
    /// backing buffer may reallocate, but `self` keeps naming the same
    /// `RString`, so it stays usable after the call. An append
    /// `mrb_str_cat` refuses raises: `FrozenError` for a frozen string,
    /// `ArgumentError` for a length mruby's integer cannot hold. The call
    /// runs under exception protection, so either surfaces as `Err` rather
    /// than long-jumping.
    #[inline]
    pub fn cat(self, mrb: &Mrb, bytes: &[u8]) -> Result<(), Error> {
        // mruby before 4.1 narrows the length to `mrb_int` ahead of its own
        // size check, so a length that does not fit would write past the
        // buffer; it gets the refusals mruby gives, frozen first.
        #[cfg(mruby_lt_4_1)]
        if sys::mrb_int::try_from(bytes.len()).is_err() {
            self.check_frozen(mrb)?;
            return Err(crate::try_convert::argument_error(
                mrb,
                "string size too big",
            ));
        }
        mrb.protect_unit(|mrb| {
            // SAFETY: `self` is String-tagged by the newtype
            // contract; `mrb` is alive inside the protect frame;
            // `bytes` is read-only and copied into the string's
            // buffer before the call returns. `mrb_str_cat` calls
            // `mrb_str_modify`, which raises `FrozenError` on a
            // frozen string — caught by `protect` into `Err`.
            unsafe {
                sys::mrb_str_cat(
                    mrb.as_ptr(),
                    self.0.as_raw(),
                    bytes.as_ptr() as *const core::ffi::c_char,
                    bytes.len(),
                );
            }
        })
    }

    /// `mrb_str_cat_str(mrb, self, other)` — append `other`'s bytes to
    /// this string in place, the `RString` counterpart of `cat`, the way
    /// Ruby's `String#<<` extends its receiver with another string. The
    /// backing buffer may reallocate, but `self` keeps naming the same
    /// `RString`. An append `mrb_str_cat_str` refuses, as to a frozen
    /// string, raises `FrozenError`; the call runs under exception
    /// protection, so that surfaces as `Err` rather than long-jumping.
    /// Self-append (`s.buf_append(&mrb, s)`) is handled by
    /// `mrb_str_cat_str`, which snapshots the source before growing.
    /// Mirrors magnus's `RString::buf_append`.
    #[inline]
    pub fn buf_append(self, mrb: &Mrb, other: RString) -> Result<(), Error> {
        mrb.protect_unit(|mrb| {
            // SAFETY: `self` and `other` are String-tagged by the
            // newtype contract; `mrb` is alive inside the protect
            // frame. `mrb_str_cat_str` calls `mrb_str_modify`, which
            // raises `FrozenError` on a frozen receiver — caught by
            // `protect` into `Err`.
            unsafe {
                sys::mrb_str_cat_str(mrb.as_ptr(), self.0.as_raw(), other.0.as_raw());
            }
        })
    }

    /// `mrb_str_concat(mrb, self, other)` — append `other` coerced to a
    /// String, the dispatching counterpart of `buf_append`, the way Ruby's
    /// `String#concat` accepts a non-string argument. A non-string
    /// `other` runs the same coercion as `ReprValue::to_r_string`, which
    /// may raise, and an append `mrb_str_concat` then refuses, as to a
    /// frozen receiver, raises `FrozenError`. The call runs under exception
    /// protection, so either surfaces as `Err` rather than long-jumping.
    #[inline]
    pub fn concat(self, mrb: &Mrb, other: Value) -> Result<(), Error> {
        mrb.protect_unit(|mrb| {
            // SAFETY: `self` is String-tagged by the newtype
            // contract; `mrb` is alive inside the protect frame;
            // `other` shares the VM. `mrb_str_concat` coerces
            // `other` to a String (dispatching `to_s` where needed)
            // and calls `mrb_str_modify`; a frozen receiver or a
            // raising coercion long-jumps — caught by `protect`.
            unsafe {
                sys::mrb_str_concat(mrb.as_ptr(), self.0.as_raw(), other.as_raw());
            }
        })
    }

    /// `mrb_str_resize(mrb, self, len)` — set this string's byte length
    /// in place: shrinking drops the tail, growing extends it with zero
    /// bytes, where mruby leaves them uninitialized, so a safe read never
    /// reaches uninitialized memory. The same handle keeps naming the
    /// resized string. Resizing a frozen string raises `FrozenError`,
    /// and a `len` mruby's integer cannot hold (including a length at its
    /// maximum) raises `ArgumentError`; the call runs under
    /// exception protection, so either surfaces as `Err` rather than
    /// long-jumping.
    #[inline]
    pub fn resize(self, mrb: &Mrb, len: usize) -> Result<(), Error> {
        // A `usize` past mruby's integer range is never a valid string
        // length, so it answers the refusal mruby gives an overflowed one
        // (`str_check_length`, `vendor/mruby/src/string.c`).
        let Ok(len) = sys::mrb_int::try_from(len) else {
            return Err(crate::try_convert::argument_error(
                mrb,
                "negative (or overflowed) string size",
            ));
        };
        let old = self.len();
        mrb.protect_unit(|mrb| {
            // SAFETY: `self` is String-tagged by the newtype contract;
            // `mrb` is alive inside the protect frame. `mrb_str_resize`
            // calls `mrb_str_modify` (raises `FrozenError` on a frozen
            // receiver) and `str_check_length` (raises `ArgumentError` on
            // a length at the integer maximum) — both long-jump, caught
            // by `protect`.
            unsafe { sys::mrb_str_resize(mrb.as_ptr(), self.0.as_raw(), len) };
        })?;
        let len = self.len();
        if len > old {
            // SAFETY: `mrb_str_resize` returned, so `mrb_str_modify` left
            // this string owning a writable buffer of at least `len`
            // bytes; `old..len` is the tail it grew and left unwritten.
            unsafe {
                let ptr = sys::mrb_rstring_ptr_func(self.0.as_raw()) as *mut u8;
                core::ptr::write_bytes(ptr.add(old), 0, len - old);
            }
        }
        Ok(())
    }

    /// `mrb_str_substr(mrb, self, beg, len)` — a substring by character
    /// range, Ruby's `String#[beg, len]`. A negative `beg` counts from
    /// the end and an over-long `len` clamps to the string; a range that
    /// starts past the end yields `None`, matching the `nil` mruby
    /// returns. It allocates a fresh String and dispatches nothing, so it
    /// never raises.
    #[inline]
    pub fn substr(self, mrb: &Mrb, beg: isize, len: usize) -> Option<RString> {
        // An offset or length outside the archive's `mrb_int` width
        // names no position; saturate it to the nearest bound so the
        // clamp still sees "past the beginning" / "past the end" rather
        // than a truncated value landing on a wrong in-range position.
        let beg = crate::value::narrow_index(beg);
        let len = crate::value::narrow_len(len);
        // SAFETY: `self` is String-tagged by the newtype contract;
        // `mrb` is alive; `mrb_str_substr` clamps the range and reads
        // only the byte buffer, returning a fresh String or `nil`.
        let v = Value::from_raw_unchecked(unsafe {
            sys::mrb_str_substr(mrb.as_ptr(), self.0.as_raw(), beg, len)
        });
        if v.is_nil() {
            None
        } else {
            // SAFETY: a non-nil `mrb_str_substr` result is
            // String-tagged.
            Some(unsafe { RString::from_value_unchecked(v) })
        }
    }

    /// `mrb_str_index(mrb, self, needle, len, offset)` — search for
    /// `needle`'s bytes, yielding the byte index of the first match at or
    /// after `offset`, or `None` when the substring is absent, the byte
    /// counterpart of Ruby's `String#index`. A negative `offset` counts
    /// from the end, an `offset` past the end finds nothing, and an empty
    /// `needle` is found at `offset` itself. It scans the byte buffers and
    /// dispatches nothing, so it never raises; mruby's -1 maps to `None`.
    /// The byte-index sibling of the character-range `substr` read.
    #[inline]
    pub fn index(self, mrb: &Mrb, needle: &[u8], offset: isize) -> Option<usize> {
        // An offset outside the archive's `mrb_int` width names no
        // position; saturate it to the nearest bound so the scan still
        // sees "past the beginning" / "past the end" rather than a
        // truncated value landing on a wrong in-range offset. The needle
        // length is non-negative; a length past `mrb_int::MAX` cannot fit
        // before the end either, so it saturates upward to stay "not
        // found".
        let offset = crate::value::narrow_index(offset);
        let slen = crate::value::narrow_len(needle.len());
        // SAFETY: `self` is String-tagged by the newtype contract;
        // `mrb` is alive; `needle` is read-only and only scanned for
        // its `len` bytes. `mrb_str_index` does a pure `mrb_memsearch`
        // over the byte buffers, returning the byte index or -1.
        let pos = unsafe {
            sys::mrb_str_index(
                mrb.as_ptr(),
                self.0.as_raw(),
                needle.as_ptr() as *const core::ffi::c_char,
                slen,
                offset,
            )
        };
        if pos < 0 {
            None
        } else {
            Some(pos as usize)
        }
    }

    /// Borrow the raw bytes of this string, mirroring magnus's
    /// `RString::as_slice`. Routes through the
    /// `mrb_rstring_ptr_func` / `mrb_rstring_len_func` static-inline wrappers in
    /// `wrapper.h`, which expand the `RSTRING_PTR(s)` / `RSTRING_LEN(s)`
    /// macros inside the C compiler so the embed-vs-heap branch comes
    /// from mruby's own header rather than a Rust-side mirror.
    ///
    /// The returned slice points at storage owned by the mruby VM; the
    /// `&Mrb` borrow keeps the state alive for the slice's lifetime,
    /// but does not block GC or string mutation. Copy the slice out, or
    /// read `to_bytes`, for bytes that outlive later calls.
    ///
    /// # Safety
    ///
    /// Caller must not invoke another mruby API that could free or move
    /// the string's backing buffer before consuming the slice.
    #[inline]
    pub unsafe fn as_slice(self, _mrb: &Mrb) -> &[u8] {
        // SAFETY: forwarded from the caller; the borrowed `&Mrb` bounds
        // the slice.
        unsafe { self.bytes_unbounded() }
    }

    /// This string's bytes, the slice's lifetime chosen by the caller. A
    /// String allocated without content (`String.allocate`) holds no
    /// buffer and reads as no bytes.
    ///
    /// # Safety
    ///
    /// The slice is used only while no mruby call can free or move the
    /// string's buffer.
    unsafe fn bytes_unbounded<'a>(self) -> &'a [u8] {
        // SAFETY: `self` is String-tagged by the newtype contract; the
        // wrapper-h helpers expand RSTRING_PTR / RSTRING_LEN against
        // mruby's own headers.
        let ptr = unsafe { sys::mrb_rstring_ptr_func(self.0.as_raw()) } as *const u8;
        let len = unsafe { sys::mrb_rstring_len_func(self.0.as_raw()) } as usize;
        if ptr.is_null() {
            return &[];
        }
        // SAFETY: a non-NULL ptr / len pair describes the buffer mruby
        // owns, live for as long as the caller's obligation holds.
        unsafe { core::slice::from_raw_parts(ptr, len) }
    }

    /// This string's bytes as an owned `bytes::Bytes`. The bytes are
    /// copied out before returning, so — unlike `as_slice` — the result
    /// needs no `&Mrb` lifetime anchor and outlives later mruby calls.
    /// Mirrors magnus's `RString::to_bytes`.
    #[cfg(feature = "bytes")]
    #[inline]
    pub fn to_bytes(self) -> bytes::Bytes {
        self.copy_bytes().into()
    }

    /// This string's bytes copied into an owned `Vec<u8>`. The bytes are
    /// copied out before returning, so the result outlives later mruby
    /// calls; every owned read of a string's bytes is built on it.
    #[inline]
    pub(crate) fn copy_bytes(self) -> Vec<u8> {
        // SAFETY: the slice is copied before any further mruby call.
        unsafe { self.bytes_unbounded() }.to_vec()
    }

    /// The bytes as an owned `String`, or the `Err` carrying the
    /// `ArgumentError` mruby raises for bytes that are not UTF-8. Mirrors
    /// magnus's `RString::to_string`.
    #[inline]
    pub fn to_string(self, mrb: &Mrb) -> Result<String, Error> {
        String::from_utf8(self.copy_bytes()).map_err(|_| crate::try_convert::invalid_utf8(mrb))
    }

    /// The one character the string holds, or the `Err` carrying the
    /// `ArgumentError` for bytes that are not UTF-8 or the `TypeError` for
    /// a string holding any other number of characters. Mirrors magnus's
    /// `RString::to_char`.
    #[inline]
    pub fn to_char(self, mrb: &Mrb) -> Result<char, Error> {
        let string = self.to_string(mrb)?;
        let mut chars = string.chars();
        match (chars.next(), chars.next()) {
            (Some(c), None) => Ok(c),
            _ => Err(crate::try_convert::not_convertible(self.0, mrb, "char")),
        }
    }

    /// `RSTRING_LEN(self)` — the number of bytes in this string, via the
    /// `mrb_rstring_len_func` shim (the macro expanded in the C compiler so
    /// the embed-vs-heap length read matches the linked archive's
    /// layout). It is a byte count, not a character count, and is never
    /// negative, so the result is returned as `usize`. Mirrors
    /// `RArray::len`; cheaper than an owned read's length, which copies
    /// the buffer out first.
    #[inline]
    pub fn len(self) -> usize {
        // SAFETY: `self` is String-tagged by the newtype contract;
        // `RSTRING_LEN` reads only the string header.
        (unsafe { sys::mrb_rstring_len_func(self.0.as_raw()) }) as usize
    }

    /// TRUE when the string holds no bytes.
    #[inline]
    pub fn is_empty(self) -> bool {
        self.len() == 0
    }

    /// `mrb_str_dup(mrb, self)` — a copy with its own buffer, Ruby's
    /// `String#dup`. It does not mutate the receiver, so it never fails.
    /// Mirrors `RArray::dup` / `RHash::dup`; mruby has no copy-on-write
    /// share here, so the bytes are copied outright.
    #[inline]
    pub fn dup(self, mrb: &Mrb) -> RString {
        // SAFETY: `self` is String-tagged by the newtype contract;
        // `mrb_str_dup` returns a fresh String-tagged value, so the
        // unchecked wrap is sound.
        unsafe {
            RString::from_value_unchecked(Value::from_raw_unchecked(sys::mrb_str_dup(
                mrb.as_ptr(),
                self.0.as_raw(),
            )))
        }
    }

    /// A frozen string holding `s`'s bytes, mirroring magnus's
    /// `RString::new_frozen`: `s` itself when it is already frozen,
    /// otherwise a frozen copy that leaves `s` unfrozen. mruby 4.1 names
    /// this `mrb_str_dup_frozen`; before it, the same two steps run here.
    pub fn new_frozen(mrb: &Mrb, s: RString) -> RString {
        #[cfg(mruby_lt_4_1)]
        {
            // SAFETY: `s` is String-tagged by the newtype contract, so its
            // object header carries the frozen flag the shim reads.
            if unsafe { sys::mrb_rstring_frozen_func(s.0.as_raw()) } {
                return s;
            }
            let copy = s.dup(mrb);
            copy.freeze(mrb);
            copy
        }
        // SAFETY: `s` is String-tagged by the newtype contract;
        // `mrb_str_dup_frozen` answers `s` or a fresh String-tagged copy,
        // so the unchecked wrap is sound.
        #[cfg(mruby_gte_4_1)]
        unsafe {
            RString::from_value_unchecked(Value::from_raw_unchecked(sys::mrb_str_dup_frozen(
                mrb.as_ptr(),
                s.0.as_raw(),
            )))
        }
    }

    /// `mrb_str_plus(mrb, self, other)` — concatenate into a fresh String
    /// holding both operands' bytes, Ruby's `String#+`. It allocates a new
    /// string and copies the bytes, mutating neither operand — the
    /// non-mutating counterpart of `buf_append`, which grows its receiver in
    /// place. It dispatches nothing; a sum past the archive's string
    /// length limit surfaces as `Err` carrying mruby's `ArgumentError`.
    #[inline]
    pub fn plus(self, mrb: &Mrb, other: RString) -> Result<RString, Error> {
        // mruby adds the two lengths as `mrb_int` before checking the sum
        // (`mrb_str_plus`, `vendor/mruby/src/string.c`), an overflow C
        // leaves undefined; a sum past the integer gets the refusal mruby
        // gives a sum that wraps negative.
        if sys::mrb_int::try_from(self.len() + other.len()).is_err() {
            return Err(crate::try_convert::argument_error(
                mrb,
                "negative (or overflowed) string size",
            ));
        }
        mrb.protect(|mrb| {
            // SAFETY: `mrb` is alive inside the protect frame; `self` and
            // `other` are String-tagged by the newtype contract and share
            // the VM. `mrb_str_plus` raises past the length limit, caught
            // by `protect`, and otherwise returns a fresh String-tagged
            // value.
            unsafe {
                RString::from_value_unchecked(Value::from_raw_unchecked(sys::mrb_str_plus(
                    mrb.as_ptr(),
                    self.0.as_raw(),
                    other.0.as_raw(),
                )))
            }
        })
    }

    /// `mrb_str_intern(mrb, self)` — the typed `Symbol` naming this
    /// string's own bytes, Ruby's `String#intern`, creating the symbol
    /// when it does not yet exist. It interns the receiver's bytes
    /// directly, dispatching nothing; bytes too long to be a symbol
    /// surface as `Err`. Distinct from `ReprValue::to_sym`, which coerces
    /// an arbitrary value.
    #[inline]
    pub fn intern(self, mrb: &Mrb) -> Result<crate::Symbol, crate::Error> {
        mrb.protect(|mrb| {
            // SAFETY: `mrb` is alive inside the protect frame; `self` is
            // String-tagged by the newtype contract and shares the VM.
            crate::Symbol::from(crate::Id::from_raw_unchecked(unsafe {
                sys::mrb_intern_str(mrb.as_ptr(), self.0.as_raw())
            }))
        })
    }

    /// The bytes as an owned, NUL-terminated `CString` for a C boundary. A
    /// C string cannot carry an embedded NUL, so this read is fallible: an
    /// embedded NUL yields the `ArgumentError` mruby raises for it
    /// (`check_null_byte`, `vendor/mruby/src/string.c`). The `CString`
    /// holds a copy of the bytes. Mirrors magnus's `RString::to_c_string`.
    #[inline]
    pub fn to_c_string(self, mrb: &Mrb) -> Result<std::ffi::CString, Error> {
        match std::ffi::CString::new(self.copy_bytes()) {
            Ok(c_string) => Ok(c_string),
            Err(_) => Err(Error::new(
                mrb,
                mrb.exception_arg_error()?,
                "string contains null byte",
            )),
        }
    }

    /// `mrb_str_to_integer(mrb, self, base, badcheck)` — parse the bytes to
    /// an integer in `base`. The `base` is 2 through 36, or 0 to
    /// auto-detect a leading `0x` / `0b` / `0o` prefix; a negative `base`
    /// `-n` names the radix `n` with prefix detection disabled.
    ///
    /// With `badcheck`, any input that is not a clean integer in the base —
    /// trailing junk or an empty string — raises `ArgumentError`. Without
    /// it, the parse reads the way Ruby's `String#to_i` does: the leading
    /// integer, ignoring trailing characters, and `0` when no integer
    /// begins the bytes. Either way a `base` naming no radix from 2 through
    /// 36 raises `ArgumentError`, and an integer beyond the configured integer
    /// width of an archive without bigint raises `RangeError`. The call
    /// runs under exception protection, so each surfaces as `Err` rather
    /// than long-jumping.
    #[inline]
    pub fn to_integer(self, mrb: &Mrb, base: i32, badcheck: bool) -> Result<crate::Integer, Error> {
        // mruby before 4.1 negates a negative base before checking it, which
        // overflows the most negative `mrb_int`; 4.1 refuses that base
        // first (`mrb_str_len_to_integer`, `vendor/mruby/src/string.c`).
        #[cfg(all(mruby_lt_4_1, not(mrb_int64)))]
        if base == i32::MIN {
            let class = mrb.exc_get(c"ArgumentError")?;
            return Err(Error::new(mrb, class, &format!("illegal radix {base}")));
        }
        mrb.protect(|mrb| {
            // SAFETY: `self` is String-tagged by the newtype contract;
            // `mrb` is alive inside the protect frame. Each raise of
            // `mrb_str_to_integer` is caught by `protect` into `Err`; on
            // success it returns an Integer-tagged value.
            Value::from_raw_unchecked(unsafe {
                sys::mrb_str_to_integer(
                    mrb.as_ptr(),
                    self.0.as_raw(),
                    base as sys::mrb_int,
                    badcheck,
                )
            })
        })
        // SAFETY: a successful `mrb_str_to_integer` returns an Integer, of
        // the arbitrary-width tag past the configured width of a bigint
        // archive.
        .map(|v| unsafe { crate::Integer::from_value_unchecked(v) })
    }

    /// `mrb_str_to_dbl(mrb, self, badcheck)` — parse the bytes to a float.
    /// With `badcheck`, any input that is not a clean float — trailing
    /// junk or bytes with no valid float at all — raises `ArgumentError`,
    /// surfaced as `Err` by the surrounding exception protection. Without
    /// it, the parse reads the way Ruby's `String#to_f` does: the leading
    /// float, ignoring trailing characters, and `0.0` when no float begins
    /// the bytes, never an `Err`.
    #[inline]
    pub fn to_dbl(self, mrb: &Mrb, badcheck: bool) -> Result<f64, Error> {
        mrb.protect(|mrb| {
            // SAFETY: `self` is String-tagged by the newtype contract;
            // `mrb` is alive inside the protect frame. The raise of
            // `mrb_str_to_dbl` is caught by `protect` into `Err`. The C
            // `double` is boxed into a Float value so it rides the
            // protect frame's `Value` return.
            let d = unsafe { sys::mrb_str_to_dbl(mrb.as_ptr(), self.0.as_raw(), badcheck) };
            // mruby's own `String#to_f` narrows the parse to the
            // configured width, so the boxed Float matches what Ruby
            // code reading the same bytes would see.
            #[cfg(mrb_float32)]
            let d = d as sys::mrb_float;
            Value::from_float(mrb, d)
        })
        // SAFETY: the `Ok` value was boxed by `Value::from_float`, so
        // the unbox accepts it.
        .map(|v| unsafe { v.unbox_float() })
    }
}

crate::value::value_backed_repr!(RString);

/// Byte equality, Ruby's `String#==` between two strings: equal lengths
/// holding equal bytes, as `mrb_str_equal` tests them. It reads the two
/// strings' bytes and reaches no interpreter, so `==` needs none.
impl PartialEq for RString {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        // SAFETY: no mruby call runs while the two slices are read.
        unsafe { self.bytes_unbounded() == other.bytes_unbounded() }
    }
}

impl Eq for RString {}

/// Byte-content order, Ruby's `String#<=>` between two strings: a shared
/// prefix orders the shorter string first, as `mrb_str_cmp` orders them.
/// Mirrors magnus's `RString::cmp`, carried by `Ord`, the trait that
/// names the operation, and agreeing with the byte equality above. With
/// the prelude imported, `a.cmp(&b)` names `ReprValue::cmp`, Ruby's
/// dispatching `<=>`; read this order as `a < b` or `Ord::cmp(&a, &b)`.
impl Ord for RString {
    #[inline]
    fn cmp(&self, other: &Self) -> core::cmp::Ordering {
        // SAFETY: no mruby call runs while the two slices are read.
        unsafe { self.bytes_unbounded().cmp(other.bytes_unbounded()) }
    }
}

impl PartialOrd for RString {
    #[inline]
    fn partial_cmp(&self, other: &Self) -> Option<core::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

crate::try_convert::tagged_conversions!(RString, sys::MRB_TT_STRING => "String");

/// A Rust value that converts into a string handle, for an argument only
/// a string fills. Mirrors magnus's `IntoRString`, answering a `Result`
/// where magnus's cannot fail for the reason `TryIntoValue` gives: a new
/// string past the archive's length limit is refused.
pub trait IntoRString: Sized {
    /// `self` as a string handle, a new string unless it already is one.
    fn into_r_string(self, mrb: &Mrb) -> Result<RString, Error>;
}

impl IntoRString for RString {
    #[inline]
    fn into_r_string(self, _mrb: &Mrb) -> Result<RString, Error> {
        Ok(self)
    }
}

impl IntoRString for &str {
    #[inline]
    fn into_r_string(self, mrb: &Mrb) -> Result<RString, Error> {
        mrb.str_new(self.as_bytes())
    }
}

impl IntoRString for String {
    #[inline]
    fn into_r_string(self, mrb: &Mrb) -> Result<RString, Error> {
        self.as_str().into_r_string(mrb)
    }
}

impl IntoRString for &core::ffi::CStr {
    #[inline]
    fn into_r_string(self, mrb: &Mrb) -> Result<RString, Error> {
        mrb.str_from_c_str(self)
    }
}

impl IntoRString for std::ffi::CString {
    #[inline]
    fn into_r_string(self, mrb: &Mrb) -> Result<RString, Error> {
        self.as_c_str().into_r_string(mrb)
    }
}

impl IntoRString for &std::path::Path {
    /// The path as its `TryIntoValue` conversion renders it.
    #[inline]
    fn into_r_string(self, mrb: &Mrb) -> Result<RString, Error> {
        crate::TryIntoValue::try_into_value(self, mrb)
            // SAFETY: a path converts into a new String.
            .map(|v| unsafe { RString::from_value_unchecked(v) })
    }
}
