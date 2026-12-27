//! The classes `TypedData` and `InlineStruct` types are registered with
//! in this interpreter.
//!
//! A type implemented by `#[beni::wrap]`, `#[derive(TypedData)]`, or
//! `#[derive(InlineStruct)]` names each class by path — the type's own
//! `class` or an enum variant's — beside a `Lazy` that holds it. The path
//! resolves once, when the embedder registers the type's classes, and
//! every later naming reads the class the `Lazy` holds, so a
//! constant a Ruby program binds over that path reaches no wrap. The
//! classes inline-struct types own are held beside them in a `Lazy` of
//! the crate's own.
//!
//! A read checks a symbol and reads a global, then indexes an Array or
//! scans class and type pairs compared by pointer: none allocates,
//! raises, or dispatches, so a read runs no Ruby a program could define
//! and needs no protect frame.

use crate::value::Lazy;
use crate::{sys::AsRawValue, Class, Error, Mrb, RArray, RClass, ReprValue, TryConvert, Value};
use beni_sys as sys;
use core::ffi::CStr;

/// The inline-struct type each class belongs to, as pairs `[class, tag, …]`.
static INLINE_TYPES: Lazy<RArray> = Lazy::new(|mrb| mrb.hidden_ary_new());

impl Mrb {
    /// Resolve `path` from `Object`, make the class it names a data class
    /// with its default allocator undefined, and set it as what `registered`
    /// holds in this interpreter. The `TypedData` macros register each
    /// class they name through it.
    ///
    /// Each segment of `path` is fetched as a constant of the segment
    /// before it, the first as a constant of `Object`, so
    /// `c"Outer::Inner"` names a nested class. Surfaces an `Err` when a
    /// segment resolves to no constant, when the path resolves to a
    /// value that is not a class, or when that class cannot be a
    /// data class.
    #[doc(hidden)]
    pub fn register_class(
        &self,
        registered: &Lazy<RClass>,
        path: &'static CStr,
    ) -> Result<RClass, Error> {
        let resolved = self.prepare_class(path, |class| class.set_instance_data_tt(self))?;
        Lazy::set(registered, self, resolved);
        Ok(resolved)
    }

    /// As `register_class`, making the instances of the class `path`
    /// names inline structs of `T` rather than data objects. The
    /// `InlineStruct` macros register the class they name through it.
    #[doc(hidden)]
    pub fn register_inline_class<T: crate::InlineStruct>(
        &self,
        registered: &Lazy<RClass>,
        path: &'static CStr,
    ) -> Result<RClass, Error> {
        let resolved = self.prepare_class(path, |class| class.set_instance_inline_tt::<T>(self))?;
        Lazy::set(registered, self, resolved);
        Ok(resolved)
    }

    /// Record `class` as belonging to the inline-struct type
    /// whose descriptor sits at `tag`, unless it already does.
    pub(crate) fn register_inline_type(&self, class: RClass, tag: *const ()) -> Result<(), Error> {
        if self.inline_type_tag(class) == Some(tag) {
            return Ok(());
        }
        self.push_pair(self.get_inner(&INLINE_TYPES), class, tag)
    }

    /// Append the pair `class, tag` to `pairs`.
    fn push_pair(&self, pairs: RArray, class: RClass, tag: *const ()) -> Result<(), Error> {
        pairs.push(self, class.as_value())?;
        // SAFETY: `mrb_cptr_value` only boxes the address; the tag is a
        // `'static` descriptor's, so it outlives the interpreter.
        let boxed = unsafe { sys::mrb_cptr_value(self.as_ptr(), tag.cast_mut().cast()) };
        pairs.push(self, Value::from_raw_unchecked(boxed))
    }

    /// The tag of the inline-struct type `class` belongs to: the one
    /// held for the nearest class in its ancestry the record holds, read
    /// by pointer identity alone, so no Ruby a program defines runs.
    pub(crate) fn inline_type_tag(&self, class: RClass) -> Option<*const ()> {
        let types = Lazy::try_get_inner(&INLINE_TYPES, self)?;
        let mut current = class.as_internal();
        while !current.is_null() {
            // SAFETY: `current` walks the live superclass chain of a
            // class from this interpreter.
            let raw = unsafe { &*current };
            if raw.tt() != sys::MRB_TT_ICLASS {
                if let Some(tag) = type_tag_of(types, current) {
                    return Some(tag);
                }
            }
            current = raw.super_;
        }
        None
    }

    fn prepare_class(
        &self,
        path: &'static CStr,
        set_layout: impl FnOnce(RClass) -> Result<(), Error>,
    ) -> Result<RClass, Error> {
        let class = self.resolve_class(path)?;
        set_layout(class)?;
        class.undef_default_alloc_func(self);
        Ok(class)
    }

    /// The class `path` names, each segment fetched as a constant of
    /// the one before it, starting from `Object`, and rejected as any
    /// constant name Ruby could not write is.
    fn resolve_class(&self, path: &'static CStr) -> Result<RClass, Error> {
        let mut named = self.class_object().as_value();
        for segment in segments(path.to_bytes()) {
            let name = crate::symbol::IdType::Const.intern(self, segment)?;
            named = named.fetch_const(self, name)?;
        }
        RClass::try_convert(named, self)
    }
}

/// The tag `types` holds for `class`, compared by class pointer.
fn type_tag_of(types: RArray, class: *mut sys::RClass) -> Option<*const ()> {
    pairs(types).find_map(|(held, tag)| {
        // SAFETY: the record holds a class at every even index.
        let held = unsafe { sys::mrb_obj_ptr_func(held.as_raw()) } as *mut sys::RClass;
        (held == class).then_some(tag)
    })
}

/// Each `class, tag` pair a record array holds, the class as its value
/// and the tag unboxed. The record keeps every entry reachable, so the
/// reads take no arena slot.
fn pairs(array: RArray) -> impl Iterator<Item = (Value, *const ())> {
    // SAFETY: the record keeps every entry reachable.
    let entry = move |index: usize| unsafe { array.entry_unprotected(index) };
    (0..array.len() / 2).map(move |pair| {
        // SAFETY: the record pairs every class with the C pointer
        // `push_pair` boxed for it.
        let tag = unsafe { sys::mrb_cptr_func(entry(pair * 2 + 1).as_raw()) } as *const ();
        (entry(pair * 2), tag)
    })
}

/// The `::`-separated segments of a constant path. A path holding an
/// empty segment yields it, and the fetch of a name nothing is bound
/// under reports it.
fn segments(path: &'static [u8]) -> impl Iterator<Item = &'static [u8]> {
    let mut rest = Some(path);
    core::iter::from_fn(move || {
        let current = rest?;
        match current.windows(2).position(|pair| pair == b"::") {
            Some(at) => {
                rest = Some(&current[at + 2..]);
                Some(&current[..at])
            }
            None => {
                rest = None;
                Some(current)
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::segments;

    #[test]
    fn a_path_splits_at_each_separator() {
        let split = |path| segments(path).collect::<Vec<_>>();

        assert_eq!(split(b"Point"), [b"Point".as_slice()]);
        assert_eq!(
            split(b"Outer::Inner"),
            [b"Outer".as_slice(), b"Inner".as_slice()]
        );
        assert_eq!(
            split(b"Outer::"),
            [b"Outer".as_slice(), b"".as_slice()],
            "a trailing separator leaves a segment no constant is bound under"
        );
    }
}
