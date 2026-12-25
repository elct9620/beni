//! Top-level module / class registration and global-state access
//! on `Mrb`.
//!
//! Inherent methods that work against the Object root or the global
//! variable table:
//!
//!   * `mrb_define_module` / `mrb_define_class` — register a new
//!     module or class at top level.
//!   * `mrb_module_new` — create an anonymous module, bound to no
//!     constant name.
//!   * `mrb_class_get` / `mrb_module_get` — look one up by name.
//!   * `mrb_exc_get_id` — look up a built-in exception class by name.
//!   * `define_global_function` — register a module function of
//!     `Kernel`.
//!   * `define_global_const` — bind a top-level constant.
//!   * `mrb_gv_set` / `mrb_gv_get` — assign or read a Ruby `$global`.
//!
//! A constant key is a name Ruby could write as one, or the operation
//! surfaces mruby's `NameError` for it and a predicate answers `false`;
//! a global key without `$` names the global with one.
//!
//! Class and module definitions and lookups run inside
//! exception protection so an mruby raise surfaces as
//! `Err(Error::Exception)` — the same contract as the `Module`
//! trait, whose nested-namespace counterparts (`define_class` /
//! `define_module` / `class_get` on a handle) live on
//! `crate::RClass` / `crate::RModule`. Global variable access is a
//! plain table operation that raises nothing; only converting the value
//! read can fail.

use crate::{
    sys::AsRawValue, Class, Error, ExceptionClass, IntoId, Module, Mrb, RClass, RModule, ReprValue,
    TryConvert, TryIntoValue, Value,
};
use beni_sys as sys;

impl Mrb {
    /// `mrb_define_module_id(mrb, name)` — return the module named
    /// `name`, defining it at top level if not already present. The
    /// name is a symbol-or-name key (`IntoId`). mruby rejects a
    /// same-named constant that is not a module.
    #[inline]
    pub fn define_module<K: IntoId>(&self, name: K) -> Result<RModule, Error> {
        let sym = crate::symbol::key(self, crate::symbol::Namespace::Const, name)?.to_raw();
        self.protect(|mrb| {
            // SAFETY: `mrb` is alive inside the protect frame;
            // `sym` was interned against the same VM.
            RModule::from_raw_unchecked(unsafe { sys::mrb_define_module_id(mrb.as_ptr(), sym) })
        })
    }

    /// `mrb_define_class_id(mrb, name, super_)` — define (or fetch) a
    /// top-level class named `name` inheriting from `super_`. The name is
    /// a symbol-or-name key (`IntoId`). A name already bound at the top
    /// level yields that ordinary class itself when `super_` is its
    /// superclass, prepended modules and all, and a `TypeError` for
    /// anything else bound there.
    #[inline]
    pub fn define_class<K: IntoId>(&self, name: K, super_: RClass) -> Result<RClass, Error> {
        let sym = crate::symbol::key(self, crate::symbol::Namespace::Const, name)?;
        if let Some(bound) =
            crate::class::reopen_class(self, self.class_object().as_internal(), sym, super_)
        {
            return bound;
        }
        self.protect(|mrb| {
            // SAFETY: as `define_module`; `super_` was produced by
            // the same VM.
            RClass::from_raw_unchecked(unsafe {
                sys::mrb_define_class_id(mrb.as_ptr(), sym.to_raw(), super_.as_internal())
            })
        })
    }

    /// Define (or fetch) the top-level exception class named `name`
    /// descending from `superclass`, yielding it as an `ExceptionClass`.
    /// Mirrors magnus's `define_error`. The name is a symbol-or-name key
    /// (`IntoId`), and a name already bound resolves as
    /// `Mrb::define_class` resolves it.
    #[inline]
    pub fn define_error<K: IntoId>(
        &self,
        name: K,
        superclass: ExceptionClass,
    ) -> Result<ExceptionClass, Error> {
        // A class defined or fetched under an exception-class superclass
        // descends from it, so it is an exception class too.
        self.define_class(name, superclass.as_r_class())
            .map(ExceptionClass::from_descendant_unchecked)
    }

    /// `mrb_module_new(mrb)` — create an anonymous module, bound to no
    /// constant. The module gains a name only when later bound to a
    /// constant. Allocation alone never raises.
    #[inline]
    pub fn module_new(&self) -> RModule {
        // SAFETY: `self` is alive by the borrow; the allocation
        // happens against the same VM.
        RModule::from_raw_unchecked(unsafe { sys::mrb_module_new(self.as_ptr()) })
    }

