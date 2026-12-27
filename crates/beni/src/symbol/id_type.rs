//! What a name key names — an instance, class, or global variable, or a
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
//! fields and nameless ids, so magnus's `IntoId` checks nothing; here a key
//! reaches a variable or constant only under a name its id type allows. The
//! rules are those mruby's reflection applies (`mrb_iv_name_sym_p`,
//! `vendor/mruby/src/variable.c`; `cv_name_p`,
//! `vendor/mruby/mrbgems/mruby-metaprog/src/metaprog.c`; `mrb_const_name_p`,
//! `vendor/mruby/src/class.c`), and a global name without `$` keys the
//! `$`-prefixed one, as CRuby's `rb_gv_get` does. A data object's instance
//! variables are the exception: mruby's data type has no mark hook, so its
//! hidden ones keep what its payload holds, where magnus's payload marks.

use super::IntoId;
use crate::{Error, Id, Mrb};
use beni_sys as sys;
use core::ffi::CStr;

/// What a name key names, as CRuby's `id_type` tells names apart.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum IdType {
    Ivar,
    Cvar,
    Const,
    Gvar,
}

/// What only this crate can produce, so `IntoId::into_id_of` has no
/// override outside it and every key passes its check.
pub struct Sealed(pub(super) ());

impl IdType {
    /// The id the name `bytes` spells keys as this id type, interned.
    /// A rejected name is interned too, so the `NameError` can name it,
    /// and a name too long to intern surfaces that `Err` first.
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
                return (!tail.iter().all(|&c| identifier(c))).then_some(CONST_MESSAGE);
            }
            (Self::Ivar, _) => return Some(IVAR_MESSAGE),
            (Self::Cvar, _) => return Some(CVAR_MESSAGE),
            (Self::Const, _) => return Some(CONST_MESSAGE),
            (Self::Gvar, _) => return None,
        };
        let allowed = tail.first().is_some_and(|c| !c.is_ascii_digit())
            && tail.iter().all(|&c| identifier(c));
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
fn identifier(c: u8) -> bool {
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

/// The id a key checked once for one id type carries, keying that id type
/// with no check repeating and any other as a plain `Id`.
macro_rules! checked_key {
    ($(#[$doc:meta])* $key:ident, $id_type:ident) => {
        $(#[$doc])*
        #[repr(transparent)]
        #[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
        pub struct $key(Id);

        impl From<$key> for Id {
            #[inline]
            fn from(key: $key) -> Self {
                key.0
            }
        }

        impl IntoId for $key {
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

checked_key!(
    /// An instance-variable name checked once, so the instance-variable
    /// operations it keys repeat no check.
    IvarId,
    Ivar
);
checked_key!(
    /// A class-variable name checked once, so the class-variable
    /// operations it keys repeat no check.
    CvarId,
    Cvar
);
checked_key!(
    /// A constant name checked once, so the constant operations it keys
    /// repeat no check.
    ConstId,
    Const
);
checked_key!(
    /// A global-variable name resolved once to its `$`-prefixed id, so
    /// the global-variable operations it keys repeat no lookup.
    GvarId,
    Gvar
);

impl IvarId {
    /// Check `name` as an instance-variable name, surfacing the
    /// `NameError` an instance-variable operation would.
    #[inline]
    pub fn new<K: IntoId>(mrb: &Mrb, name: K) -> Result<Self, Error> {
        name.into_id_of(mrb, IdType::Ivar, Sealed(())).map(Self)
    }
}

impl CvarId {
    /// Check `name` as a class-variable name, surfacing the `NameError`
    /// a class-variable operation would.
    #[inline]
    pub fn new<K: IntoId>(mrb: &Mrb, name: K) -> Result<Self, Error> {
        name.into_id_of(mrb, IdType::Cvar, Sealed(())).map(Self)
    }
}

impl ConstId {
    /// Check `name` as a constant name, surfacing the `NameError` a
    /// constant operation would.
    #[inline]
    pub fn new<K: IntoId>(mrb: &Mrb, name: K) -> Result<Self, Error> {
        name.into_id_of(mrb, IdType::Const, Sealed(())).map(Self)
    }
}

impl GvarId {
    /// Resolve `name` to the global it keys, `$` prefixed when it lacks
    /// one.
    #[inline]
    pub fn new<K: IntoId>(mrb: &Mrb, name: K) -> Result<Self, Error> {
        name.into_id_of(mrb, IdType::Gvar, Sealed(())).map(Self)
    }
}

/// The id `name` keys as `id_type`, for the crate's name-keyed operations.
#[inline]
pub(crate) fn key<K: IntoId>(mrb: &Mrb, id_type: IdType, name: K) -> Result<Id, Error> {
    name.into_id_of(mrb, id_type, Sealed(()))
}
