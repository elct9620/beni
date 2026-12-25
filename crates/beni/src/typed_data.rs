//! Rust data carried by mruby objects — beni's mirror of magnus's
//! `typed_data`.
//!
//! A Rust type implements `TypedData` to name its `DataType` and the
//! class its values wrap as; `Mrb::wrap` / `Mrb::obj_wrap` box a value
//! into a data object (`CDATA`) of that class, returned as an untyped
//! `RTypedData` or a typed `Obj<T>` handle, and `&T` / `Obj<T>` convert
//! back through `TryConvert`. The mruby GC owns a wrapped payload and
//! drops it through the data type's release hook; nothing on the typed
//! surface replaces a payload once a data object holds one.

use crate::{
    sys::AsRawValue, Class, DataType, Error, FromValue, IntoValue, Mrb, RClass, ReprValue,
    TryConvert, Value,
};
use beni_sys as sys;
use core::marker::PhantomData;
use core::ops::Deref;

/// A Rust type mruby objects carry as their payload. Mirrors magnus's
/// `TypedData`.
///
/// The payload travels with the interpreter and is dropped by the
/// release hook on whichever thread reaches it, so only a `Send` type
/// is `TypedData`:
///
/// ```
/// # use beni::{DataType, Mrb, RClass, TypedData};
/// struct Counter(u32);
/// static COUNTER: DataType<Counter> = DataType::new(c"Counter");
/// unsafe impl TypedData for Counter {
///     fn class(mrb: &Mrb) -> RClass { mrb.class_object() }
///     fn data_type() -> &'static DataType<Self> { &COUNTER }
/// }
/// ```
///
/// ```compile_fail
/// # use beni::{DataType, Mrb, RClass, TypedData};
/// struct Bare(*const ());
/// static BARE: DataType<Bare> = DataType::new(c"Bare");
/// unsafe impl TypedData for Bare {
///     fn class(mrb: &Mrb) -> RClass { mrb.class_object() }
///     fn data_type() -> &'static DataType<Self> { &BARE }
/// }
/// ```
///
/// # Safety
///
/// Every class `class` and `class_for` name must be made a data class
/// through `RClass::set_instance_data_tt` before a value wraps into it,
/// so a wrap allocates a data object rather than raising;
/// `register_classes` is where an implementation does so. `class_for`
/// names `class` or a subclass of it.
pub unsafe trait TypedData: Send + Sized + 'static {
    /// The class a value of this type wraps as, and the class a
    /// conversion failure names.
    fn class(mrb: &Mrb) -> RClass;

    /// The data type this Rust type's data objects are tagged with.
    fn data_type() -> &'static DataType<Self>;

    /// The class one particular value wraps as — `class` unless
    /// overridden.
    fn class_for(mrb: &Mrb, value: &Self) -> RClass {
        let _ = value;
        Self::class(mrb)
    }

    /// Register every class this type names with `mrb`: made a data
    /// class, its default allocator undefined. This is how an
    /// implementation keeps the trait's contract, and the embedder calls
    /// it once per interpreter while its gems install, before any Ruby
    /// program runs. The provided one prepares the class `class` returns,
    /// which is what an implementation written by hand needs; the `wrap`
    /// and `TypedData` macros prepare each class they name and keep it as
    /// the class later namings read.
    fn register_classes(mrb: &Mrb) -> Result<(), Error> {
        let class = Self::class(mrb);
        class.set_instance_data_tt(mrb)?;
        class.undef_default_alloc_func(mrb);
        Ok(())
    }
}

/// Untyped handle on a data object — an mruby object carrying Rust
/// data of any data type, or a bare data object holding none. Mirrors
/// magnus's `RTypedData`.
#[repr(transparent)]
#[derive(Copy, Clone)]
pub struct RTypedData(Value);

impl RTypedData {
    /// Wrap a `Value` the caller has already determined to be a data
    /// data object.
    ///
    /// # Safety
    ///
    /// `v` must be `CDATA`-tagged.
    #[inline]
    pub unsafe fn from_value_unchecked(v: Value) -> Self {
        Self(v)
    }

