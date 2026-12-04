//! The `Error` type surfaced across the mruby boundary.
//!
//! Mirrors the role of `magnus::Error`: every safe operation that
//! mruby can reject — class/module definition, method registration,
//! constant lookup, protected execution — returns `Result<_, Error>`
//! instead of letting the raise long-jump across Rust frames, and a
//! Rust panic caught at the FFI boundary travels the same channel.

use crate::{ExceptionClass, Module, Mrb, ParseMessage, ReprValue, Value};
use beni_sys as sys;

/// Error surfaced to Rust callers when mruby rejects an operation or
/// a wrapped closure panics.
#[derive(Debug, Clone)]
pub enum Error {
    /// An mruby exception captured while the VM is live. The carried
    /// `Value` is the exception object, meaningful only while the
    /// originating VM is open; it crosses out arena-protected, so its
    /// message and backtrace read without rooting it first, while
    /// holding it past that arena scope needs a `BoxValue`.
    Exception(Value),
    /// Source that did not parse, carrying the compiler's first
    /// recorded diagnostic. Distinct from `Exception` because a
    /// program that never compiled never ran: there is no exception
    /// object and no backtrace behind it.
    Syntax(ParseMessage),
    /// A Rust panic caught at the FFI boundary, carrying the panic
    /// payload's message. Surfaced to Rust callers (a `Gem::init` body,
    /// `sys::catch_unwind`); inside a registered method the panic is
    /// re-raised to the Ruby caller as a `RuntimeError` instead.
    Panic(String),
}

impl Error {
    /// Build an exception error: a fresh instance of `class` carrying
    /// `message`, wrapped as `Error::Exception`. The magnus-aligned way
    /// a handler raises its own exception — `return Err(Error::new(...))`
    /// — formatting `message` in Rust first when it is dynamic. The
    /// bytes are copied into the exception before returning, through
    /// `ExceptionClass::exc_new`. A message past the string length limit
    /// carries the `ArgumentError` mruby raises for it instead.
    #[inline]
    pub fn new(mrb: &Mrb, class: ExceptionClass, message: &str) -> Self {
        Error::Exception(class.exc_new(mrb, message))
    }

    /// Build the canonical `ArgumentError` for a wrong argument count —
    /// the magnus-aligned way a handler validating its own arity reports
    /// it: `return Err(Error::argnum(mrb, given, min, max))`. `min == max`
    /// renders "expected `min`", a negative `max` renders "expected
    /// `min`+", and `min < max` renders "expected `min`..`max`". The
    /// message comes from mruby's own `mrb_argnum_error`, captured
    /// through exception protection so its raise surfaces as the returned
    /// `Error::Exception` instead of long-jumping. `given` saturates to
    /// `sys::mrb_int::MAX` (the archive's configured integer width); real
    /// argument counts stay far below that.
    #[inline]
    pub fn argnum(mrb: &Mrb, given: usize, min: i32, max: i32) -> Self {
        let argc = crate::value::narrow_len(given);
        match mrb.protect(|mrb| -> Value {
            // SAFETY: `mrb` is alive inside the protect frame;
            // `mrb_argnum_error` raises `ArgumentError`, caught by
            // `protect` and surfaced as the `Err` below.
            unsafe {
                sys::mrb_argnum_error(
                    mrb.as_ptr(),
                    argc,
                    min as core::ffi::c_int,
                    max as core::ffi::c_int,
                );
            }
        }) {
            Err(err) => err,
            // `mrb_argnum_error` always raises, so `protect` returns
            // `Err`; an `Ok` would mean the symbol did not raise.
            Ok(_) => unreachable!("mrb_argnum_error must raise ArgumentError"),
        }
    }

    /// The frames the carried exception's `backtrace` answers, each
    /// rendered as mruby writes it (`file:line:in method`).
    ///
    /// A `Syntax` or `Panic` error answers an empty list, and so does
    /// an exception holding no backtrace — one raised under no compile
    /// context never got the `debug_info` a backtrace is packed from.
    /// Reading the backtrace runs Ruby, so an exception whose
    /// `backtrace` is overridden and raises answers an empty list too.
    pub fn backtrace(&self, mrb: &Mrb) -> Vec<String> {
        let Error::Exception(exc) = self else {
            return Vec::new();
        };
        // The conversion rejects the `nil` an exception with no backtrace
        // answers, so the absent case needs no test of its own.
        let Ok(frames) = exc.funcall::<_, _, crate::RArray>(mrb, c"backtrace", ()) else {
            return Vec::new();
        };
        frames
            .entries(mrb)
            .map(|frame| frame.string_lossy(mrb))
            .collect()
    }

    /// The error's message. An exception renders through the live VM
    /// (the carried `Value` cannot render itself without one), as
    /// `ReprValue::to_string` renders it; a syntax error and a panic
    /// each carry their message directly.
    pub fn message(&self, mrb: &Mrb) -> String {
        match self {
            Error::Exception(exc) => exc.to_string(mrb),
            Error::Syntax(parse) => parse.message().to_owned(),
            Error::Panic(msg) => msg.clone(),
        }
    }

