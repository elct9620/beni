//! Typed `RArray` newtype around an Array-tagged `Value`.
//!
//! `RArray` is `#[repr(transparent)]` over `Value` (which is itself
//! `#[repr(transparent)]` over `mrb_value`). The two share their
//! in-memory layout — `RArray` is exactly an `mrb_value` known to carry
//! an mruby `Array`. Construction is by explicit unchecked cast from
//! `Value`; element operations cluster on the resulting newtype.
//!
//! Mirrors magnus's `src/r_array.rs`: container factories live on
//! `Ruby` / `Mrb` (`ary_new`, `hash_new`), per-array ops (`push`,
//! `entry`) live here. Named-value constructors that magnus places on
//! the type itself stay there too (`Symbol::new`).

use crate::string::IntoRString;
use crate::try_convert::length_error;
use crate::{
    sys::AsRawValue, Error, Mrb, RString, ReprValue, TryConvert, TryConvertOwned, TryIntoValue,
    Value,
};
use beni_sys as sys;

/// Typed handle on an mruby `Array`. `#[repr(transparent)]` over
/// `Value` so the C ABI is preserved.
///
/// Construct via `Mrb::ary_new` (fresh array), the checked
/// `FromValue` downcast (`RArray::from_value`, tag-discriminated), or
/// `RArray::from_value_unchecked` (assert that a `Value` you
/// already hold is Array-tagged). Round-trip back to a generic
/// `Value` via `ReprValue::as_value` for APIs that take any value.
#[repr(transparent)]
#[derive(Copy, Clone)]
pub struct RArray(pub(crate) Value);

impl RArray {
    /// Wrap a `Value` that the caller has already determined to be
    /// Array-tagged (e.g. via a `classname` check or because it came
    /// straight from `mrb_ary_new` / a host array decoder).
    ///
    /// # Safety
    ///
    /// `v` must be Array-tagged. Operating on a non-Array value
    /// through this newtype is undefined per mruby's macro contract
    /// (the underlying `mrb_ary_*` calls assume Array layout).
    #[inline]
    pub unsafe fn from_value_unchecked(v: Value) -> Self {
        Self(v)
    }

    /// Spread `val` into a new array, Ruby's `*` splat: an array yields a
    /// copy of itself, a value whose `to_a` returns an array yields that
    /// array, and any other value — `to_a` returning `nil` included —
    /// wraps in a one-element array. Mirrors magnus's `RArray::to_ary`,
    /// dispatching `to_a` where CRuby dispatches `to_ary`, as mruby's
    /// `mrb_ary_splat` does. Surfaces an `Err` for a raise inside `to_a`,
    /// and the `TypeError` mruby raises when it returns a non-array.
    pub fn to_ary(val: Value, mrb: &Mrb) -> Result<RArray, Error> {
        mrb.protect(|mrb| {
            // SAFETY: `mrb` is alive inside the protect frame; a raise from
            // `to_a`, or the `TypeError` for its non-array result, is caught by
            // `protect`, and otherwise the splat returns an array.
            let v = Value::from_raw_unchecked(unsafe {
                sys::mrb_ary_splat(mrb.as_ptr(), val.as_raw())
            });
            // SAFETY: a splat that returns gives an Array.
            unsafe { RArray::from_value_unchecked(v) }
        })
    }

    /// `mrb_ary_push(mrb, self, val)` — append `val`, the way Ruby's
    /// `Array#push` extends its receiver. Appending to a frozen array
    /// raises `FrozenError`; the call runs under exception protection, so that
    /// surfaces as `Err` rather than long-jumping. Mirrors magnus's
    /// `RArray::push`.
    #[inline]
    pub fn push<T: TryIntoValue>(self, mrb: &Mrb, val: T) -> Result<(), Error> {
        let val = val.try_into_value(mrb)?;
        mrb.protect_unit(|mrb| {
            // SAFETY: `mrb` is alive inside the protect frame; `self`
            // is Array-tagged by the `from_value_unchecked` contract;
            // `val` originates from the same VM. `mrb_ary_push` calls
            // `mrb_ary_modify`, which raises `FrozenError` on a frozen
            // array — caught by `protect` into `Err`.
            unsafe { sys::mrb_ary_push(mrb.as_ptr(), self.0.as_raw(), val.as_raw()) };
        })
    }