    /// Borrow the payload as a `T`, or return the `TypeError` mruby's
    /// data-type check raises when the data object holds no payload or one
    /// of another data type.
    #[inline]
    pub fn get<T: TypedData>(self, mrb: &Mrb) -> Result<&T, Error> {
        // SAFETY: the borrow is bounded by `mrb`, and the payload lives
        // while its data object stays reachable (the GC validity rule).
        payload(self.0, mrb).map(|ptr| unsafe { &*ptr })
    }

    /// The payload as a raw pointer, with `get`'s `Err` for a data object
    /// that holds no `T`. Taking the pointer is safe; dereferencing it
    /// requires the data object to stay reachable and the payload to see no
    /// aliased write. Mirrors magnus's `RTypedData::as_ptr`.
    #[inline]
    pub fn as_ptr<T: TypedData>(self, mrb: &Mrb) -> Result<*mut T, Error> {
        payload(self.0, mrb).map(<*const T>::cast_mut)
    }

    /// Install `data` as the payload of a data object holding none — what
    /// mruby's `dup` and `clone` make of a data object, as do `new` and
    /// `allocate` while its class keeps its default allocator — so its
    /// `initialize` or `initialize_copy` completes it. A data object already
    /// holding a payload keeps it, and `data` is handed back. mruby gives a class
    /// whose instances are data objects no allocator to fill the payload
    /// as it allocates, the step magnus's `define_alloc_func` takes on
    /// CRuby.
    pub fn init<T: TypedData>(self, mrb: &Mrb, data: T) -> Result<(), T> {
        // SAFETY: an `RTypedData` names a live data object.
        let rdata = unsafe { sys::mrb_obj_ptr_func(self.0.as_raw()) } as *mut sys::RData;
        // SAFETY: as above; the read leaves the data object unchanged.
        if !unsafe { (*rdata).data }.is_null() {
            return Err(data);
        }
        debug_assert!(
            self.0.is_kind_of(mrb, T::class(mrb)),
            "{} is not a subclass of {}",
            self.0.class(mrb).as_value().inspect(mrb),
            T::class(mrb).as_value().inspect(mrb),
        );
        let payload = Box::into_raw(Box::new(data));
        // SAFETY: the data object holds no payload, so nothing is released or
        // lost; the box is handed to it under `T`'s data type, whose
        // release hook drops it with the data object.
        unsafe {
            sys::mrb_data_init(self.0.as_raw(), payload.cast(), T::data_type().as_raw());
        }
        Ok(())
    }
}

/// Typed handle on a data object known to hold a `T`. Dereferences to
/// the payload. Mirrors magnus's `typed_data::Obj`.
#[repr(transparent)]
pub struct Obj<T> {
    inner: RTypedData,
    _marker: PhantomData<T>,
}

impl<T: TypedData> Copy for Obj<T> {}

impl<T: TypedData> Clone for Obj<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T: TypedData> Obj<T> {
    fn from_inner(inner: RTypedData) -> Self {
        Obj {
            inner,
            _marker: PhantomData,
        }
    }

    /// The payload as a raw pointer. Taking the pointer is safe;
    /// dereferencing it requires the data object to stay reachable and the
    /// payload to see no aliased write. Mirrors magnus's `Obj::as_ptr`.
    #[inline]
    pub fn as_ptr(obj: Self) -> *mut T {
        // SAFETY: an `Obj<T>` names a live data object; the read leaves
        // it unchanged.
        unsafe {
            let rdata = sys::mrb_obj_ptr_func(obj.inner.0.as_raw()) as *const sys::RData;
            (*rdata).data.cast()
        }
    }
}

impl<T: TypedData> Deref for Obj<T> {
    type Target = T;

    fn deref(&self) -> &T {
        // SAFETY: an `Obj<T>` is made only by wrapping a `T` or by a
        // conversion that checked the data object holds `T`'s data type, and
        // no typed operation replaces a held payload, so the data object's
        // data slot points at a live `T` while it stays reachable.
        unsafe { &*Self::as_ptr(*self) }
    }
}

impl<T: TypedData> crate::value::private::ReprValue for Obj<T> {
    #[inline]
    unsafe fn from_value_unchecked(v: Value) -> Self {
        Self::from_inner(RTypedData(v))
    }

    const VALUE_LAYOUT: bool = true;
}

