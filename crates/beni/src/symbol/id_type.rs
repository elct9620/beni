//! What a name refers to — an instance, class, or global variable, or a
//! constant — and the names each allows.
//!
//! mruby and beni keep state their code reads back unchecked under names no
//! Ruby program can write: a singleton class's `__attached__`, which class,
//! constant, and class-variable tables share and mruby reads as a class
//! pointer with no type check (`mrb_mod_cv_get`,
//! `vendor/mruby/src/variable.c`), the proc a method object or a binding
//! holds (`_proc`, `vendor/mruby/mrbgems/mruby-method/src/method.c`; `proc`,
//! `vendor/mruby/mrbgems/mruby-binding/src/binding.c`), beni's own record of
//! lazy values, and before mruby 4.1 the global holding the root table
//! (`_gc_root_`, `vendor/mruby/src/gc.c`). CRuby keeps such state in struct
//! fields and nameless ids, so magnus's `IntoId` checks nothing; here an
//! operation reaches a variable or constant only by a name its id type
//! allows. The rules are those mruby's reflection applies
//! (`mrb_iv_name_sym_p`, `vendor/mruby/src/variable.c`; `cv_name_p`,
//! `vendor/mruby/mrbgems/mruby-metaprog/src/metaprog.c`; `mrb_const_name_p`,
//! `vendor/mruby/src/class.c`), and a global name without `$` names the
//! `$`-prefixed one, as CRuby's `rb_gv_get` does. A data object's instance
//! variables are the exception: mruby's data type has no mark hook, so its
//! hidden ones keep what its payload holds, where magnus's payload marks.

use super::IntoId;
use crate::{Error, Id, Mrb};
use beni_sys as sys;
use core::ffi::CStr;

/// What a name refers to, as CRuby's `id_type` tells names apart.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum IdType {
    Ivar,
    Cvar,
    Const,
    Gvar,
}

/// What only this crate can produce, so `IntoId::into_id_of` has no
/// override outside it and every name passes its check.
pub struct Sealed(pub(super) ());

impl IdType {
    /// The id of the name `bytes` spells, as this id type, interned.
    /// A rejected name is interned too, so the `NameError` can name it,
    /// and a name too long to intern returns that `Err` first.
    pub(crate) fn intern(self, mrb: &Mrb, bytes: &[u8]) -> Result<Id, Error> {
        if self == Self::Gvar {
            return match bytes.first() {
                Some(b'$') => mrb.intern(bytes),
                _ => mrb.intern(&[&b"$"[..], bytes].concat()),
            };
        }
        let id = mrb.intern(bytes)?;
        match self.error_message(bytes) {
            None => Ok(id),
            Some(message) => Err(name_error(mrb, id, message)),
        }
    }

    /// `id` checked for this id type; for a global, the id its
    /// `$`-prefixed name interns to when it lacks one.
    pub(crate) fn check(self, mrb: &Mrb, id: Id) -> Result<Id, Error> {
        let name = name_of(mrb, id);
        if self == Self::Gvar {
            return match name.first() {
                Some(b'$') => Ok(id),
                _ => mrb.intern(&[&b"$"[..], name].concat()),
            };
        }
        match self.error_message(name) {
            None => Ok(id),
            Some(message) => Err(name_error(mrb, id, message)),
        }
    }

    /// Whether this id type allows the name `id` spells.
    pub(crate) fn allows(self, mrb: &Mrb, id: Id) -> bool {
        self.error_message(name_of(mrb, id)).is_none()
    }

    /// mruby's `NameError` message for `name` when this id type does
    /// not allow it, or nothing when it does.
    fn error_message(self, name: &[u8]) -> Option<&'static CStr> {
        let (tail, message) = match (self, name) {
            (Self::Ivar, [b'@', tail @ ..]) => (tail, IVAR_MESSAGE),
            (Self::Cvar, [b'@', b'@', tail @ ..]) => (tail, CVAR_MESSAGE),
            (Self::Const, [first, tail @ ..]) if first.is_ascii_uppercase() => {
                return (!tail.iter().all(|&c| is_identchar(c))).then_some(CONST_MESSAGE);
            }
            (Self::Ivar, _) => return Some(IVAR_MESSAGE),
            (Self::Cvar, _) => return Some(CVAR_MESSAGE),
            (Self::Const, _) => return Some(CONST_MESSAGE),
            (Self::Gvar, _) => return None,
        };
        let allowed = tail.first().is_some_and(|c| !c.is_ascii_digit())
            && tail.iter().all(|&c| is_identchar(c));
        (!allowed).then_some(message)
    }
}

