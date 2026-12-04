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
    /// `RString`, so it stays usable after the call. Appending to a
    /// frozen string raises `FrozenError`, even when `bytes` is empty, as
    /// mruby 4.1 refuses it; before 4.1 the check runs here. The call
    /// runs under exception protection, so that surfaces as `Err` rather
    /// than long-jumping.
    #[inline]
    pub fn cat(self, mrb: &Mrb, bytes: &[u8]) -> Result<(), Error> {
        mrb.protect_unit(|mrb| {
            #[cfg(mruby_lt_4_1)]
            if bytes.is_empty() {
                self.refuse_frozen(mrb);
            }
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
    /// `RString`. Appending to a frozen string raises `FrozenError`, even
    /// when `other` is empty, as `cat` does; the call runs under exception
    /// protection, so that surfaces as `Err` rather than long-jumping.
    /// Self-append (`s.buf_append(&mrb, s)`) is handled by
    /// `mrb_str_cat_str`, which snapshots the source before growing.
    /// Mirrors magnus's `RString::buf_append`.
    #[inline]
    pub fn buf_append(self, mrb: &Mrb, other: RString) -> Result<(), Error> {
        mrb.protect_unit(|mrb| {
            #[cfg(mruby_lt_4_1)]
            if other.is_empty() {
                self.refuse_frozen(mrb);
            }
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

    /// Raise `FrozenError` when this string is frozen. mruby before 4.1
    /// returns from an append of no bytes ahead of its own frozen check,
    /// so the append owes the refusal here. Runs inside a protect frame.
    #[cfg(mruby_lt_4_1)]
    fn refuse_frozen(self, mrb: &Mrb) {
        // SAFETY: `mrb` is alive inside the caller's protect frame, which
        // catches the `FrozenError` the check raises.
        unsafe { sys::mrb_check_frozen_value(mrb.as_ptr(), self.0.as_raw()) };
    }

    /// `mrb_str_concat(mrb, self, other)` — append `other` coerced to a
    /// String, the dispatching counterpart of `buf_append`, the way Ruby's
    /// `String#concat` accepts a non-string argument. A non-string
    /// `other` runs the same coercion as `ReprValue::to_r_string`, which
    /// may raise; appending to a frozen receiver raises `FrozenError`.
    /// The call runs under exception protection, so either
    /// surfaces as `Err` rather than long-jumping.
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
    /// in place: shrinking drops the tail, growing leaves the new
    /// trailing bytes undefined. The same handle keeps naming the
    /// resized string. Resizing a frozen string raises `FrozenError`,
    /// and a `len` mruby's integer cannot hold (including a length at its
    /// maximum) raises `ArgumentError`; the call runs under
    /// exception protection, so either surfaces as `Err` rather than
    /// long-jumping.
    #[inline]
    pub fn resize(self, mrb: &Mrb, len: usize) -> Result<(), Error> {
        // A `usize` past mruby's integer range is never a valid string
        // length, so it answers the `ArgumentError` mruby raises for an
        // overflowed one.
        let Ok(len) = sys::mrb_int::try_from(len) else {
            return Err(crate::try_convert::argument_error(
                mrb,
                "string size too large",
            ));
        };
        mrb.protect_unit(|mrb| {
            // SAFETY: `self` is String-tagged by the newtype contract;
            // `mrb` is alive inside the protect frame. `mrb_str_resize`
            // calls `mrb_str_modify` (raises `FrozenError` on a frozen
            // receiver) and `str_check_length` (raises `ArgumentError` on
            // a length at the integer maximum) — both long-jump, caught
            // by `protect`.
            unsafe { sys::mrb_str_resize(mrb.as_ptr(), self.0.as_raw(), len) };
        })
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
        #[cfg(not(mruby_lt_4_1))]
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

    /// `mrb_str_cmp(mrb, self, other)` — order this string against
    /// `other` by byte content, Ruby's `String#<=>`. A pure `memcmp`
    /// that dispatches nothing, so it never raises: a shared prefix
    /// orders the shorter string first, and equal bytes of equal length
    /// compare `Equal`. The `RString` type on both sides guarantees the
    /// String layout `mrb_str_cmp` assumes. Mirrors magnus's
    /// `RString::cmp`.
    #[inline]
    pub fn cmp(self, mrb: &Mrb, other: RString) -> core::cmp::Ordering {
        // SAFETY: `self` and `other` are String-tagged by the newtype
        // contract and share the VM; `mrb_str_cmp` reads only their
        // byte buffers and returns -1 / 0 / 1.
        let ord = unsafe { sys::mrb_str_cmp(mrb.as_ptr(), self.0.as_raw(), other.0.as_raw()) };
        ord.cmp(&0)
    }

    /// `mrb_str_equal(mrb, self, other)` — TRUE when the two strings hold the
    /// same bytes, Ruby's `String#==`. A length check then a `memcmp` that
    /// dispatches nothing, so it never raises. The `RString` type on both sides
    /// guarantees the String layout `mrb_str_equal` assumes, so its non-String
    /// guard never fires — this is total byte equality. The equality sibling of
    /// the ordering `cmp`.
    #[inline]
    pub fn eq(self, mrb: &Mrb, other: RString) -> bool {
        // SAFETY: `self` and `other` are String-tagged by the newtype
        // contract and share the VM; `mrb_str_equal` reads only their byte
        // buffers and returns a boolean.
        unsafe { sys::mrb_str_equal(mrb.as_ptr(), self.0.as_raw(), other.0.as_raw()) }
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

    /// `mrb_string_cstr(mrb, self)` — the bytes as an owned, NUL-terminated
    /// `CString` for a C boundary. A C string cannot carry an embedded NUL,
    /// so this read is fallible: an embedded NUL raises `ArgumentError`, and
    /// the call runs under exception protection so that surfaces as `Err` rather
    /// than long-jumping. Mirrors magnus's `RString::to_c_string`.
    #[inline]
    pub fn to_c_string(self, mrb: &Mrb) -> Result<std::ffi::CString, Error> {
        mrb.protect_unit(|mrb| {
            // SAFETY: `self` is String-tagged by the newtype contract;
            // `mrb` is alive inside the protect frame. `mrb_string_cstr`
            // NUL-terminates the buffer in place, raising `ArgumentError`
            // on an embedded NUL — caught by `protect` into `Err`. The
            // returned pointer is discarded; the CString is rebuilt from
            // the receiver's now-NUL-free bytes after protect returns.
            unsafe {
                sys::mrb_string_cstr(mrb.as_ptr(), self.0.as_raw());
            }
        })?;
        // On the success path `mrb_string_cstr` proved the bytes hold no
        // NUL, so the CString build cannot fail.
        Ok(std::ffi::CString::new(self.copy_bytes())
            .expect("mrb_string_cstr rejected any embedded NUL"))
    }

    /// `mrb_str_to_integer(mrb, self, base, TRUE)` — parse the bytes to an
    /// integer in `base`, the strict counterpart of Ruby's lenient
    /// `String#to_i`. The `base` is 2 through 36, or 0 to auto-detect a
    /// leading `0x` / `0b` / `0o` prefix. With strict checking on, any input
    /// that is not a clean integer in the base — trailing junk, an empty
    /// string, or a positive `base` outside 2 through 36 — raises
    /// `ArgumentError`; the call runs under exception protection, so that surfaces
    /// as `Err` rather than long-jumping, as does the `RangeError` for an
    /// integer beyond the configured integer width of an archive without
    /// bigint. A negative `base` is not an error: `-n` aliases the radix `n`
    /// with prefix detection disabled.
    #[inline]
    pub fn to_integer(self, mrb: &Mrb, base: i32) -> Result<crate::Integer, Error> {
        mrb.protect(|mrb| {
            // SAFETY: `self` is String-tagged by the newtype contract;
            // `mrb` is alive inside the protect frame. `mrb_str_to_integer`
            // with `badcheck` TRUE raises `ArgumentError` on any input that
            // is not a clean integer in the base — caught by `protect` into
            // `Err`. On success it returns an Integer-tagged value.
            Value::from_raw_unchecked(unsafe {
                sys::mrb_str_to_integer(mrb.as_ptr(), self.0.as_raw(), base as sys::mrb_int, true)
            })
        })
        // SAFETY: a successful `mrb_str_to_integer` returns an Integer, of
        // the arbitrary-width tag past the configured width of a bigint
        // archive.
        .map(|v| unsafe { crate::Integer::from_value_unchecked(v) })
    }

    /// `mrb_str_to_inum(mrb, self, base, FALSE)` — parse the bytes to an
    /// integer in `base` the lenient way Ruby's `String#to_i` itself does, the
    /// best-effort counterpart of the strict `to_integer`. It consumes the leading
    /// integer and ignores any trailing characters, and yields `0` when no
    /// integer begins the bytes rather than rejecting them — so `"12abc"` reads
    /// `12`, `"hello"` and `""` read `0`, and malformed content never surfaces
    /// an `Err`. The `base` is 2 through 36, or 0 to auto-detect a leading `0x`
    /// / `0b` / `0o` prefix; a positive `base` outside 2 through 36 is the one
    /// input the lenient parse cannot interpret and raises `ArgumentError`,
    /// which the surrounding exception protection surfaces as `Err` rather than
    /// long-jumping. A leading integer beyond the configured integer width of
    /// an archive without bigint surfaces an `Err` carrying mruby's
    /// `RangeError`. A negative `base` is not an error: `-n` aliases the radix
    /// `n` with prefix detection disabled.
    #[inline]
    pub fn to_inum(self, mrb: &Mrb, base: i32) -> Result<crate::Integer, Error> {
        mrb.protect(|mrb| {
            // SAFETY: `self` is String-tagged by the newtype contract;
            // `mrb` is alive inside the protect frame. `mrb_str_to_integer`
            // with `badcheck` FALSE never raises on malformed content — it
            // returns the leading integer or 0 — but still raises
            // `ArgumentError` on an out-of-domain radix, caught by `protect`
            // into `Err`. On success it returns an Integer-tagged value.
            Value::from_raw_unchecked(unsafe {
                sys::mrb_str_to_integer(mrb.as_ptr(), self.0.as_raw(), base as sys::mrb_int, false)
            })
        })
        // SAFETY: a successful `mrb_str_to_integer` returns an Integer, of
        // the arbitrary-width tag past the configured width of a bigint
        // archive.
        .map(|v| unsafe { crate::Integer::from_value_unchecked(v) })
    }

    /// `mrb_str_to_dbl(mrb, self, TRUE)` — parse the bytes to a float, the
    /// strict counterpart of Ruby's lenient `String#to_f`. With strict
    /// checking on, any input that is not a clean float — trailing junk or
    /// bytes with no valid float at all — raises `ArgumentError`; the call
    /// runs under exception protection, so that surfaces as `Err` rather than
    /// long-jumping. The `to_integer` sibling for the integer parse.
    #[inline]
    pub fn to_dbl(self, mrb: &Mrb) -> Result<f64, Error> {
        mrb.protect(|mrb| {
            // SAFETY: `self` is String-tagged by the newtype contract;
            // `mrb` is alive inside the protect frame. `mrb_str_to_dbl`
            // with `badcheck` TRUE raises `ArgumentError` on any input
            // that is not a clean float — caught by `protect` into `Err`.
            // The C `double` is boxed into a Float value so it rides the
            // protect frame's `Value` return.
            let d = unsafe { sys::mrb_str_to_dbl(mrb.as_ptr(), self.0.as_raw(), true) };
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