impl<T: TypedData> ReprValue for Obj<T> {
    #[inline]
    fn as_value(self) -> Value {
        self.inner.0
    }
}

impl Mrb {
    /// Wrap `data` as a new instance of the class its type names for
    /// it. Mirrors magnus's `Ruby::wrap`.
    #[inline]
    pub fn wrap<T: TypedData>(&self, data: T) -> RTypedData {
        let class = T::class_for(self, &data);
        self.wrap_as(data, class)
    }

    /// Wrap `data` as a new instance of `class` — `T`'s class or a
    /// subclass of it. Mirrors magnus's `Ruby::wrap_as`.
    ///
    /// # Panics
    ///
    /// When `class` is no data class, breaking `TypedData`'s contract. The
    /// payload is dropped first.
    pub fn wrap_as<T: TypedData>(&self, data: T, class: RClass) -> RTypedData {
        if !crate::class::can_allocate_as(self, class, sys::MRB_TT_CDATA) {
            drop(data);
            panic!(
                "a TypedData class cannot carry data: {}",
                class.as_value().inspect(self)
            );
        }
        let ptr = Box::into_raw(Box::new(data)) as *mut core::ffi::c_void;
        // SAFETY: `self` is alive; `class` is from the same VM and
        // allocates data objects, so the allocation does not raise;
        // `ptr` is a freshly leaked `Box<T>`; the data type is
        // `'static`, so it outlives the data object.
        let rdata = unsafe {
            sys::mrb_data_object_alloc(
                self.as_ptr(),
                class.as_internal(),
                ptr,
                T::data_type().as_raw(),
            )
        };
        // SAFETY: `rdata` is a live object just allocated.
        let value = Value::from_raw_unchecked(unsafe { sys::mrb_obj_value(rdata as *mut _) });
        debug_assert!(
            value.is_kind_of(self, T::class(self)),
            "{} is not a subclass of {}",
            class.as_value().inspect(self),
            T::class(self).as_value().inspect(self),
        );
        RTypedData(value)
    }

    /// As `wrap`, returned as the typed `Obj<T>`. Mirrors magnus's
    /// `Ruby::obj_wrap`.
    #[inline]
    pub fn obj_wrap<T: TypedData>(&self, data: T) -> Obj<T> {
        Obj::from_inner(self.wrap(data))
    }

    /// As `wrap_as`, returned as the typed `Obj<T>`. Mirrors magnus's
    /// `Ruby::obj_wrap_as`.
    #[inline]
    pub fn obj_wrap_as<T: TypedData>(&self, data: T, class: RClass) -> Obj<T> {
        Obj::from_inner(self.wrap_as(data, class))
    }
}

/// Copies a `TypedData` payload across mruby's `dup` and `clone`, which
/// otherwise copy a data object without it. Mirrors magnus's
/// `typed_data::Dup`; register each as the method it replaces:
///
/// ```
/// # use beni::prelude::*;
/// # use beni::{method, typed_data::Dup, Error, Mrb, RClass};
/// # #[beni::wrap(class = "Point")]
/// # #[derive(Clone)]
/// # struct Point;
/// # fn register(mrb: &Mrb, class: RClass) -> Result<(), Error> {
/// class.define_method(mrb, c"dup", method!(<Point as Dup>::dup, 0))?;
/// class.define_method(mrb, c"clone", method!(<Point as Dup>::clone, -1))?;
/// # Ok(())
/// # }
/// ```
pub trait Dup: Sized {
    /// A clone of the receiver's payload, which the method's return
    /// wraps as a new instance.
    fn dup(mrb: &Mrb, rb_self: &Self) -> Self;

    /// Copy the receiver as mruby's `clone` does — singleton class and
    /// frozen state kept, `initialize_copy` run — carrying a clone of
    /// its payload. Takes no arguments, as mruby's `clone` does not.
    fn clone(mrb: &Mrb, rb_self: Obj<Self>, args: &[Value]) -> Result<Obj<Self>, Error>;
}

impl<T: Clone + TypedData> Dup for T {
    fn dup(_mrb: &Mrb, rb_self: &Self) -> Self {
        rb_self.clone()
    }

