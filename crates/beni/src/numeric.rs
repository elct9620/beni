//! The handle on any Numeric and the arithmetic every numeric handle
//! supports, mirroring magnus's `numeric` module.

use crate::sys::AsRawValue;
use crate::{
    Error, Fixnum, Float, Flonum, Integer, Mrb, RClass, RComplex, RFloat, RRational, ReprValue,
    TryConvert, Value,
};
use beni_sys as sys;

/// A value whose class descends from `Numeric`: an Integer, a Float, a
/// Rational, a Complex, or an instance of a Ruby subclass. Mirrors
/// magnus's `NumericValue`, converting through `TryConvert` alone, since
/// telling a Numeric needs the class the interpreter holds.
#[repr(transparent)]
#[derive(Copy, Clone)]
pub struct NumericValue(Value);

impl NumericValue {
    /// Wrap a `Value` the caller has established descends from `Numeric`.
    ///
    /// # Safety
    ///
    /// `v`'s class must descend from `Numeric`.
    #[inline]
    pub unsafe fn from_value_unchecked(v: Value) -> Self {
        Self(v)
    }
}

crate::value::value_backed_repr!(NumericValue);

impl TryConvert for NumericValue {
    fn try_convert(val: Value, mrb: &Mrb) -> Result<Self, Error> {
        // `Numeric` is the superclass `mrb_open` gives `Integer`, read
        // without a constant lookup a program could redirect.
        // SAFETY: `class_integer` is a live class handle; the shim only
        // follows its `super` chain, which the class keeps reachable.
        let numeric = RClass::from_raw_unchecked(unsafe {
            sys::mrb_class_superclass_func(mrb.class_integer().as_internal())
        });
        if val.is_kind_of(mrb, numeric) {
            // SAFETY: the kind check just held.
            Ok(unsafe { Self::from_value_unchecked(val) })
        } else {
            Err(crate::try_convert::not_convertible(val, mrb, "Numeric"))
        }
    }
}

/// The arithmetic a numeric handle supports — magnus's `Numeric`, carried
/// by the handles it is implemented on. magnus's operators route through
/// CRuby's coercion protocol (`rb_num_coerce_bin`), which mruby has no
/// counterpart to, so these anchor on mruby's own `mrb_num_add`,
/// `mrb_num_sub`, and `mrb_num_mul`, which accept only numeric operands.
/// They take the operand and return the result as `coerce_bin` does: a
/// `Numeric` in, a `TryConvert` out.
///
/// ```compile_fail
/// fn assert_numeric<T: beni::Numeric>() {}
/// assert_numeric::<beni::Value>();
/// ```
///
/// A value of another kind is no operand:
///
/// ```compile_fail
/// fn add(mrb: &beni::Mrb, n: beni::Integer) -> Result<beni::Value, beni::Error> {
///     use beni::Numeric;
///     n.add(mrb, beni::value::qnil())
/// }
/// ```
pub trait Numeric: ReprValue + Copy {
    /// Add `other` to `self`, Ruby's `+` on `Integer` and `Float` — `2 + 3`
    /// to `5`, `2 + 3.5` to `5.5`. The result stays an mruby `Value`: an
    /// Integer when both operands are integers and the result fits the
    /// configured integer width, a Float when either operand is a float, the
    /// mixed case widening the integer operand, converted to `U`.
    /// `mrb_num_add` dispatches on the numeric tag, so an operand of a Ruby
    /// subclass of `Numeric` raises `TypeError`, and an integer result past
    /// the configured width raises `RangeError` — against a bigint archive
    /// it is an arbitrary-width Integer instead; both raises run under
    /// exception protection, returned as `Err` rather than long-jumping.
    /// The obsolete macro `mrb_num_plus` aliases `mrb_num_add`.
    #[inline]
    fn add<T: Numeric, U: TryConvert>(self, mrb: &Mrb, other: T) -> Result<U, Error> {
        let v = mrb.protect(|mrb| {
            // SAFETY: `mrb` is alive inside the protect frame; `self` and
            // `other` originate from the same VM. `mrb_num_add` raises
            // `TypeError` on an operand it does not know and `RangeError` on an
            // integer result past the configured width — both caught by
            // `protect` into `Err`.
            Value::from_raw_unchecked(unsafe {
                sys::mrb_num_add(
                    mrb.as_ptr(),
                    self.as_value().as_raw(),
                    other.as_value().as_raw(),
                )
            })
        })?;
        U::try_convert(v, mrb)
    }

    /// Subtract `other` from `self`, Ruby's `-` on `Integer` and `Float`. The
    /// result and raises mirror `Numeric::add`. The obsolete macro
    /// `mrb_num_minus` aliases `mrb_num_sub`.
    #[inline]
    fn sub<T: Numeric, U: TryConvert>(self, mrb: &Mrb, other: T) -> Result<U, Error> {
        let v = mrb.protect(|mrb| {
            // SAFETY: as `Numeric::add`. `mrb_num_sub` raises `TypeError` on
            // an operand it does not know and `RangeError` on an integer result
            // past the configured width — both caught by `protect`.
            Value::from_raw_unchecked(unsafe {
                sys::mrb_num_sub(
                    mrb.as_ptr(),
                    self.as_value().as_raw(),
                    other.as_value().as_raw(),
                )
            })
        })?;
        U::try_convert(v, mrb)
    }

    /// Multiply `self` by `other`, Ruby's `*` on `Integer` and `Float`. The
    /// result and raises mirror `Numeric::add`.
    #[inline]
    fn mul<T: Numeric, U: TryConvert>(self, mrb: &Mrb, other: T) -> Result<U, Error> {
        let v = mrb.protect(|mrb| {
            // SAFETY: as `Numeric::add`. `mrb_num_mul` raises `TypeError` on
            // an operand it does not know and `RangeError` on an integer result
            // past the configured width — both caught by `protect`.
            Value::from_raw_unchecked(unsafe {
                sys::mrb_num_mul(
                    mrb.as_ptr(),
                    self.as_value().as_raw(),
                    other.as_value().as_raw(),
                )
            })
        })?;
        U::try_convert(v, mrb)
    }
}

impl Numeric for Integer {}
impl Numeric for Fixnum {}
#[cfg(mrb_bigint)]
impl Numeric for crate::RBignum {}
impl Numeric for Float {}
impl Numeric for Flonum {}
impl Numeric for RFloat {}
impl Numeric for RRational {}
impl Numeric for RComplex {}
impl Numeric for NumericValue {}
