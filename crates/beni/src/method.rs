//! Exposing Rust functions as mruby methods — beni's mirror of
//! `magnus::method`.
//!
//! ## Mechanism
//!
//! mruby's `mrb_define_method` takes a bare C function pointer with
//! no userdata slot, so a registered Rust function must be reachable
//! from a monomorphic `extern "C"` trampoline. The `method!` and
//! `function!` macros expand one anonymous trampoline per registration
//! site; the trampoline delegates to the matching `MethodN` / `FunctionN`
//! trait, which owns the typed call:
//!
//!   1. read the call-frame arguments — straight from the argument
//!      vector when the call passed no keywords and the count the arity
//!      names, otherwise via `mrb_get_args` (the `"o"` format repeated
//!      per arity) under exception protection. A mismatch comes back as
//!      mruby's `ArgumentError` `Err` before any `TryConvert` conversion
//!      runs,
//!   2. convert the receiver (a method's; a function ignores it), then
//!      each argument, through `TryConvert` — mirroring magnus's typed
//!      `self` — a failed conversion
//!      raises its exception to the Ruby caller **before** the wrapped
//!      function runs,
//!   3. call the function inside `catch_unwind` — a Rust panic is
//!      converted to a `RuntimeError` raised to the Ruby caller
//!      instead of unwinding into mruby's C frames,
//!   4. convert the return value through `ReturnValue`
//!      (`TryIntoValue`, or `Result<TryIntoValue, Error>` for
//!      fallible bodies, whose `Err` or conversion `Err` raises to the
//!      Ruby caller; a `FiberYield`
//!      suspends the running fiber as the trampoline returns).
//!
//! Unlike CRuby, mruby does not split the argv by arity at the C
//! signature — every trampoline is `(mrb_state*, mrb_value) ->
//! mrb_value` — so the arity cannot be recovered from the trampoline's
//! type. Each macro therefore yields a `MethodDef` carrying the
//! trampoline pointer and the arity, and `Module::define_method` derives
//! the mruby aspec from it.
//!
//! Like magnus's macros, they accept function items and
//! non-capturing closures; a capturing closure fails to compile
//! because the expansion nests it inside an `extern "C" fn`.
//!
//! From mruby 4.1, `gv_getter!` and `gv_setter!` expand a trampoline the same
//! way for a virtual global's getter and setter, which mruby also calls
//! without a payload. They return as a Rust-defined proc's body does
//! (`BlockReturn`), so neither yields a fiber.

use crate::{sys::AsRawValue, Error, Mrb, TryConvert, Value};
use beni_sys as sys;

/// Trampoline + arity pair produced by the `method!` and `function!`
/// macros and consumed by the registration calls, which derive the
/// mruby aspec from the arity: a negative arity accepts any arguments,
/// any other requires that many positionals. One held in a `static` is
/// also what `ReprValue::is_func_basic` tests a method against.
#[derive(Copy, Clone)]
pub struct MethodDef {
    pub(crate) func: crate::mrb_func_t,
    pub(crate) arity: i8,
}

impl MethodDef {
    /// Plumbing constructor for the `method!` and `function!` macros —
    /// the macros expand in the consumer's crate, so this must be
    /// reachable, but registrations should always go through a macro.
    #[doc(hidden)]
    pub const fn new(func: crate::mrb_func_t, arity: i8) -> Self {
        Self { func, arity }
    }

    /// The trampoline as mruby's C API takes it.
    pub(crate) fn to_raw_func(self) -> sys::mrb_func_t {
        // SAFETY: `Value` is `#[repr(transparent)]` over
        // `sys::mrb_value` (pinned by
        // `value::tests::value_shares_abi_with_mrb_value`), so
        // `crate::mrb_func_t` and `sys::mrb_func_t` share C ABI and
        // the transmute is a no-op at codegen.
        unsafe { core::mem::transmute(self.func) }
    }
}

/// A virtual global's getter, produced by `gv_getter!` and consumed by
/// `Mrb::gv_define_virtual`. mruby 4.1 calls it without a payload, so
/// it wraps a Rust function that closes over no state.
#[cfg(mruby_gte_4_1)]
#[derive(Copy, Clone)]
pub struct GvGetter(pub(crate) unsafe extern "C" fn(*mut sys::mrb_state) -> sys::mrb_value);

#[cfg(mruby_gte_4_1)]
impl GvGetter {
    /// Plumbing constructor for `gv_getter!`, which expands in the
    /// consumer's crate.
    #[doc(hidden)]
    pub const fn new(func: unsafe extern "C" fn(*mut sys::mrb_state) -> sys::mrb_value) -> Self {
        Self(func)
    }
}

/// A virtual global's setter, produced by `gv_setter!` and consumed by
/// `Mrb::gv_define_virtual`; called, as the getter is, without a payload.
#[cfg(mruby_gte_4_1)]
#[derive(Copy, Clone)]
pub struct GvSetter(pub(crate) unsafe extern "C" fn(*mut sys::mrb_state, sys::mrb_value));