    fn clone(mrb: &Mrb, rb_self: Obj<Self>, args: &[Value]) -> Result<Obj<Self>, Error> {
        if !args.is_empty() {
            return Err(crate::scan_args::argnum_error(mrb, args.len(), 0, Some(0)));
        }
        let copy = rb_self.as_value().obj_clone(mrb)?;
        // An `Err` means the copy's `initialize_copy` installed a payload
        // itself, which the copy keeps; the conversion then confirms it is
        // a `T` before the copy is returned as one.
        let _ = RTypedData(copy).init(mrb, (*rb_self).clone());
        Obj::try_convert(copy, mrb)
    }
}

/// A Ruby `hash` method from Rust's `Hash`. Mirrors magnus's
/// `typed_data::Hash`, returning `i32` where magnus returns `i64`: mruby
/// folds the code to 32 bits (`mrb_obj_hash_code`,
/// `vendor/mruby/src/hash.c`), and an `i64` converts only in a 64-bit
/// integer build. Register it beside `IsEql`:
///
/// ```
/// # use beni::prelude::*;
/// # use beni::{method, typed_data, Error, Mrb, RClass};
/// # #[beni::wrap(class = "Point")]
/// # #[derive(Hash, PartialEq, Eq)]
/// # struct Point(i32);
/// # fn register(mrb: &Mrb, class: RClass) -> Result<(), Error> {
/// class.define_method(mrb, c"hash", method!(<Point as typed_data::Hash>::hash, 0))?;
/// class.define_method(mrb, c"eql?", method!(<Point as typed_data::IsEql>::is_eql, 1))?;
/// # Ok(())
/// # }
/// ```
pub trait Hash {
    /// The receiver's hash code.
    fn hash(mrb: &Mrb, rb_self: &Self) -> i32;
}

impl<T: core::hash::Hash> Hash for T {
    fn hash(_mrb: &Mrb, rb_self: &Self) -> i32 {
        use core::hash::Hasher;
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        rb_self.hash(&mut hasher);
        hasher.finish() as i32
    }
}

/// A Ruby `eql?` method from Rust's `Eq`: `false` for an argument that
/// is not a `T`. Mirrors magnus's `typed_data::IsEql`.
pub trait IsEql {
    /// Whether `other` is a `T` equal to the receiver.
    fn is_eql(mrb: &Mrb, rb_self: &Self, other: Value) -> bool;
}

impl<T: Eq + TypedData> IsEql for T {
    fn is_eql(mrb: &Mrb, rb_self: &Self, other: Value) -> bool {
        <&T>::try_convert(other, mrb).is_ok_and(|other| rb_self == other)
    }
}

/// A Ruby `<=>` method from Rust's `PartialOrd`: `nil` for an argument
/// that is not a `T` or does not order against the receiver. Mirrors
/// magnus's `typed_data::Cmp`, returning `i32` where magnus returns
/// `i64`, which converts only in a 64-bit integer build.
///
/// ```
/// # use beni::prelude::*;
/// # use beni::{method, typed_data, Error, Mrb, RClass};
/// # #[beni::wrap(class = "Point")]
/// # #[derive(PartialEq, PartialOrd)]
/// # struct Point(i32);
/// # fn register(mrb: &Mrb, class: RClass) -> Result<(), Error> {
/// class.define_method(mrb, c"<=>", method!(<Point as typed_data::Cmp>::cmp, 1))?;
/// # Ok(())
/// # }
/// ```
pub trait Cmp {
    /// `-1`, `0`, or `1` as the receiver orders before, with, or after
    /// `other`.
    fn cmp(mrb: &Mrb, rb_self: &Self, other: Value) -> Option<i32>;
}

impl<T: PartialOrd + TypedData> Cmp for T {
    fn cmp(mrb: &Mrb, rb_self: &Self, other: Value) -> Option<i32> {
        <&T>::try_convert(other, mrb)
            .ok()
            .and_then(|other| rb_self.partial_cmp(other))
            .map(|ordering| ordering as i32)
    }
}