    /// `mrb_class_get_id(mrb, name)` — fetch the top-level class named
    /// `name`. The name is a symbol-or-name key (`IntoId`). mruby
    /// raises `NameError` when the constant is missing and `TypeError`
    /// when it is not a class (`mrb_class_get_id`,
    /// `vendor/mruby/src/class.c`), so the lookup is fallible by contract.
    #[inline]
    pub fn class_get<K: IntoId>(&self, name: K) -> Result<RClass, Error> {
        let sym = crate::symbol::key(self, crate::symbol::Namespace::Const, name)?.to_raw();
        self.protect(|mrb| {
            // SAFETY: as `define_module`.
            RClass::from_raw_unchecked(unsafe { sys::mrb_class_get_id(mrb.as_ptr(), sym) })
        })
    }

    /// `mrb_exc_get_id(mrb, name)` — fetch the built-in exception
    /// class named `name` as an `ExceptionClass`. The name is a
    /// symbol-or-name key (`IntoId`). mruby raises when the constant is
    /// missing, is not a class, or is a class that is not `Exception` or
    /// a class descending from it (`mrb_exc_get_id`,
    /// `vendor/mruby/src/class.c`), so the lookup is fallible by contract.
    /// This is the typed path to a built-in exception class —
    /// `RuntimeError`, `ArgumentError`, `TypeError` — for raising from
    /// registered code.
    #[inline]
    pub fn exc_get<K: IntoId>(&self, name: K) -> Result<ExceptionClass, Error> {
        let sym = crate::symbol::key(self, crate::symbol::Namespace::Const, name)?.to_raw();
        self.protect(|mrb| {
            // SAFETY: as `define_module`.
            let class = unsafe { sys::mrb_exc_get_id(mrb.as_ptr(), sym) };
            // `mrb_exc_get_id` returns only a class whose ancestry reaches
            // `Exception`, which is what makes it an exception class.
            ExceptionClass::from_raw_unchecked(class)
        })
    }

    /// `mrb_module_get_id(mrb, name)` — fetch the top-level module
    /// named `name`. The name is a symbol-or-name key (`IntoId`).
    /// mruby raises `NameError` when the constant is missing and
    /// `TypeError` when it is not a module (`mrb_module_get_id`,
    /// `vendor/mruby/src/class.c`), so the lookup is fallible by contract.
    #[inline]
    pub fn module_get<K: IntoId>(&self, name: K) -> Result<RModule, Error> {
        let sym = crate::symbol::key(self, crate::symbol::Namespace::Const, name)?.to_raw();
        self.protect(|mrb| {
            // SAFETY: as `define_module`.
            RModule::from_raw_unchecked(unsafe { sys::mrb_module_get_id(mrb.as_ptr(), sym) })
        })
    }

    /// Register `method` as a global function: a module function of
    /// `Kernel`, callable bare from any receiver. Mirrors magnus's
    /// `Ruby::define_global_function`; the aspec derivation and rejection
    /// contract match `Module::define_method`.
    #[inline]
    pub fn define_global_function<K: IntoId>(
        &self,
        name: K,
        method: crate::MethodDef,
    ) -> Result<(), Error> {
        self.module_kernel()
            .define_module_function(self, name, method)
    }

    /// Bind a top-level constant: a constant assignment on `Object`, as
    /// magnus's `define_global_const` binds through CRuby's `rb_const_set`.
    /// Reachable as `name` and as `Object::name`; surfaces an `Err` when
    /// `Object` is frozen or its `const_added` hook raises.
    #[inline]
    pub fn define_global_const<K: IntoId, U: crate::TryIntoValue>(
        &self,
        name: K,
        val: U,
    ) -> Result<(), Error> {
        self.class_object().const_set(self, name, val)
    }

    /// `mrb_gv_set(mrb, sym, val)` — assign the global variable named
    /// by a symbol-or-name key (`IntoId`), `$` prefixed when it lacks
    /// one, as CRuby's `rb_gv_set`. Its `Err` is the key's, the value's
    /// conversion's, or, from mruby 4.1, the raise of a virtual global's
    /// setter, such as mruby-regexp's `$~` refusing anything but a
    /// `MatchData` (`mrb_gv_define_virtual`, `vendor/mruby/src/variable.c`).
    #[inline]
    pub fn gv_set<K: IntoId, T: TryIntoValue>(&self, name: K, val: T) -> Result<(), Error> {
        let sym = crate::symbol::key(self, crate::symbol::Namespace::Gvar, name)?.to_raw();
        let val = val.try_into_value(self)?;
        // From mruby 4.1 a virtual global's setter may raise, so the
        // assignment runs in a protected frame; before it the assignment
        // only stores.
        #[cfg(mruby_gte_4_1)]
        return self.protect_unit(|mrb| {
            // SAFETY: `mrb` is alive inside the protect frame; `val`
            // originates from the same VM.
            unsafe { sys::mrb_gv_set(mrb.as_ptr(), sym, val.as_raw()) };
        });
        #[cfg(mruby_lt_4_1)]
        {
            // SAFETY: `self` is alive; `val` originates from the same VM.
            unsafe { sys::mrb_gv_set(self.as_ptr(), sym, val.as_raw()) };
            Ok(())
        }
    }

