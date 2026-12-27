//! `Lazy`: a value a `static` names, computed once in each interpreter.
//!
//! magnus's `Lazy` holds one value for the process and roots it forever.
//! mruby runs many interpreters in a process and releases a root with its
//! state, so the `static` here holds only an index, assigned once per
//! process, and each interpreter keeps the value at that index in its own
//! record — an Array no Ruby program can read or write: it sits under a
//! global whose name carries no `$`, and it carries no class, so
//! `ObjectSpace` passes over it. An unset entry holds undef, a value no
//! computed handle can be. An interpreter beni opened also keeps the
//! record in its extra data once found, so later reads skip the global lookup.

use crate::value::InnerValue;
use crate::{FromValue as _, Mrb, Qundef, RArray, ReprValue, Value};
use beni_sys as sys;
use core::sync::atomic::{AtomicU32, Ordering};

/// The global holding this interpreter's lazy values.
const RECORD_GLOBAL: &core::ffi::CStr = c"beni_lazy";

/// The next index a `Lazy` takes, shared by every `Lazy` in the process.
static NEXT_INDEX: AtomicU32 = AtomicU32::new(0);

/// A value a `static` names, computed by `func` from the interpreter the
/// first time that interpreter asks for it and held for that
/// interpreter's lifetime. Mirrors magnus's `value::Lazy`, holding one
/// value in each interpreter rather than one for the process, since an
/// mruby process runs many interpreters and releases a root with its
/// state.
///
/// ```
/// use beni::value::Lazy;
/// use beni::{Mrb, RString};
///
/// static GREETING: Lazy<RString> = Lazy::new(|mrb| mrb.str_new(b"hello").unwrap());
///
/// let mrb = Mrb::open().unwrap();
/// assert_eq!(mrb.get_inner(&GREETING).to_string(&mrb).unwrap(), "hello");
/// ```
pub struct Lazy<T> {
    func: fn(&Mrb) -> T,
    /// The index plus one, or zero before the first use assigns it.
    index: AtomicU32,
}

impl<T: ReprValue> Lazy<T> {
    /// A `Lazy` computing its value with `func`. Mirrors magnus's
    /// `Lazy::new`.
    pub const fn new(func: fn(&Mrb) -> T) -> Self {
        Self {
            func,
            index: AtomicU32::new(0),
        }
    }

    /// Compute and hold the value in `mrb` now, when it holds none yet.
    /// Mirrors magnus's `Lazy::force`.
    pub fn force(this: &Self, mrb: &Mrb) {
        mrb.get_inner(this);
    }

    /// The value `mrb` holds, or `None` when it holds none yet; computes
    /// nothing. Mirrors magnus's `Lazy::try_get_inner`, reading the
    /// interpreter that holds the value.
    pub fn try_get_inner(this: &Self, mrb: &Mrb) -> Option<T> {
        let value = mrb.lazy_entry(this.index())?;
        // SAFETY: a held entry holds the value this `Lazy` computed or was
        // given, a `T`.
        Some(unsafe { <T as crate::value::private::ReprValue>::from_value_unchecked(value) })
    }

    /// Set the value `mrb` holds, in place of whatever it held.
    pub(crate) fn set(this: &Self, mrb: &Mrb, value: T) {
        mrb.set_lazy_entry(this.index(), value.as_value());
    }

    fn index(&self) -> usize {
        let index = self.index.load(Ordering::Acquire);
        if index != 0 {
            return index as usize - 1;
        }
        let next = NEXT_INDEX.fetch_add(1, Ordering::Relaxed) + 1;
        match self
            .index
            .compare_exchange(0, next, Ordering::AcqRel, Ordering::Acquire)
        {
            Ok(_) => next as usize - 1,
            Err(current) => current as usize - 1,
        }
    }
}

impl<T: ReprValue> InnerValue for &Lazy<T> {
    type Value = T;

    fn get_inner_with(self, mrb: &Mrb) -> T {
        if let Some(value) = Lazy::try_get_inner(self, mrb) {
            return value;
        }
        let value = (self.func)(mrb);
        Lazy::set(self, mrb, value);
        value
    }
}

impl Mrb {
    /// The handle `wrapper` stands for in this interpreter: for a `Lazy`,
    /// the value it names, computed and held first when this interpreter
    /// holds none; for an `Opaque`, the handle it carries. Mirrors
    /// magnus's `Ruby::get_inner`.
    #[inline]
    pub fn get_inner<T: ReprValue>(&self, wrapper: impl InnerValue<Value = T>) -> T {
        wrapper.get_inner_with(self)
    }

    fn lazy_entry(&self, index: usize) -> Option<Value> {
        let record = self.lazy_record()?;
        if index >= record.len() {
            return None;
        }
        // SAFETY: the record, held under its global for the interpreter's
        // lifetime, keeps every value it holds reachable.
        let value = unsafe { record.entry_unprotected(index) };
        Qundef::from_value(value).is_none().then_some(value)
    }

    fn set_lazy_entry(&self, index: usize, value: Value) {
        let record = self.lazy_record().unwrap_or_else(|| {
            let record = self.hidden_ary_new();
            let name = self
                .intern_static(RECORD_GLOBAL)
                .expect("interning a short static name only allocates");
            // SAFETY: `self` is alive and `record` belongs to it. The
            // global's name lacks `$`, which the typed `gv_set` would
            // prefix: no Ruby program and no typed operation reaches it.
            unsafe { sys::mrb_gv_set(self.as_ptr(), name.to_raw(), record.as_value().0) };
            record
        });
        // SAFETY: the record no Ruby program reaches holds it, and a read
        // returns `None` for it.
        let unset = unsafe { crate::value::qundef().as_value() };
        while record.len() < index {
            record
                .push(self, unset)
                .expect("the record no Ruby program reaches is never frozen");
        }
        record
            .store(self, index as isize, value)
            .expect("the record no Ruby program reaches is never frozen");
    }

    fn lazy_record(&self) -> Option<RArray> {
        let extra = self.extra_data();
        if let Some(record) = extra.and_then(|extra| extra.lazy_record.get()) {
            return Some(record);
        }
        let name = self.check_id(RECORD_GLOBAL.to_bytes())?;
        // SAFETY: `self` is alive. The record's name carries no `$`, so no
        // Ruby program names it and only beni sets it: the read only looks
        // the table up.
        let record = unsafe { sys::mrb_gv_get(self.as_ptr(), name.to_raw()) };
        let record = RArray::from_value(Value::from_raw_unchecked(record))?;
        if let Some(extra) = extra {
            extra.lazy_record.set(Some(record));
        }
        Some(record)
    }
}
