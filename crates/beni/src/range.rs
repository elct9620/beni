//! Typed `Range` newtype around a Range-tagged `Value`.
//!
//! `Range` is `#[repr(transparent)]` over `Value` (which is itself
//! `#[repr(transparent)]` over `mrb_value`). The two share their
//! in-memory layout — `Range` is exactly an `mrb_value` known to carry
//! an mruby `Range`. Construction is by `Mrb::range_new` or an explicit
//! unchecked cast from `Value`; the bound reads cluster on the newtype.
//!
//! Mirrors magnus's `src/r_range.rs`: the `range_new` factory lives on
//! `Mrb`, the begin / end / exclusive-end reads live here.

use crate::{sys::AsRawValue, Error, Mrb, TryConvert, Value};
use beni_sys as sys;

/// Typed handle on an mruby `Range`. `#[repr(transparent)]` over
/// `Value` so the C ABI is preserved.
///
/// Construct via `Mrb::range_new` (fresh range), the checked
/// `FromValue` downcast (`Range::from_value`, an initialized Range
/// only, so the bound reads never raise), or
/// `Range::from_value_unchecked` (assert that a `Value` you already
/// hold is an initialized Range). Round-trip back to a generic `Value` via
/// `ReprValue::as_value` for APIs that take any value.
#[repr(transparent)]
#[derive(Copy, Clone)]
pub struct Range(pub(crate) Value);

impl Range {
    /// Wrap a `Value` that the caller has already determined to be
    /// Range-tagged (e.g. via a `classname` check or because it came
    /// straight from `mrb_range_new`).
    ///
    /// # Safety
    ///
    /// `v` must be an initialized Range. Operating on any other value
    /// through this newtype is undefined: the `mrb_range_*` reads assume
    /// `RRange` layout and raise on a Range `initialize` never set up.
    #[inline]
    pub unsafe fn from_value_unchecked(v: Value) -> Self {
        Self(v)
    }

    /// `mrb_range_beg(mrb, self)` — the begin value, Ruby's
    /// `Range#begin`, converted to `T`, via the `mrb_range_beg_func` shim
    /// (the macro expanded in the C compiler so the embed-vs-edges
    /// `RRange` read matches the linked archive). The read dispatches
    /// nothing; the `Err` is a value `T` rejects. Mirrors magnus's
    /// `Range::beg`.
    #[inline]
    pub fn beg<T: TryConvert>(self, mrb: &Mrb) -> Result<T, Error> {
        // SAFETY: `self` is Range-tagged by the `from_value_unchecked`
        // contract; `mrb` is alive by the borrow. `mrb_range_beg_func`
        // reads only the `RRange` begin field.
        let v = Value::from_raw_unchecked(unsafe {
            sys::mrb_range_beg_func(mrb.as_ptr(), self.0.as_raw())
        });
        T::try_convert(v, mrb)
    }

    /// `mrb_range_end(mrb, self)` — the end value, Ruby's `Range#end`,
    /// converted to `T`, the mirror of `beg`. Mirrors magnus's
    /// `Range::end`.
    #[inline]
    pub fn end<T: TryConvert>(self, mrb: &Mrb) -> Result<T, Error> {
        // SAFETY: as `beg`; `mrb_range_end_func` reads only the `RRange`
        // end field.
        let v = Value::from_raw_unchecked(unsafe {
            sys::mrb_range_end_func(mrb.as_ptr(), self.0.as_raw())
        });
        T::try_convert(v, mrb)
    }

    /// `mrb_range_excl_p(mrb, self)` — TRUE when the range excludes its
    /// end value, Ruby's `Range#exclude_end?`. A flag read on a range
    /// already initialized, so it reaches no interpreter and never raises.
    /// Mirrors magnus's `Range::excl`.
    #[inline]
    pub fn excl(self) -> bool {
        // SAFETY: `self` is an initialized Range by the newtype contract;
        // `mrb_range_excl_p_func` reads only its exclude-end flag.
        unsafe { sys::mrb_range_excl_p_func(self.0.as_raw()) }
    }