#[cfg(mruby_gte_4_1)]
impl GvSetter {
    /// Plumbing constructor for `gv_setter!`, which expands in the
    /// consumer's crate.
    #[doc(hidden)]
    pub const fn new(func: unsafe extern "C" fn(*mut sys::mrb_state, sys::mrb_value)) -> Self {
        Self(func)
    }
}

/// The typed call of a `gv_getter!` trampoline: run `f` under the panic
/// boundary and return its value, or raise its `Err` to the Ruby code
/// reading the global.
///
/// # Safety
///
/// As `raise_error`: the trampoline frame only.
#[cfg(mruby_gte_4_1)]
#[doc(hidden)]
pub unsafe fn gv_getter_call<F, R>(f: F, mrb: &Mrb) -> sys::mrb_value
where
    F: FnOnce(&Mrb) -> R,
    R: BlockReturn,
{
    // SAFETY: forwarded from the caller's trampoline-frame contract.
    unsafe { handle_error(mrb, || f(mrb).into_block_return(mrb)) }.as_raw()
}

/// The typed call of a `gv_setter!` trampoline: convert the assigned
/// value, run `f` under the panic boundary, and raise a conversion `Err`
/// or `f`'s `Err` to the Ruby code assigning the global.
///
/// # Safety
///
/// As `raise_error`: the trampoline frame only.
#[cfg(mruby_gte_4_1)]
#[doc(hidden)]
pub unsafe fn gv_setter_call<F, T, R>(f: F, mrb: &Mrb, val: sys::mrb_value)
where
    F: FnOnce(&Mrb, T) -> R,
    T: TryConvert,
    R: BlockReturn,
{
    let val = Value::from_raw_unchecked(val);
    // SAFETY: forwarded from the caller's trampoline-frame contract.
    unsafe {
        handle_error(mrb, || {
            f(mrb, T::try_convert(val, mrb)?).into_block_return(mrb)
        });
    }
}

/// The return types of a registered method — magnus's `ReturnValue`.
/// Implemented for every `TryIntoValue` type and for
/// `Result<TryIntoValue, E>` with `E: IntoError` (fallible bodies), the
/// `Err` or a failed conversion raised to the Ruby caller, and with the
/// `fiber` feature for `FiberYield` and its `Result`. Sealed: the set of
/// return kinds is closed.
///
/// ```compile_fail
/// struct Custom;
/// impl beni::method::private::ReturnValue for Custom {
///     fn into_return_value(
///         self,
///         _: &beni::Mrb,
///         _: beni::method::private::TrampolineToken,
///     ) -> Result<beni::Value, beni::Error> {
///         unimplemented!()
///     }
/// }
/// ```
pub trait ReturnValue: private::ReturnValue {}

impl<T> ReturnValue for T where T: private::ReturnValue {}

/// The return types of a Rust-defined proc's body — magnus's `BlockReturn`:
/// a `TryIntoValue` value, or a `Result` of one, its `Err` or a failed
/// conversion raised to the proc's caller. Sealed. A fiber yield is not among them: mruby
/// switches fibers only from a C method's return, and its proc calls pop
/// the call frame without the switch check (the proc-call path of
/// `OP_SEND`, `OP_BLKCALL`, `vendor/mruby/src/vm.c`).
///
/// ```compile_fail
/// fn pause(mrb: &beni::Mrb) -> beni::Proc {
///     mrb.proc_from_fn(|mrb, args, _block| mrb.fiber_yield(args))
/// }
/// ```
pub trait BlockReturn: private::BlockReturn {}

impl<T> BlockReturn for T where T: private::BlockReturn {}

/// The return types of a code fetch hook — magnus's `InitReturn`: nothing,
/// or a `Result` whose `Err` is raised in place of the instruction about
/// to run. Sealed. The `Err` is an `Error` where magnus's is any
/// `IntoError`: the hook runs without the interpreter handle an
/// `IntoError` conversion takes.
#[cfg(mrb_debug_hook)]
pub trait InitReturn: private::InitReturn {}

#[cfg(mrb_debug_hook)]
impl<T> InitReturn for T where T: private::InitReturn {}

pub(crate) mod private {
    use crate::{error::IntoError, Error, Mrb, TryIntoValue, Value};

    /// The projection sealing `InitReturn` to this crate.
    #[cfg(mrb_debug_hook)]
    pub trait InitReturn {
        /// The error to raise in place of the instruction, if any.
        fn into_init_return(self) -> Result<(), Error>;
    }

    #[cfg(mrb_debug_hook)]
    impl InitReturn for () {
        #[inline]
        fn into_init_return(self) -> Result<(), Error> {
            Ok(())
        }
    }

    #[cfg(mrb_debug_hook)]
    impl InitReturn for Result<(), Error> {
        #[inline]
        fn into_init_return(self) -> Result<(), Error> {
            self
        }
    }