/// A Ruby `inspect` method from Rust's `Debug`. Mirrors magnus's
/// `typed_data::Inspect`.
///
/// ```
/// # use beni::prelude::*;
/// # use beni::{method, typed_data, Error, Mrb, RClass};
/// # #[beni::wrap(class = "Point")]
/// # #[derive(Debug)]
/// # struct Point(i32);
/// # fn register(mrb: &Mrb, class: RClass) -> Result<(), Error> {
/// class.define_method(mrb, c"inspect", method!(<Point as typed_data::Inspect>::inspect, 0))?;
/// # Ok(())
/// # }
/// ```
pub trait Inspect {
    /// The receiver's `Debug` rendering.
    fn inspect(mrb: &Mrb, rb_self: &Self) -> String;
}

impl<T: core::fmt::Debug> Inspect for T {
    fn inspect(_mrb: &Mrb, rb_self: &Self) -> String {
        format!("{rb_self:?}")
    }
}

/// The payload of `val` as a `T`, or the `TypeError` mruby's own
/// `mrb_data_check_type` raises for a value that is no data object,
/// a data object of another data type, or a bare data object.
fn payload<T: TypedData>(val: Value, mrb: &Mrb) -> Result<*const T, Error> {
    let ty = T::data_type().as_raw();
    // SAFETY: `mrb` is alive and `val` is from the same VM;
    // `mrb_data_check_get_ptr` returns NULL unless `val` carries `ty`.
    let ptr = unsafe { sys::mrb_data_check_get_ptr(mrb.as_ptr(), val.as_raw(), ty) };
    if !ptr.is_null() {
        return Ok(ptr as *const T);
    }
    mrb.protect_unit(|mrb| {
        // SAFETY: `mrb` is alive inside the protect frame; the check
        // raises the mismatch's `TypeError`, caught by `protect`.
        unsafe { sys::mrb_data_check_type(mrb.as_ptr(), val.as_raw(), ty) };
    })?;
    // A data object of `T`'s data type whose payload is NULL is a bare
    // data object the check lets through; it is uninitialized all the same.
    Err(crate::try_convert::type_error(
        mrb,
        &format!(
            "uninitialized {} (expected {})",
            val.classname(mrb),
            T::data_type().name()
        ),
    ))
}

impl FromValue for RTypedData {
    #[inline]
    fn from_value(value: Value) -> Option<Self> {
        (value.tag() == sys::MRB_TT_CDATA).then_some(RTypedData(value))
    }
}

impl TryConvert for RTypedData {
    fn try_convert(val: Value, mrb: &Mrb) -> Result<Self, Error> {
        if val.tag() == sys::MRB_TT_CDATA {
            return Ok(RTypedData(val));
        }
        mrb.protect_unit(|mrb| {
            // SAFETY: `mrb` is alive inside the protect frame; a
            // non-data object raises mruby's own `TypeError`, caught by
            // `protect`.
            unsafe { sys::mrb_check_type(mrb.as_ptr(), val.as_raw(), sys::MRB_TT_CDATA) };
        })?;
        unreachable!("mrb_check_type raises for every value that is no data object")
    }
}

impl<T: TypedData> TryConvert for &T {
    fn try_convert(val: Value, mrb: &Mrb) -> Result<Self, Error> {
        // SAFETY: the payload lives while its data object stays reachable,
        // which the consumer upholds under the GC validity rule, as for
        // magnus's unconstrained typed-data reference.
        payload(val, mrb).map(|ptr| unsafe { &*ptr })
    }
}

impl<T: TypedData> TryConvert for Obj<T> {
    fn try_convert(val: Value, mrb: &Mrb) -> Result<Self, Error> {
        payload::<T>(val, mrb)?;
        Ok(Self::from_inner(RTypedData(val)))
    }
}

impl IntoValue for RTypedData {
    #[inline]
    fn into_value(self, _mrb: &Mrb) -> Value {
        self.0
    }
}

impl<T: TypedData> IntoValue for Obj<T> {
    #[inline]
    fn into_value(self, _mrb: &Mrb) -> Value {
        self.inner.0
    }
}

impl<T: TypedData> IntoValue for T {
    #[inline]
    fn into_value(self, mrb: &Mrb) -> Value {
        mrb.wrap(self).0
    }
}

impl ReprValue for RTypedData {
    #[inline]
    fn as_value(self) -> Value {
        self.0
    }
}

impl crate::value::private::ReprValue for RTypedData {
    #[inline]
    unsafe fn from_value_unchecked(v: Value) -> Self {
        Self(v)
    }

    const VALUE_LAYOUT: bool = true;
}