    /// `mrb_ary_entry(self, idx)` — read the element at `idx`
    /// (negative counts from the tail). Returns `mrb_nil_value()`
    /// when `idx` is out of range — mruby's own bounds-tolerant
    /// behaviour; an `idx` beyond the archive's `mrb_int` width
    /// cannot address an element, so it is out of range by
    /// definition. The element converts to `T`, a value `T` rejects
    /// surfacing as `Err`. Mirrors magnus's `RArray::entry`.
    #[inline]
    pub fn entry<T: TryConvert>(self, mrb: &Mrb, idx: isize) -> Result<T, Error> {
        T::try_convert(self.entry_value(mrb, idx), mrb)
    }

    /// The element at `idx` as `entry` reads it, held in the arena and
    /// left unconverted.
    #[inline]
    pub(crate) fn entry_value(self, mrb: &Mrb, idx: isize) -> Value {
        let Ok(idx) = sys::mrb_int::try_from(idx) else {
            return crate::value::qnil().as_value();
        };
        // SAFETY: `self` is Array-tagged by the `from_value_unchecked`
        // contract; `mrb_ary_entry` is bounds-tolerant.
        mrb.gc_protect(Value::from_raw_unchecked(unsafe {
            sys::mrb_ary_entry(self.0.as_raw(), idx)
        }))
    }

    /// The element at `index`, or `nil` past the end, read without
    /// taking an arena slot.
    ///
    /// # Safety
    ///
    /// The caller keeps the element reachable for as long as it uses
    /// the value, as a record beni holds for the interpreter's lifetime
    /// keeps every element it holds.
    #[inline]
    pub(crate) unsafe fn entry_unprotected(self, index: usize) -> Value {
        // SAFETY: `self` is Array-tagged by the `from_value_unchecked`
        // contract; `mrb_ary_entry` is bounds-tolerant and neither
        // raises nor dispatches.
        Value::from_raw_unchecked(unsafe {
            sys::mrb_ary_entry(self.0.as_raw(), index as sys::mrb_int)
        })
    }

    /// `mrb_ary_set(mrb, self, idx, val)` — write `val` at `idx`,
    /// following Ruby's `ary[idx] = val`: a positive index past the end
    /// grows the array with `nil`, and a negative index counts from the
    /// tail. An index that reaches past the beginning, or one too large,
    /// raises `IndexError`, surfaced here as `Err`. Mirrors magnus's
    /// `RArray::store`.
    #[inline]
    pub fn store<T: TryIntoValue>(self, mrb: &Mrb, idx: isize, val: T) -> Result<(), Error> {
        let val = val.try_into_value(mrb)?;
        // An index outside the archive's `mrb_int` width names no
        // slot; saturate it to the nearest bound so mruby's own
        // range check raises the matching `IndexError` (too large,
        // or past the beginning) rather than a truncated index
        // silently hitting the wrong slot.
        let n = crate::value::narrow_index(idx);
        mrb.protect_unit(|mrb| {
            // SAFETY: `mrb` is alive; `self` is Array-tagged by the
            // `from_value_unchecked` contract; `val` shares the VM
            // by the interpreter pairing. `mrb_ary_set` range-checks
            // `n` and may raise `IndexError`, which `protect` catches
            // into `Err`.
            unsafe { sys::mrb_ary_set(mrb.as_ptr(), self.0.as_raw(), n, val.as_raw()) };
        })
    }

    /// `mrb_ary_resize(mrb, self, new_len)` — set the array's length:
    /// grow with `nil` to reach a longer length, or truncate to a shorter
    /// one. Resizing a frozen array raises `FrozenError`; the call runs
    /// under exception protection, so that surfaces as `Err`. `new_len`
    /// saturates to the archive's `mrb_int` width.
    #[inline]
    pub fn resize(self, mrb: &Mrb, new_len: usize) -> Result<(), Error> {
        let new_len = crate::value::narrow_len(new_len);
        mrb.protect_unit(|mrb| {
            // SAFETY: `mrb` is alive inside the protect frame; `self`
            // is Array-tagged by the `from_value_unchecked` contract.
            // `mrb_ary_resize` routes through `mrb_ary_modify`, which
            // raises `FrozenError` on a frozen array — caught by
            // `protect` into `Err`.
            unsafe { sys::mrb_ary_resize(mrb.as_ptr(), self.0.as_raw(), new_len) };
        })
    }