    /// Proof that a registration's trampoline is projecting its body's
    /// return. Only this crate makes one, so no caller outside a
    /// trampoline can run a projection — a fiber yield's switches fibers,
    /// which mruby allows only as a method's return.
    pub struct TrampolineToken(pub(super) ());

    /// The projection sealing `ReturnValue` to this crate.
    pub trait ReturnValue {
        /// Project the body's return into the value domain, or the
        /// error the trampoline raises to the Ruby caller.
        fn into_return_value(self, mrb: &Mrb, token: TrampolineToken) -> Result<Value, Error>;
    }

    impl<T, E> ReturnValue for Result<T, E>
    where
        T: TryIntoValue,
        E: IntoError,
    {
        #[inline]
        fn into_return_value(self, mrb: &Mrb, _: TrampolineToken) -> Result<Value, Error> {
            self.map_err(|err| err.into_error(mrb))
                .and_then(|val| val.try_into_value(mrb))
        }
    }

    impl<T> ReturnValue for T
    where
        T: TryIntoValue,
    {
        #[inline]
        fn into_return_value(self, mrb: &Mrb, _: TrampolineToken) -> Result<Value, Error> {
            self.try_into_value(mrb)
        }
    }

    /// The projection sealing `BlockReturn` to this crate.
    pub trait BlockReturn {
        /// Project the body's return into the value domain, or the
        /// error raised to the proc's caller.
        fn into_block_return(self, mrb: &Mrb) -> Result<Value, Error>;
    }

    impl<T> BlockReturn for Result<T, Error>
    where
        T: TryIntoValue,
    {
        #[inline]
        fn into_block_return(self, mrb: &Mrb) -> Result<Value, Error> {
            self.and_then(|val| val.try_into_value(mrb))
        }
    }

    impl<T> BlockReturn for T
    where
        T: TryIntoValue,
    {
        #[inline]
        fn into_block_return(self, mrb: &Mrb) -> Result<Value, Error> {
            self.try_into_value(mrb)
        }
    }
}

/// Convert `err` into a pending mruby exception and long-jump to the
/// Ruby caller. A `Syntax` is wrapped as a `SyntaxError` and a
/// `Panic` as a `RuntimeError`; each message `String` is dropped
/// before the raise, which leaves this frame without returning through
/// it.
///
/// The `SyntaxError` reads `line N: message`, the wording mruby's own
/// compiler produces, so a Ruby caller cannot tell whether the source
/// was compiled through beni or through mruby.
///
/// # Safety
///
/// Only callable from a trampoline frame mruby may unwind out of, with
/// no live Rust values needing `Drop` on the caller's frame.
unsafe fn raise_error(mrb: &Mrb, err: Error) -> ! {
    let exc = match err {
        Error::Exception(exc) => exc,
        Error::Syntax(parse) => {
            let msg = format!("line {}: {}", parse.line(), parse.message());
            let exc = crate::error::core_exception(mrb, c"SyntaxError", &msg);
            drop(msg);
            drop(parse);
            exc
        }
        Error::Panic(msg) => {
            let exc = crate::error::core_exception(mrb, c"RuntimeError", &msg);
            drop(msg);
            exc
        }
    };
    // SAFETY: trampoline frame — forwarded from the caller.
    // `mrb_exc_raise` is declared as never returning and the binding
    // carries that, so it satisfies the diverging signature.
    unsafe { sys::mrb_exc_raise(mrb.as_ptr(), exc.as_raw()) }
}

/// Wrap the conversion + body pipeline in the panic boundary and
/// route any error into a raise — the shared tail of every
/// `call_handle_error` below.
///
/// # Safety
///
/// As `raise_error`: trampoline frame only.
pub(crate) unsafe fn handle_error<F>(mrb: &Mrb, f: F) -> Value
where
    F: FnOnce() -> Result<Value, Error>,
{
    // SAFETY: forwarded from the caller's trampoline-frame contract.
    unsafe { handle_error_with(mrb, f, || ()) }
}

/// As `handle_error`, running `before_raise` once the error is caught
/// and before it is raised.
///
/// # Safety
///
/// As `raise_error`: trampoline frame only, `before_raise` included — it
/// captures nothing that needs `Drop`.
pub(crate) unsafe fn handle_error_with<F, B>(mrb: &Mrb, f: F, before_raise: B) -> Value
where
    F: FnOnce() -> Result<Value, Error>,
    B: FnOnce(),
{
    match crate::sys::catch_unwind_result(f) {
        Ok(value) => value,
        Err(err) => {
            before_raise();
            // SAFETY: forwarded from the caller's trampoline-frame contract.
            unsafe { raise_error(mrb, err) }
        }
    }
}

/// The receiver, passed through once its conversion has run; a
/// function's expansion names no receiver and never calls it.
#[inline(always)]
fn receiver<S>(self_: S) -> S {
    self_
}