const IVAR_MESSAGE: &CStr = c"'%n' is not allowed as an instance variable name";
const CVAR_MESSAGE: &CStr = c"'%n' is not allowed as a class variable name";
const CONST_MESSAGE: &CStr = c"wrong constant name %n";

/// The name `id` spells.
fn name_of(mrb: &Mrb, id: Id) -> &[u8] {
    // SAFETY: `mrb` is live and `id` was interned against it; no caller
    // reads another name before it is done with these bytes.
    unsafe { crate::sys::sym_name_bytes(mrb.as_ptr(), id.to_raw()) }.unwrap_or_default()
}

/// mruby's `identchar`: an ASCII letter or digit, `_`, or a byte outside
/// ASCII.
fn is_identchar(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'_' || !c.is_ascii()
}

/// The `NameError` mruby raises for `id` under `message`, naming it.
fn name_error(mrb: &Mrb, id: Id, message: &CStr) -> Error {
    let raised = mrb.protect_unit(|mrb| {
        // SAFETY: `mrb` is live inside the protect frame, `message` holds
        // one `%n` and `id` is the symbol it formats; `mrb_name_error`
        // raises, which the frame catches.
        unsafe { sys::mrb_name_error(mrb.as_ptr(), id.to_raw(), message.as_ptr(), id.to_raw()) }
    });
    match raised {
        Err(error) => error,
        Ok(()) => unreachable!("mrb_name_error always raises"),
    }
}

/// An `Id` whose name was checked once for one id type: that type takes it
/// with no check repeated, and any other as a plain `Id`.
macro_rules! id_newtype {
    ($(#[$doc:meta])* $name:ident, $id_type:ident) => {
        $(#[$doc])*
        #[repr(transparent)]
        #[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
        pub struct $name(Id);

        impl From<$name> for Id {
            #[inline]
            fn from(id: $name) -> Self {
                id.0
            }
        }

        impl IntoId for $name {
            #[inline]
            fn into_id(self, _mrb: &Mrb) -> Result<Id, Error> {
                Ok(self.0)
            }

            #[inline]
            fn into_id_of(self, mrb: &Mrb, id_type: IdType, _: Sealed) -> Result<Id, Error> {
                if id_type == IdType::$id_type {
                    Ok(self.0)
                } else {
                    id_type.check(mrb, self.0)
                }
            }
        }
    };
}

id_newtype!(
    /// An instance-variable name checked once, so the instance-variable
    /// operations taking it repeat no check.
    IvarId,
    Ivar
);
id_newtype!(
    /// A class-variable name checked once, so the class-variable
    /// operations taking it repeat no check.
    CvarId,
    Cvar
);
id_newtype!(
    /// A constant name checked once, so the constant operations taking
    /// it repeat no check.
    ConstId,
    Const
);
id_newtype!(
    /// A global-variable name resolved once to its `$`-prefixed id, so
    /// the global-variable operations taking it repeat no lookup.
    GvarId,
    Gvar
);

impl IvarId {
    /// Check `name` as an instance-variable name, returning the
    /// `NameError` an instance-variable operation would.
    #[inline]
    pub fn new<T: IntoId>(mrb: &Mrb, name: T) -> Result<Self, Error> {
        id_of(mrb, IdType::Ivar, name).map(Self)
    }
}

impl CvarId {
    /// Check `name` as a class-variable name, returning the `NameError`
    /// a class-variable operation would.
    #[inline]
    pub fn new<T: IntoId>(mrb: &Mrb, name: T) -> Result<Self, Error> {
        id_of(mrb, IdType::Cvar, name).map(Self)
    }
}

impl ConstId {
    /// Check `name` as a constant name, returning the `NameError` a
    /// constant operation would.
    #[inline]
    pub fn new<T: IntoId>(mrb: &Mrb, name: T) -> Result<Self, Error> {
        id_of(mrb, IdType::Const, name).map(Self)
    }
}

impl GvarId {
    /// Resolve `name` to the global it names, `$` prefixed when it lacks
    /// one.
    #[inline]
    pub fn new<T: IntoId>(mrb: &Mrb, name: T) -> Result<Self, Error> {
        id_of(mrb, IdType::Gvar, name).map(Self)
    }
}

/// The id `name` converts into as `id_type`.
#[inline]
pub(crate) fn id_of<T: IntoId>(mrb: &Mrb, id_type: IdType, name: T) -> Result<Id, Error> {
    name.into_id_of(mrb, id_type, Sealed(()))
}