    /// `mrb_ary_pop(mrb, self)` — remove and return the last element,
    /// Ruby's `Array#pop`, or `nil` when the array is empty. Popping a
    /// frozen array raises `FrozenError`, surfaced here as `Err`, as is an
    /// element `T` rejects. Mirrors magnus's `RArray::pop`.
    #[inline]
    pub fn pop<T: TryConvert>(self, mrb: &Mrb) -> Result<T, Error> {
        let v = mrb.protect(|mrb| {
            // SAFETY: `mrb` is alive inside the protect frame; `self`
            // is Array-tagged by the `from_value_unchecked` contract.
            // `mrb_ary_pop` checks frozen state and may raise
            // `FrozenError` — caught by `protect`.
            Value::from_raw_unchecked(unsafe { sys::mrb_ary_pop(mrb.as_ptr(), self.0.as_raw()) })
        })?;
        T::try_convert(v, mrb)
    }

    /// `mrb_ary_shift(mrb, self)` — remove and return the first element,
    /// Ruby's `Array#shift`, or `nil` when the array is empty. Shifting a
    /// frozen array raises `FrozenError`, surfaced as `Err`, as is an
    /// element `T` rejects. Mirrors magnus's `RArray::shift`.
    #[inline]
    pub fn shift<T: TryConvert>(self, mrb: &Mrb) -> Result<T, Error> {
        let v = mrb.protect(|mrb| {
            // SAFETY: as `pop`; `mrb_ary_shift` checks frozen state and
            // may raise `FrozenError` — caught by `protect`.
            Value::from_raw_unchecked(unsafe { sys::mrb_ary_shift(mrb.as_ptr(), self.0.as_raw()) })
        })?;
        T::try_convert(v, mrb)
    }

    /// `mrb_ary_unshift(mrb, self, val)` — prepend `val`, Ruby's
    /// `Array#unshift`. Prepending to a frozen array raises `FrozenError`,
    /// surfaced as `Err`. Mirrors magnus's `RArray::unshift`.
    #[inline]
    pub fn unshift<T: TryIntoValue>(self, mrb: &Mrb, val: T) -> Result<(), Error> {
        let val = val.try_into_value(mrb)?;
        mrb.protect_unit(|mrb| {
            // SAFETY: as `push`; `mrb_ary_unshift` modifies and may
            // raise `FrozenError` — caught by `protect`.
            unsafe { sys::mrb_ary_unshift(mrb.as_ptr(), self.0.as_raw(), val.as_raw()) };
        })
    }

    /// `mrb_ary_concat(mrb, self, other)` — append `other`'s elements,
    /// Ruby's `Array#concat`. Concatenating into a frozen array raises
    /// `FrozenError`, surfaced as `Err`.
    #[inline]
    pub fn concat(self, mrb: &Mrb, other: RArray) -> Result<(), Error> {
        mrb.protect_unit(|mrb| {
            // SAFETY: as `push`; `self` and `other` are Array-tagged
            // and share the VM. `mrb_ary_concat` modifies `self` and
            // may raise `FrozenError` — caught by `protect`.
            unsafe { sys::mrb_ary_concat(mrb.as_ptr(), self.0.as_raw(), other.0.as_raw()) };
        })
    }

    /// `mrb_ary_replace(mrb, self, other)` — make the receiver's contents
    /// a copy of `other`'s, in place, Ruby's `Array#replace`. A frozen
    /// receiver raises `FrozenError`, surfaced as `Err`.
    #[inline]
    pub fn replace(self, mrb: &Mrb, other: RArray) -> Result<(), Error> {
        mrb.protect_unit(|mrb| {
            // SAFETY: as `concat`; `self` and `other` are Array-tagged
            // and share the VM. `mrb_ary_replace` modifies `self` and
            // may raise `FrozenError` — caught by `protect`.
            unsafe { sys::mrb_ary_replace(mrb.as_ptr(), self.0.as_raw(), other.0.as_raw()) };
        })
    }