    /// `mrb_gv_get(mrb, sym)` — read the global variable named by a
    /// symbol-or-name key (`IntoId`), `$` prefixed when it lacks one, as
    /// CRuby's `rb_gv_get`; an unset global reads as nil, as
    /// does a key too long to name a symbol. The read happens at call
    /// time, so a reassigned global yields its current value. The value
    /// converts to `T`, a value `T` rejects surfacing as `Err`. From
    /// mruby 4.1 a virtual global answers through its getter, whose
    /// raise surfaces as `Err` too.
    #[inline]
    pub fn gv_get<K: IntoId, T: TryConvert>(&self, name: K) -> Result<T, Error> {
        let v = match crate::symbol::key(self, crate::symbol::Namespace::Gvar, name) {
            Ok(id) => self.read_global(id)?,
            Err(_) => crate::value::qnil().as_value(),
        };
        T::try_convert(v, self)
    }

    #[cfg(mruby_lt_4_1)]
    fn read_global(&self, id: crate::Id) -> Result<Value, Error> {
        // SAFETY: `self` is alive; the id was interned against it, and a
        // global read before mruby 4.1 only looks the table up.
        Ok(self.gc_protect(Value::from_raw_unchecked(unsafe {
            sys::mrb_gv_get(self.as_ptr(), id.to_raw())
        })))
    }

    #[cfg(mruby_gte_4_1)]
    fn read_global(&self, id: crate::Id) -> Result<Value, Error> {
        self.protect(|mrb| {
            // SAFETY: `mrb` is alive inside the protect frame; the id was
            // interned against it. A virtual global's getter may raise,
            // caught by `protect`.
            Value::from_raw_unchecked(unsafe { sys::mrb_gv_get(mrb.as_ptr(), id.to_raw()) })
        })
    }

    /// `mrb_gv_define_virtual(mrb, sym, get, set)` — back the global
    /// variable named by a symbol-or-name key (`IntoId`), `$` prefixed
    /// when it lacks one, with a getter and a setter, from mruby 4.1:
    /// every read, Ruby's and `gv_get`'s, answers through the getter, and
    /// every assignment goes to the setter instead of being stored. It
    /// replaces any global or virtual global of the name, and `gv_remove`
    /// removes it. Both are required, mruby calling the setter on every
    /// assignment, so a read-only global's setter answers `Err`. Its
    /// `Err` is the key's. magnus offers no counterpart to CRuby's
    /// `rb_define_virtual_variable`.
    #[cfg(mruby_gte_4_1)]
    pub fn gv_define_virtual<K: IntoId>(
        &self,
        name: K,
        getter: crate::method::GvGetter,
        setter: crate::method::GvSetter,
    ) -> Result<(), Error> {
        let sym = crate::symbol::key(self, crate::symbol::Namespace::Gvar, name)?.to_raw();
        // SAFETY: `self` is alive; `sym` was interned against it. The
        // definition allocates the hook's holder and stores it in the
        // globals table, raising nothing but the out-of-memory error
        // every allocation can.
        unsafe { sys::mrb_gv_define_virtual(self.as_ptr(), sym, Some(getter.0), Some(setter.0)) };
        Ok(())
    }

    /// `mrb_gv_remove(mrb, sym)` — remove the global variable named by a
    /// symbol-or-name key (`IntoId`), `$` prefixed when it lacks one.
    /// Removing an unset global is a
    /// no-op, as is a key too long to name a symbol; neither case
    /// raises. The global reads as nil afterwards, the same as one never
    /// set.
    #[inline]
    pub fn gv_remove<K: IntoId>(&self, name: K) {
        let Ok(sym) =
            crate::symbol::key(self, crate::symbol::Namespace::Gvar, name).map(crate::Id::to_raw)
        else {
            return;
        };
        // SAFETY: `self` is alive; `sym` was interned against it.
        // `mrb_gv_remove` deletes the entry and does not raise.
        unsafe { sys::mrb_gv_remove(self.as_ptr(), sym) };
    }
}