    /// `mrb_range_beg_len(mrb, self, &beg, &len, length, FALSE)` — the
    /// begin offset and selected length this Range covers of a collection
    /// `length` long, as Ruby's `Array#[range]` resolves a Range index.
    /// Negative bounds count back from `length`, a missing begin or end
    /// stands in for the first or last index, and an end past `length`
    /// is taken as given. Mirrors magnus's `Range::beg_len`.
    ///
    /// A begin before the collection start answers the `RangeError`
    /// "`<range>` out of range" mruby raises for it (`mrb_ary_aset`,
    /// `vendor/mruby/src/array.c`), and a bound neither an integer nor
    /// integer-convertible answers the `TypeError` its coercion raises.
    ///
    /// ```
    /// # let mrb = beni::Mrb::open().unwrap();
    /// let range: beni::Range = mrb.eval("-3..-1").unwrap();
    /// assert_eq!(range.beg_len(&mrb, 10).unwrap(), (7, 3));
    /// ```
    #[inline]
    pub fn beg_len(self, mrb: &Mrb, length: usize) -> Result<(usize, usize), Error> {
        use core::cell::Cell;

        // The outcome and out-params live on this frame so the protected
        // closure only borrows them (all `Copy`); the raise long-jump,
        // which does not run Rust drops, leaves them owned here.
        let outcome: Cell<sys::mrb_range_beg_len> = Cell::new(sys::MRB_RANGE_OUT);
        let begp: Cell<sys::mrb_int> = Cell::new(0);
        let lenp: Cell<sys::mrb_int> = Cell::new(0);

        // A length wider than the configured integer width names no
        // reachable extent; saturate it up so the bounds resolve against
        // "as large as representable" rather than a wrapped value.
        let len = crate::value::narrow_len(length);

        mrb.protect_unit(|mrb| {
            let mut beg: sys::mrb_int = 0;
            let mut sel: sys::mrb_int = 0;
            // SAFETY: `self` is an initialized Range by the newtype
            // contract; `mrb` is alive inside the protect frame.
            // `mrb_range_beg_len` writes `beg`/`sel` only on
            // `MRB_RANGE_OK`, and a non-integer bound raises `TypeError`,
            // caught by `protect` into `Err`.
            outcome.set(unsafe {
                sys::mrb_range_beg_len(
                    mrb.as_ptr(),
                    self.0.as_raw(),
                    &mut beg,
                    &mut sel,
                    len,
                    false,
                )
            });
            begp.set(beg);
            lenp.set(sel);
        })?;

        if outcome.get() == sys::MRB_RANGE_OK {
            // mruby normalizes an in-range slice to a non-negative begin
            // and length.
            return Ok((begp.get() as usize, lenp.get() as usize));
        }
        let class = mrb.exc_get(c"RangeError")?;
        Err(mrb
            .protect_unit(|mrb| {
                // SAFETY: `mrb` is alive inside the protect frame and
                // `%v` reads one `mrb_value`; the raise, and any raise of
                // the Range's `to_s` it renders, is caught by `protect`.
                unsafe {
                    sys::mrb_raisef(
                        mrb.as_ptr(),
                        crate::class::private::ClassLike::raw(class),
                        c"%v out of range".as_ptr(),
                        self.0.as_raw(),
                    )
                }
            })
            .expect_err("mrb_raisef always raises"))
    }
}

crate::value::value_backed_repr!(Range);

impl crate::FromValue for Range {
    // Narrower than its tag: mruby can hold a Range `initialize` never
    // set up, whose every read raises (`mrb_range_ptr`,
    // `vendor/mruby/src/range.c`); CRuby has no such Range.
    #[inline]
    fn from_value(value: Value) -> Option<Self> {
        // SAFETY: the flag read follows the Range tag check.
        (value.tag() == sys::MRB_TT_RANGE
            && unsafe { sys::mrb_range_initialized_p_func(value.as_raw()) })
        .then_some(Self(value))
    }
}

impl TryConvert for Range {
    #[inline]
    fn try_convert(val: Value, mrb: &Mrb) -> Result<Self, Error> {
        if val.tag() == sys::MRB_TT_RANGE {
            return crate::FromValue::from_value(val).ok_or_else(|| {
                crate::error::core_error(mrb, c"ArgumentError", "uninitialized range")
            });
        }
        Err(crate::try_convert::not_convertible(val, mrb, "Range"))
    }
}

/// A Rust range converts into a new `Range`, an open end as `nil`, through
/// `Mrb::range_new`; bounds mruby cannot compare refuse with its
/// `ArgumentError`. Mirrors magnus's `IntoValue` for the std ranges,
/// which unwraps that refusal.
macro_rules! range_into_value {
    ($(($range:ty, $self_:ident => $begin:expr, $end:expr, $excl:expr)),+ $(,)?) => {$(
        impl<T: crate::TryIntoValue> crate::TryIntoValue for $range {
            #[inline]
            fn try_into_value(self, mrb: &Mrb) -> Result<Value, Error> {
                let $self_ = self;
                mrb.range_new($begin, $end, $excl).map(|range| range.0)
            }
        }

        // SAFETY: the range holds only its bounds, native by `T`'s bound.
        unsafe impl<T: crate::IntoValueFromNative> crate::IntoValueFromNative for $range {}
    )+};
}

range_into_value!(
    (core::ops::Range<T>, r => r.start, r.end, true),
    (core::ops::RangeFrom<T>, r => r.start, (), false),
    (core::ops::RangeTo<T>, r => (), r.end, true),
    (core::ops::RangeToInclusive<T>, r => (), r.end, false),
);

impl<T: crate::TryIntoValue> crate::TryIntoValue for core::ops::RangeInclusive<T> {
    #[inline]
    fn try_into_value(self, mrb: &Mrb) -> Result<Value, Error> {
        let (begin, end) = self.into_inner();
        mrb.range_new(begin, end, false).map(|range| range.0)
    }
}

// SAFETY: the range holds only its bounds, native by `T`'s bound.
unsafe impl<T: crate::IntoValueFromNative> crate::IntoValueFromNative
    for core::ops::RangeInclusive<T>
{
}

impl crate::TryIntoValue for core::ops::RangeFull {
    #[inline]
    fn try_into_value(self, mrb: &Mrb) -> Result<Value, Error> {
        mrb.range_new((), (), false).map(|range| range.0)
    }
}

// SAFETY: the range holds no value.
unsafe impl crate::IntoValueFromNative for core::ops::RangeFull {}