    /// `mrb_ary_splice(mrb, self, head, len, rpl)` — replace the `len`
    /// elements starting at `head` with `rpl`, in place, Ruby's
    /// `ary[head, len] = rpl`: the primitive behind indexed assignment,
    /// insertion, and deletion. An Array `rpl` splices in its elements;
    /// any other value is inserted as the single element it is — pass an
    /// empty array to delete without inserting. A `head` past the end
    /// grows the array with `nil` to reach it; a negative `head` counts
    /// from the tail, and a `len` overshooting the tail removes only the
    /// run that exists. A frozen receiver, a `head` past the beginning,
    /// or a `head` and `len` that together pass the maximum array size
    /// raise, surfaced here as `Err`, as does a replacement failing to
    /// convert through `TryIntoValue`. `head` and
    /// `len` saturate to the archive's `mrb_int` width, so an
    /// out-of-width value keeps mruby's range check raising rather than
    /// a truncated one hitting the wrong slot.
    #[inline]
    pub fn splice<T: TryIntoValue>(
        self,
        mrb: &Mrb,
        head: isize,
        len: usize,
        rpl: T,
    ) -> Result<(), Error> {
        let head = crate::value::narrow_index(head);
        let len = crate::value::narrow_len(len);
        let rpl = rpl.try_into_value(mrb)?;
        mrb.protect_unit(|mrb| {
            // SAFETY: `mrb` is alive inside the protect frame; `self`
            // is Array-tagged by the `from_value_unchecked` contract;
            // `rpl` shares the VM by the interpreter pairing and is
            // handled for any tag (an array splices its elements, any
            // other value inserts as one — no unsafe unbox).
            // `mrb_ary_splice` routes through `mrb_ary_modify` and
            // range-checks `head`/`len`, raising `FrozenError` or
            // `IndexError` — caught by `protect` into `Err`.
            unsafe { sys::mrb_ary_splice(mrb.as_ptr(), self.0.as_raw(), head, len, rpl.as_raw()) };
        })
    }

    /// `mrb_ary_clear(mrb, self)` — remove all elements, Ruby's
    /// `Array#clear`. Clearing a frozen array raises `FrozenError`,
    /// surfaced as `Err`.
    #[inline]
    pub fn clear(self, mrb: &Mrb) -> Result<(), Error> {
        mrb.protect_unit(|mrb| {
            // SAFETY: as `push`; `mrb_ary_clear` modifies and may raise
            // `FrozenError` — caught by `protect`.
            unsafe { sys::mrb_ary_clear(mrb.as_ptr(), self.0.as_raw()) };
        })
    }

    /// `mrb_ary_join(mrb, self, sep)` — render the elements into one
    /// string with `sep` between them, Ruby's `Array#join`, mirroring
    /// magnus's `RArray::join`. Each element's `to_s` runs, so a raise
    /// inside it surfaces as `Err`; the call runs under exception
    /// protection.
    ///
    /// From mruby 4.1 the walk keeps the array it is in only in a C local,
    /// so an element's `to_s` that drops that array lets the collector
    /// free it mid-walk. There `join` runs the release's own walk step for
    /// step, also holding each array it enters until it leaves it.
    #[inline]
    pub fn join<T: IntoRString>(self, mrb: &Mrb, sep: T) -> Result<RString, Error> {
        let sep = sep.into_r_string(mrb)?;
        #[cfg(mruby_gte_4_1)]
        return self.join_protected(mrb, sep);
        #[cfg(mruby_lt_4_1)]
        mrb.protect(|mrb| {
            // SAFETY: `mrb` is alive inside the protect frame; `self`
            // is Array-tagged by the `from_value_unchecked` contract;
            // `sep` is a String-tagged value from the same VM.
            // `mrb_ary_join` dispatches each element's `to_s`, which may
            // raise — caught by `protect` into `Err`.
            let v = Value::from_raw_unchecked(unsafe {
                sys::mrb_ary_join(mrb.as_ptr(), self.0.as_raw(), sep.as_raw())
            });
            // SAFETY: `mrb_ary_join` returns a String-tagged value.
            unsafe { RString::from_value_unchecked(v) }
        })
    }