/// Generate one fixed-arity trait: the typed call of a registered
/// function of that many positionals, with its receiver converted
/// (`[S]`) or ignored (`[]`). `call_convert_value` owns steps 1–2 and 4
/// of the module-doc pipeline; `call_handle_error` adds the panic
/// boundary and the raise.
macro_rules! define_fixed_arity_trait {
    ($(#[$attr:meta])* $name:ident, [$($s:ident)?] $(, ($arg:ident, $t:ident))*) => {
        $(#[$attr])*
        pub trait $name<$($s,)? $($t,)* Res>
        where
            Self: Sized + Fn(&Mrb $(, $s)? $(, $t)*) -> Res,
            $($s: TryConvert,)?
            $($t: TryConvert,)*
            Res: ReturnValue,
        {
            /// Read and convert the call-frame arguments, run the
            /// wrapped function, and project its return. A failed
            /// receiver or argument conversion returns `Err` before the
            /// wrapped function runs.
            ///
            /// # Safety
            ///
            /// Trampoline frame only — projecting a fiber yield switches
            /// fibers, which mruby allows only as the method's return.
            #[doc(hidden)]
            unsafe fn call_convert_value(self, mrb: &Mrb, self_: Value) -> Result<Value, Error> {
                let _ = self_;
                let args = match crate::state::args::frame_args(mrb) {
                    Some(args) => args,
                    None => {
                        $(let mut $arg = sys::mrb_value::zeroed();)*
                        // `mrb_get_args` raises for a call this shape does
                        // not accept, which comes back as the `Err`.
                        mrb.protect_unit(|mrb| {
                            // SAFETY: `mrb` is alive; each out-parameter
                            // is a valid `*mut mrb_value`; the format
                            // string holds one `o` per out-parameter.
                            unsafe {
                                sys::mrb_get_args(
                                    mrb.as_ptr(),
                                    concat!($(arg_format!($arg),)* "\0").as_ptr().cast()
                                    $(, &mut $arg as *mut sys::mrb_value)*
                                );
                            }
                        })?;
                        [$(Value::from_raw_unchecked($arg)),*]
                    }
                };
                let [$($arg),*] = args;
                $(let self_ = <$s as TryConvert>::try_convert(self_, mrb)?;)?
                $(let $arg = <$t as TryConvert>::try_convert($arg, mrb)?;)*
                (self)(mrb $(, receiver::<$s>(self_))? $(, $arg)*)
                    .into_return_value(mrb, private::TrampolineToken(()))
            }

            /// Trampoline entry: `call_convert_value` inside the panic
            /// boundary, raising any error to the Ruby caller.
            ///
            /// # Safety
            ///
            /// Trampoline frame only — the raise long-jumps out.
            #[doc(hidden)]
            unsafe fn call_handle_error(self, mrb: &Mrb, self_: Value) -> Value {
                // SAFETY: forwarded from the caller.
                unsafe { handle_error(mrb, || self.call_convert_value(mrb, self_)) }
            }
        }

        impl<Func, $($s,)? $($t,)* Res> $name<$($s,)? $($t,)* Res> for Func
        where
            Func: Fn(&Mrb $(, $s)? $(, $t)*) -> Res,
            $($s: TryConvert,)?
            $($t: TryConvert,)*
            Res: ReturnValue,
        {
        }
    };
}

/// One `o` of the `mrb_get_args` format per positional.
macro_rules! arg_format {
    ($arg:ident) => {
        "o"
    };
}

define_fixed_arity_trait!(
    /// Typed call of a method taking 0 arguments after its receiver (`method!(f, 0)`).
    Method0,
    [S]
);
define_fixed_arity_trait!(
    /// Typed call of a method taking 1 argument after its receiver (`method!(f, 1)`).
    Method1,
    [S], (a, T0)
);
define_fixed_arity_trait!(
    /// Typed call of a method taking 2 arguments after its receiver (`method!(f, 2)`).
    Method2,
    [S], (a, T0), (b, T1)
);
define_fixed_arity_trait!(
    /// Typed call of a method taking 3 arguments after its receiver (`method!(f, 3)`).
    Method3,
    [S], (a, T0), (b, T1), (c, T2)
);
define_fixed_arity_trait!(
    /// Typed call of a method taking 4 arguments after its receiver (`method!(f, 4)`).
    Method4,
    [S], (a, T0), (b, T1), (c, T2), (d, T3)
);
define_fixed_arity_trait!(
    /// Typed call of a method taking 5 arguments after its receiver (`method!(f, 5)`).
    Method5,
    [S], (a, T0), (b, T1), (c, T2), (d, T3), (e, T4)
);
define_fixed_arity_trait!(
    /// Typed call of a method taking 6 arguments after its receiver (`method!(f, 6)`).
    Method6,
    [S], (a, T0), (b, T1), (c, T2), (d, T3), (e, T4), (f, T5)
);
define_fixed_arity_trait!(
    /// Typed call of a method taking 7 arguments after its receiver (`method!(f, 7)`).
    Method7,
    [S], (a, T0), (b, T1), (c, T2), (d, T3), (e, T4), (f, T5), (g, T6)
);
define_fixed_arity_trait!(
    /// Typed call of a method taking 8 arguments after its receiver (`method!(f, 8)`).
    Method8,
    [S], (a, T0), (b, T1), (c, T2), (d, T3), (e, T4), (f, T5), (g, T6), (h, T7)
);
define_fixed_arity_trait!(
    /// Typed call of a method taking 9 arguments after its receiver (`method!(f, 9)`).
    Method9,
    [S], (a, T0), (b, T1), (c, T2), (d, T3), (e, T4), (f, T5), (g, T6), (h, T7), (i, T8)
);
define_fixed_arity_trait!(
    /// Typed call of a method taking 10 arguments after its receiver (`method!(f, 10)`).
    Method10,
    [S], (a, T0), (b, T1), (c, T2), (d, T3), (e, T4), (f, T5), (g, T6), (h, T7), (i, T8), (j, T9)
);
define_fixed_arity_trait!(
    /// Typed call of a method taking 11 arguments after its receiver (`method!(f, 11)`).
    Method11,
    [S], (a, T0), (b, T1), (c, T2), (d, T3), (e, T4), (f, T5), (g, T6), (h, T7), (i, T8), (j, T9), (k, T10)
);
define_fixed_arity_trait!(
    /// Typed call of a method taking 12 arguments after its receiver (`method!(f, 12)`).
    Method12,
    [S], (a, T0), (b, T1), (c, T2), (d, T3), (e, T4), (f, T5), (g, T6), (h, T7), (i, T8), (j, T9), (k, T10), (l, T11)
);
define_fixed_arity_trait!(
    /// Typed call of a method taking 13 arguments after its receiver (`method!(f, 13)`).
    Method13,
    [S], (a, T0), (b, T1), (c, T2), (d, T3), (e, T4), (f, T5), (g, T6), (h, T7), (i, T8), (j, T9), (k, T10), (l, T11), (m, T12)
);
define_fixed_arity_trait!(
    /// Typed call of a method taking 14 arguments after its receiver (`method!(f, 14)`).
    Method14,
    [S], (a, T0), (b, T1), (c, T2), (d, T3), (e, T4), (f, T5), (g, T6), (h, T7), (i, T8), (j, T9), (k, T10), (l, T11), (m, T12), (n, T13)
);
define_fixed_arity_trait!(
    /// Typed call of a method taking 15 arguments after its receiver (`method!(f, 15)`).
    Method15,
    [S], (a, T0), (b, T1), (c, T2), (d, T3), (e, T4), (f, T5), (g, T6), (h, T7), (i, T8), (j, T9), (k, T10), (l, T11), (m, T12), (n, T13), (o, T14)
);
define_fixed_arity_trait!(
    /// Typed call of a function taking 0 arguments, its receiver ignored (`function!(f, 0)`).
    Function0,
    []
);
define_fixed_arity_trait!(
    /// Typed call of a function taking 1 argument, its receiver ignored (`function!(f, 1)`).
    Function1,
    [], (a, T0)
);
define_fixed_arity_trait!(
    /// Typed call of a function taking 2 arguments, its receiver ignored (`function!(f, 2)`).
    Function2,
    [], (a, T0), (b, T1)
);
define_fixed_arity_trait!(
    /// Typed call of a function taking 3 arguments, its receiver ignored (`function!(f, 3)`).
    Function3,
    [], (a, T0), (b, T1), (c, T2)
);
define_fixed_arity_trait!(
    /// Typed call of a function taking 4 arguments, its receiver ignored (`function!(f, 4)`).
    Function4,
    [], (a, T0), (b, T1), (c, T2), (d, T3)
);
define_fixed_arity_trait!(
    /// Typed call of a function taking 5 arguments, its receiver ignored (`function!(f, 5)`).
    Function5,
    [], (a, T0), (b, T1), (c, T2), (d, T3), (e, T4)
);
define_fixed_arity_trait!(
    /// Typed call of a function taking 6 arguments, its receiver ignored (`function!(f, 6)`).
    Function6,
    [], (a, T0), (b, T1), (c, T2), (d, T3), (e, T4), (f, T5)
);
define_fixed_arity_trait!(
    /// Typed call of a function taking 7 arguments, its receiver ignored (`function!(f, 7)`).
    Function7,
    [], (a, T0), (b, T1), (c, T2), (d, T3), (e, T4), (f, T5), (g, T6)
);
define_fixed_arity_trait!(
    /// Typed call of a function taking 8 arguments, its receiver ignored (`function!(f, 8)`).
    Function8,
    [], (a, T0), (b, T1), (c, T2), (d, T3), (e, T4), (f, T5), (g, T6), (h, T7)
);
define_fixed_arity_trait!(
    /// Typed call of a function taking 9 arguments, its receiver ignored (`function!(f, 9)`).
    Function9,
    [], (a, T0), (b, T1), (c, T2), (d, T3), (e, T4), (f, T5), (g, T6), (h, T7), (i, T8)
);
define_fixed_arity_trait!(
    /// Typed call of a function taking 10 arguments, its receiver ignored (`function!(f, 10)`).
    Function10,
    [], (a, T0), (b, T1), (c, T2), (d, T3), (e, T4), (f, T5), (g, T6), (h, T7), (i, T8), (j, T9)
);
define_fixed_arity_trait!(
    /// Typed call of a function taking 11 arguments, its receiver ignored (`function!(f, 11)`).
    Function11,
    [], (a, T0), (b, T1), (c, T2), (d, T3), (e, T4), (f, T5), (g, T6), (h, T7), (i, T8), (j, T9), (k, T10)
);
define_fixed_arity_trait!(
    /// Typed call of a function taking 12 arguments, its receiver ignored (`function!(f, 12)`).
    Function12,
    [], (a, T0), (b, T1), (c, T2), (d, T3), (e, T4), (f, T5), (g, T6), (h, T7), (i, T8), (j, T9), (k, T10), (l, T11)
);
define_fixed_arity_trait!(
    /// Typed call of a function taking 13 arguments, its receiver ignored (`function!(f, 13)`).
    Function13,
    [], (a, T0), (b, T1), (c, T2), (d, T3), (e, T4), (f, T5), (g, T6), (h, T7), (i, T8), (j, T9), (k, T10), (l, T11), (m, T12)
);
define_fixed_arity_trait!(
    /// Typed call of a function taking 14 arguments, its receiver ignored (`function!(f, 14)`).
    Function14,
    [], (a, T0), (b, T1), (c, T2), (d, T3), (e, T4), (f, T5), (g, T6), (h, T7), (i, T8), (j, T9), (k, T10), (l, T11), (m, T12), (n, T13)
);
define_fixed_arity_trait!(
    /// Typed call of a function taking 15 arguments, its receiver ignored (`function!(f, 15)`).
    Function15,
    [], (a, T0), (b, T1), (c, T2), (d, T3), (e, T4), (f, T5), (g, T6), (h, T7), (i, T8), (j, T9), (k, T10), (l, T11), (m, T12), (n, T13), (o, T14)
);

/// Generate one any-arity trait: the typed call of a registered
/// function taking the call's arguments whole — as a slice (`CAry`,
/// arity `-1`) or a new array (`RbAry`, arity `-2`) — with its receiver
/// converted (`[S]`) or ignored (`[]`). The panic boundary and the
/// return conversion still apply.
macro_rules! define_any_arity_trait {
    ($(#[$attr:meta])* $name:ident, [$($s:ident)?], $args:ty, |$mrb:ident, $copy:ident| $read:expr) => {
        $(#[$attr])*
        pub trait $name<$($s,)? Res>
        where
            Self: Sized + Fn(&Mrb $(, $s)?, $args) -> Res,
            $($s: TryConvert,)?
            Res: ReturnValue,
        {
            /// Convert the receiver, run the wrapped function over the
            /// call's arguments, and project its return.
            ///
            /// # Safety
            ///
            /// Trampoline frame only — projecting a fiber yield switches
            /// fibers, which mruby allows only as the method's return.
            #[doc(hidden)]
            unsafe fn call_convert_value(self, mrb: &Mrb, self_: Value) -> Result<Value, Error> {
                let _ = self_;
                $(let self_ = <$s as TryConvert>::try_convert(self_, mrb)?;)?
                let $mrb = mrb;
                crate::state::args::with_args(mrb, |$copy| -> Result<Res, Error> {
                    Ok((self)(mrb $(, receiver::<$s>(self_))?, $read))
                })?
                .into_return_value(mrb, private::TrampolineToken(()))
            }

            /// Trampoline entry: `call_convert_value` inside the panic
            /// boundary, raising any error to the Ruby caller.
            ///
            /// # Safety
            ///
            /// Trampoline frame only — the raise long-jumps out.
            #[doc(hidden)]
            unsafe fn call_handle_error(self, mrb: &Mrb, self_: Value) -> Value {
                // SAFETY: forwarded from the caller.
                unsafe { handle_error(mrb, || self.call_convert_value(mrb, self_)) }
            }
        }

        impl<Func, $($s,)? Res> $name<$($s,)? Res> for Func
        where
            Func: Fn(&Mrb $(, $s)?, $args) -> Res,
            $($s: TryConvert,)?
            Res: ReturnValue,
        {
        }
    };
}

define_any_arity_trait!(
    /// Typed call of a method taking the call's arguments as a
    /// slice after its receiver (`method!(f, -1)`): the positionals,
    /// then a non-empty keyword hash.
    MethodCAry,
    [S],
    &[Value],
    |_mrb, args| args
);
define_any_arity_trait!(
    /// Typed call of a method taking the call's arguments as a new
    /// array after its receiver (`method!(f, -2)`), holding what
    /// `MethodCAry`'s slice holds.
    MethodRbAry,
    [S],
    crate::RArray,
    |mrb, args| mrb.ary_new_from_values(args)?
);
define_any_arity_trait!(
    /// Typed call of a function taking the call's arguments as a
    /// slice, its receiver ignored (`function!(f, -1)`).
    FunctionCAry,
    [],
    &[Value],
    |_mrb, args| args
);
define_any_arity_trait!(
    /// Typed call of a function taking the call's arguments as a
    /// new array, its receiver ignored (`function!(f, -2)`).
    FunctionRbAry,
    [],
    crate::RArray,
    |mrb, args| mrb.ary_new_from_values(args)?
);

/// Wrap a Rust function as an mruby method registration, its receiver
/// converted through `TryConvert` into the parameter after `&Mrb`, as
/// magnus's typed `self`. Mirrors magnus's `method!`.
///
/// The arity follows the function's parameters after the receiver:
///
/// | Arity | Parameters |
/// |---|---|
/// | `0..=15` | that many positionals, each through `TryConvert` |
/// | `-1` | the call's arguments as a `&[Value]` |
/// | `-2` | the call's arguments as an `RArray` |
///
/// Under `-1` and `-2` the arguments are the positionals followed by a
/// non-empty keyword hash; `scan_args::scan_args` reads any further
/// shape, optional positionals and a block included, from the frame.
///
/// ```
/// # use beni::prelude::*;
/// # use beni::{method, Error, Mrb, RClass, Value};
/// # fn register(mrb: &Mrb, class: RClass) -> Result<(), Error> {
/// fn add(_mrb: &Mrb, _self: Value, a: i32, b: i32) -> i32 {
///     a + b
/// }
/// class.define_method(mrb, c"add", method!(add, 2))?;
/// # Ok(())
/// # }
/// ```
#[macro_export]
macro_rules! method {
    ($f:expr, -2) => {
        $crate::__method_arity!($f, -2, MethodRbAry)
    };
    ($f:expr, -1) => {
        $crate::__method_arity!($f, -1, MethodCAry)
    };
    ($f:expr, 0) => {
        $crate::__method_arity!($f, 0, Method0)
    };
    ($f:expr, 1) => {
        $crate::__method_arity!($f, 1, Method1)
    };
    ($f:expr, 2) => {
        $crate::__method_arity!($f, 2, Method2)
    };
    ($f:expr, 3) => {
        $crate::__method_arity!($f, 3, Method3)
    };
    ($f:expr, 4) => {
        $crate::__method_arity!($f, 4, Method4)
    };
    ($f:expr, 5) => {
        $crate::__method_arity!($f, 5, Method5)
    };
    ($f:expr, 6) => {
        $crate::__method_arity!($f, 6, Method6)
    };
    ($f:expr, 7) => {
        $crate::__method_arity!($f, 7, Method7)
    };
    ($f:expr, 8) => {
        $crate::__method_arity!($f, 8, Method8)
    };
    ($f:expr, 9) => {
        $crate::__method_arity!($f, 9, Method9)
    };
    ($f:expr, 10) => {
        $crate::__method_arity!($f, 10, Method10)
    };
    ($f:expr, 11) => {
        $crate::__method_arity!($f, 11, Method11)
    };
    ($f:expr, 12) => {
        $crate::__method_arity!($f, 12, Method12)
    };
    ($f:expr, 13) => {
        $crate::__method_arity!($f, 13, Method13)
    };
    ($f:expr, 14) => {
        $crate::__method_arity!($f, 14, Method14)
    };
    ($f:expr, 15) => {
        $crate::__method_arity!($f, 15, Method15)
    };
}

/// Wrap a Rust function as an mruby method registration that ignores
/// its receiver, for a module function or a singleton method. Mirrors
/// magnus's `function!`; the arities are `method!`'s, counted from the
/// parameter after `&Mrb`.
///
/// ```
/// # use beni::prelude::*;
/// # use beni::{function, Error, Mrb, RModule};
/// # fn register(mrb: &Mrb, module: RModule) -> Result<(), Error> {
/// fn double(_mrb: &Mrb, n: i32) -> i32 {
///     n * 2
/// }
/// module.define_module_function(mrb, c"double", function!(double, 1))?;
/// # Ok(())
/// # }
/// ```
#[macro_export]
macro_rules! function {
    ($f:expr, -2) => {
        $crate::__method_arity!($f, -2, FunctionRbAry)
    };
    ($f:expr, -1) => {
        $crate::__method_arity!($f, -1, FunctionCAry)
    };
    ($f:expr, 0) => {
        $crate::__method_arity!($f, 0, Function0)
    };
    ($f:expr, 1) => {
        $crate::__method_arity!($f, 1, Function1)
    };
    ($f:expr, 2) => {
        $crate::__method_arity!($f, 2, Function2)
    };
    ($f:expr, 3) => {
        $crate::__method_arity!($f, 3, Function3)
    };
    ($f:expr, 4) => {
        $crate::__method_arity!($f, 4, Function4)
    };
    ($f:expr, 5) => {
        $crate::__method_arity!($f, 5, Function5)
    };
    ($f:expr, 6) => {
        $crate::__method_arity!($f, 6, Function6)
    };
    ($f:expr, 7) => {
        $crate::__method_arity!($f, 7, Function7)
    };
    ($f:expr, 8) => {
        $crate::__method_arity!($f, 8, Function8)
    };
    ($f:expr, 9) => {
        $crate::__method_arity!($f, 9, Function9)
    };
    ($f:expr, 10) => {
        $crate::__method_arity!($f, 10, Function10)
    };
    ($f:expr, 11) => {
        $crate::__method_arity!($f, 11, Function11)
    };
    ($f:expr, 12) => {
        $crate::__method_arity!($f, 12, Function12)
    };
    ($f:expr, 13) => {
        $crate::__method_arity!($f, 13, Function13)
    };
    ($f:expr, 14) => {
        $crate::__method_arity!($f, 14, Function14)
    };
    ($f:expr, 15) => {
        $crate::__method_arity!($f, 15, Function15)
    };
}

/// Shared expansion behind `method!` and `function!`. Not part of the
/// public surface — `#[macro_export]` is only required so the macros'
/// expansion can reach it from consumer crates.
#[doc(hidden)]
#[macro_export]
macro_rules! __method_arity {
    ($f:expr, $arity:literal, $trait_:ident) => {{
        unsafe extern "C" fn trampoline(
            mrb: *mut $crate::sys::mrb_state,
            self_: $crate::Value,
        ) -> $crate::Value {
            // Evaluated outside the unsafe block so caller-supplied
            // code is never silently wrapped in it.
            let f = $f;
            // SAFETY: mruby invokes the trampoline with a live state
            // pointer that outlives the call frame, and its `ud` is the
            // typed surface's extra data or empty, as every interpreter the
            // surface runs on leaves it.
            let mrb = unsafe { $crate::Mrb::borrow_raw(&mrb) };
            // SAFETY: this is the trampoline frame the raise contract
            // names. The explicit trait path disambiguates shapes that
            // share a signature, such as `Method0` and `Function1`.
            unsafe { $crate::method::$trait_::call_handle_error(f, mrb, self_) }
        }
        $crate::method::MethodDef::new(trampoline, $arity)
    }};
}

/// Wrap a Rust function as a virtual global's getter for
/// `Mrb::gv_define_virtual`, from mruby 4.1. The function takes the
/// interpreter and returns as a Rust-defined proc's body does; its `Err`
/// or panic is raised to the Ruby code reading the global. Like
/// `method!`, it accepts a function item or a non-capturing closure.
///
/// ```
/// # use beni::{gv_getter, gv_setter, Error, Mrb};
/// fn answer(_mrb: &Mrb) -> i32 {
///     42
/// }
/// fn read_only(mrb: &Mrb, _val: beni::Value) -> Result<(), Error> {
///     Err(Error::new(mrb, mrb.exception_name_error()?, "$answer is read-only"))
/// }
/// # fn register(mrb: &Mrb) -> Result<(), Error> {
/// mrb.gv_define_virtual(c"$answer", gv_getter!(answer), gv_setter!(read_only))?;
/// # Ok(())
/// # }
/// ```
#[cfg(mruby_gte_4_1)]
#[macro_export]
macro_rules! gv_getter {
    ($f:expr) => {{
        unsafe extern "C" fn trampoline(
            mrb: *mut $crate::sys::mrb_state,
        ) -> $crate::sys::mrb_value {
            // Evaluated outside the unsafe block so caller-supplied
            // code is never silently wrapped in it.
            let f = $f;
            // SAFETY: mruby invokes the getter with a live state pointer
            // that outlives the call, its `ud` the typed surface's extra data
            // or empty.
            let mrb = unsafe { $crate::Mrb::borrow_raw(&mrb) };
            // SAFETY: this is the trampoline frame the raise contract names.
            unsafe { $crate::method::gv_getter_call(f, mrb) }
        }
        $crate::method::GvGetter::new(trampoline)
    }};
}

/// Wrap a Rust function as a virtual global's setter for
/// `Mrb::gv_define_virtual`, from mruby 4.1. The function takes the
/// interpreter and the assigned value through `TryConvert`, and returns
/// as a Rust-defined proc's body does, its value discarded; a conversion
/// `Err`, its `Err`, or a panic is raised to the Ruby code assigning the
/// global. See `gv_getter!`.
#[cfg(mruby_gte_4_1)]
#[macro_export]
macro_rules! gv_setter {
    ($f:expr) => {{
        unsafe extern "C" fn trampoline(
            mrb: *mut $crate::sys::mrb_state,
            val: $crate::sys::mrb_value,
        ) {
            // Evaluated outside the unsafe block so caller-supplied
            // code is never silently wrapped in it.
            let f = $f;
            // SAFETY: mruby invokes the setter with a live state pointer
            // that outlives the call, its `ud` the typed surface's extra data
            // or empty.
            let mrb = unsafe { $crate::Mrb::borrow_raw(&mrb) };
            // SAFETY: this is the trampoline frame the raise contract names.
            unsafe { $crate::method::gv_setter_call(f, mrb, val) }
        }
        $crate::method::GvSetter::new(trampoline)
    }};
}