    /// `mrb_obj_is_kind_of(mrb, exc, class)` — whether the exception
    /// this error carries is an instance of `class` or of a class that
    /// inherits or includes it, Ruby's `is_a?`; magnus's
    /// `Error::is_kind_of`, taking the interpreter because mruby resolves
    /// a value's class through it. A syntax error and a panic carry no
    /// exception and answer false, and so does a break object, which has
    /// no class to walk.
    pub fn is_kind_of<T: Module>(&self, mrb: &Mrb, class: T) -> bool {
        match self {
            Error::Exception(exc) => exc.is_kind_of(mrb, class),
            Error::Syntax(_) | Error::Panic(_) => false,
        }
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Exception(_) => {
                f.write_str("mruby exception (Error::message(&mrb) renders the details)")
            }
            Error::Syntax(parse) => write!(
                f,
                "syntax error at line {}, column {}: {}",
                parse.line(),
                parse.column(),
                parse.message()
            ),
            Error::Panic(msg) => write!(f, "panic in mruby-bound closure: {msg}"),
        }
    }
}

impl std::error::Error for Error {}

/// A conversion into `Error`, for a registered method body whose `Err`
/// is an error type of its own. It takes the interpreter, which an
/// `Error` carrying an exception is built in. Mirrors magnus's
/// `error::IntoError`.
pub trait IntoError {
    /// Convert `self` into an `Error` raised in `mrb`.
    fn into_error(self, mrb: &Mrb) -> Error;
}

impl IntoError for Error {
    #[inline]
    fn into_error(self, _: &Mrb) -> Error {
        self
    }
}

impl Mrb {
    /// Write `warning: `, the message, and a newline to the process's
    /// standard error, mirroring mruby's `mrb_warn`. magnus's
    /// `Ruby::warning` writes only when Ruby runs verbose; mruby keeps no
    /// verbose switch, so this writes on every call. A message longer than
    /// the longest string mruby holds writes nothing and answers the `Err`
    /// carrying its `ArgumentError`; an archive built without standard I/O
    /// writes nothing and answers `Ok`.
    pub fn warn(&self, msg: &str) -> Result<(), Error> {
        self.protect_unit(|mrb| {
            // SAFETY: `mrb` is alive inside the protect frame; `%l` reads a
            // pointer and a byte count, so the message is written whole, a
            // NUL included, and a length mruby cannot hold raises, which
            // `protect` catches.
            unsafe {
                sys::mrb_warn(
                    mrb.as_ptr(),
                    c"%l".as_ptr(),
                    msg.as_ptr().cast::<core::ffi::c_char>(),
                    msg.len(),
                )
            }
        })
    }
}

/// Write `bug: `, the message, and a newline to the process's standard
/// error, then end the process with a failure status, mirroring magnus's
/// `error::bug`. It takes the `Mrb` that magnus's does not because
/// mruby's `mrb_bug` declares the state (`include/mruby.h`). A message
/// holding a NUL is written as `panic`.
pub fn bug(mrb: &Mrb, msg: &str) -> ! {
    let msg = std::ffi::CString::new(msg).unwrap_or_else(|_| c"panic".to_owned());
    // SAFETY: `mrb` is alive and `msg` is NUL-terminated. `mrb_bug` is
    // declared `mrb_noreturn`, which the binding carries.
    unsafe { sys::mrb_bug(mrb.as_ptr(), msg.as_ptr()) }
}

/// Build an exception of the named core exception class carrying
/// `msg`'s bytes, copied into the VM. The class is named through
/// `exc_get`, as mruby's own raises name theirs; where that lookup
/// raises — the constant missing or naming no exception class — the
/// exception it raised stands in for the one asked for.
pub(crate) fn core_exception(mrb: &Mrb, class_name: &core::ffi::CStr, msg: &str) -> Value {
    match mrb.exc_get(class_name) {
        Ok(class) => class.exc_new(mrb, msg),
        Err(Error::Exception(exc)) => exc,
        Err(_) => unreachable!("the lookup surfaces only an exception"),
    }
}

/// As `core_exception`, as the `Err` a typed operation surfaces.
pub(crate) fn core_error(mrb: &Mrb, class_name: &core::ffi::CStr, msg: &str) -> Error {
    Error::Exception(core_exception(mrb, class_name, msg))
}

/// Render a `catch_unwind` payload as the panic message — `&str` and
/// `String` payloads (the `panic!` macro's products) pass through,
/// anything else falls back to a fixed marker. The message
/// `sys::catch_unwind` carries in `Error::Panic`.
pub(crate) fn panic_message(payload: Box<dyn std::any::Any + Send>) -> String {
    match payload.downcast::<String>() {
        Ok(msg) => *msg,
        Err(payload) => match payload.downcast::<&'static str>() {
            Ok(msg) => (*msg).to_owned(),
            Err(_) => "panic with a non-string payload".to_owned(),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn panic_message_renders_every_payload_shape() {
        assert_eq!(panic_message(Box::new("str payload")), "str payload");
        assert_eq!(
            panic_message(Box::new(String::from("string payload"))),
            "string payload"
        );
        assert_eq!(
            panic_message(Box::new(42_i32)),
            "panic with a non-string payload"
        );
    }
}