    /// mruby 4.1's walk (`join_ary`, `vendor/mruby/src/array.c`): the
    /// same calls in the same order, with each entered array held in
    /// `entered` until the walk leaves it. A raise long-jumps across this
    /// frame, so it holds no value that needs dropping.
    #[cfg(mruby_gte_4_1)]
    fn join_protected(self, mrb: &Mrb, sep: RString) -> Result<RString, Error> {
        let joined = mrb.protect(|mrb| {
            let m = mrb.as_ptr();
            // Parent array, index pairs, as `join_ary` keeps them.
            let frames = mrb.hidden_ary_new().as_raw();
            let entered = mrb.hidden_ary_new().as_raw();
            // SAFETY: `mrb` is alive inside the protect frame, which
            // catches every raise below. `ary` is the receiver or an array
            // `entered` holds, so it stays Array-tagged and alive; each
            // element is read at an index below its current length.
            unsafe {
                let result = sys::mrb_str_new_capa(m, 64);
                let mut ary = self.0.as_raw();
                let mut idx: sys::mrb_int = 0;
                loop {
                    while idx < sys::mrb_rarray_len_func(ary) {
                        let mut val = *sys::mrb_rarray_ptr_func(ary).add(idx as usize);
                        if idx > 0 {
                            sys::mrb_str_cat_str(m, result, sep.as_raw());
                        }
                        idx += 1;
                        let as_array = 'kind: {
                            match sys::mrb_type_func(val) {
                                sys::MRB_TT_ARRAY => break 'kind true,
                                sys::MRB_TT_STRING => break 'kind false,
                                _ => {}
                            }
                            if !sys::mrb_immediate_p_func(val) {
                                let tmp = sys::mrb_check_string_type(m, val);
                                if !sys::mrb_nil_p_func(tmp) {
                                    val = tmp;
                                    break 'kind false;
                                }
                                let tmp = sys::mrb_check_array_type(m, val);
                                if !sys::mrb_nil_p_func(tmp) {
                                    val = tmp;
                                    break 'kind true;
                                }
                            }
                            val = sys::mrb_obj_as_string(m, val);
                            false
                        };
                        if !as_array {
                            sys::mrb_str_cat_str(m, result, val);
                            continue;
                        }
                        if sys::mrb_obj_equal(m, val, ary) {
                            return crate::value::qnil().as_value();
                        }
                        let mut j = 0;
                        while j < sys::mrb_rarray_len_func(frames) {
                            if sys::mrb_obj_equal(
                                m,
                                val,
                                *sys::mrb_rarray_ptr_func(frames).add(j as usize),
                            ) {
                                return crate::value::qnil().as_value();
                            }
                            j += 2;
                        }
                        sys::mrb_ary_push(m, frames, ary);
                        sys::mrb_ary_push(m, frames, sys::mrb_fixnum_value(idx));
                        sys::mrb_ary_push(m, entered, val);
                        ary = val;
                        idx = 0;
                    }
                    if sys::mrb_rarray_len_func(frames) == 0 {
                        break;
                    }
                    sys::mrb_ary_pop(m, entered);
                    idx = sys::mrb_integer_func(sys::mrb_ary_pop(m, frames));
                    ary = sys::mrb_ary_pop(m, frames);
                }
                Value::from_raw_unchecked(result)
            }
        })?;
        // The walk returns `nil` where `join_ary` raises for recursion.
        <RString as crate::FromValue>::from_value(joined)
            .ok_or_else(|| crate::try_convert::argument_error(mrb, "recursive array join"))
    }

    /// `mrb_ary_dup(mrb, self)` — a shallow copy, Ruby's `Array#dup`. It
    /// does not mutate the receiver, so it never fails.
    #[inline]
    pub fn dup(self, mrb: &Mrb) -> RArray {
        // SAFETY: `self` is Array-tagged by the `from_value_unchecked`
        // contract; `mrb_ary_dup` returns a fresh Array-tagged value,
        // so the unchecked wrap is sound.
        unsafe {
            RArray::from_value_unchecked(Value::from_raw_unchecked(sys::mrb_ary_dup(
                mrb.as_ptr(),
                self.0.as_raw(),
            )))
        }
    }

    /// `RARRAY_LEN(self)` — the number of elements, via the
    /// `mrb_rarray_len_func` shim (the macro expanded in the C compiler
    /// so the embed-vs-heap length read matches the linked archive's
    /// layout). An mruby array length is never negative, so the result
    /// is returned as `usize`.
    #[inline]
    pub fn len(self) -> usize {
        // SAFETY: `self` is Array-tagged by the `from_value_unchecked`
        // contract; `RARRAY_LEN` reads only the array header.
        (unsafe { sys::mrb_rarray_len_func(self.0.as_raw()) }) as usize
    }

    /// The elements in place, mirroring magnus's `RArray::as_slice`.
    /// For an owned copy that outlives later calls, convert through
    /// `RArray::to_vec`.
    ///
    /// # Safety
    ///
    /// Caller must not invoke another mruby API that could change or
    /// move the array's elements before consuming the slice.
    #[inline]
    pub unsafe fn as_slice(self, _mrb: &Mrb) -> &[Value] {
        // SAFETY: `self` is Array-tagged by the newtype contract; the
        // shims expand `RARRAY_PTR` / `RARRAY_LEN` against mruby's own
        // headers, and `Value` is `#[repr(transparent)]` over
        // `mrb_value`.
        let ptr = unsafe { sys::mrb_rarray_ptr_func(self.0.as_raw()) } as *const Value;
        let len = self.len();
        if len == 0 || ptr.is_null() {
            return &[];
        }
        // SAFETY: the pair describes the elements mruby owns, alive
        // while the borrowed `&Mrb` outlives this slice.
        unsafe { core::slice::from_raw_parts(ptr, len) }
    }

    /// TRUE when the array holds no elements.
    #[inline]
    pub fn is_empty(self) -> bool {
        self.len() == 0
    }

    /// Walk the elements by C-level index — repeated `entry` reads over a
    /// length snapshot taken here, never a Ruby `#each` / `#[]` dispatch.
    /// Reach for it when a walk must not dispatch Ruby.
    ///
    /// This is a live view, not a content snapshot: a re-entrant mutation
    /// during the walk is only partly visible — an element appended past the
    /// snapshot length is not visited, a position the array no longer reaches
    /// reads `nil`, and a position whose element changed reads its current
    /// value. Capture the elements as they stand by duplicating the array
    /// first.
    #[inline]
    pub fn entries(self, mrb: &Mrb) -> Entries<'_> {
        Entries {
            mrb,
            ary: self,
            idx: 0,
            len: self.len(),
        }
    }

    /// The elements, each converted through `TryConvert` into an owned
    /// type, as a Rust vector, or the first element's `Err`. Each element
    /// holds the arena only while it converts, so the conversion grows the
    /// arena by at most one value whatever the length. Mirrors magnus's
    /// `RArray::to_vec`.
    pub fn to_vec<T: TryConvertOwned>(self, mrb: &Mrb) -> Result<Vec<T>, Error> {
        let len = self.len();
        let mut values = Vec::with_capacity(len);
        for idx in 0..len {
            let scope = mrb.arena_scope();
            match self.entry(mrb, idx as isize) {
                Ok(value) => values.push(value),
                Err(err) => return Err(scope.escape(err)),
            }
        }
        Ok(values)
    }

    /// The elements, each converted through `TryConvert`, as a Rust array
    /// of exactly `N` of them, or the `TypeError` for an array of any other
    /// length. Mirrors magnus's `RArray::to_array`.
    pub fn to_array<T: TryConvert, const N: usize>(self, mrb: &Mrb) -> Result<[T; N], Error> {
        if self.len() != N {
            return Err(length_error(mrb, N));
        }
        self.entries(mrb)
            .map(|v| T::try_convert(v, mrb))
            .collect::<Result<Vec<T>, Error>>()?
            .try_into()
            .map_err(|_| length_error(mrb, N))
    }
}

/// Iterator returned by `RArray::entries`. Reads each slot through `entry`
/// against the length fixed when the walk began, yielding `nil` for any
/// position the array no longer reaches. `ExactSizeIterator` reports that
/// fixed length: exactly as many items as the array held at the walk's
/// start, regardless of a mutation during it.
pub struct Entries<'mrb> {
    mrb: &'mrb Mrb,
    ary: RArray,
    idx: usize,
    len: usize,
}

impl Iterator for Entries<'_> {
    type Item = Value;

    #[inline]
    fn next(&mut self) -> Option<Value> {
        if self.idx >= self.len {
            return None;
        }
        let v = self.ary.entry_value(self.mrb, self.idx as isize);
        self.idx += 1;
        Some(v)
    }

    #[inline]
    fn size_hint(&self) -> (usize, Option<usize>) {
        let remaining = self.len - self.idx;
        (remaining, Some(remaining))
    }
}

impl ExactSizeIterator for Entries<'_> {}

crate::value::value_backed_repr!(RArray);

crate::try_convert::tagged_conversions!(RArray, sys::MRB_TT_ARRAY => "Array");
