//! The compiler diagnostics beni reports a load's outcome in.
//!
//! mruby's parser records each diagnostic it produces — an error or a
//! warning — as a line, a column, and message text. `ParseMessage` is
//! the shape those cross into Rust in: `Ccontext::load_nstring`
//! returns one as `Error::Syntax` for source that does not parse, and
//! `Ccontext::warnings` returns the load's warnings as more of them.

#[cfg(feature = "compiler")]
use beni_sys as sys;

/// One compiler diagnostic's position and text.
///
/// The fields are private so the layout stays beni's to change; read
/// them through `line`, `column`, and `message`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseMessage {
    line: u16,
    column: i32,
    message: String,
}

impl ParseMessage {
    /// The 1-based source line the diagnostic points at, or 0 when the
    /// compiler recorded no diagnostic for the failure.
    #[inline]
    pub fn line(&self) -> u16 {
        self.line
    }

    /// The 0-based column the diagnostic points at, or 0 when the
    /// compiler recorded no diagnostic for the failure.
    #[inline]
    pub fn column(&self) -> i32 {
        self.column
    }

    /// The diagnostic text, empty when the compiler recorded no
    /// diagnostic for the failure.
    #[inline]
    pub fn message(&self) -> &str {
        &self.message
    }
}

/// Reading a parser's diagnostic buffer, which only a compile produces.
/// The type itself is one shape in every build — it is what an error
/// carries — so a build without the compiler keeps the accessors above
/// and none of this.
#[cfg(feature = "compiler")]
impl ParseMessage {
    /// The message for a failure the compiler recorded no diagnostic
    /// for: zero position, empty text.
    pub(crate) fn without_diagnostic() -> Self {
        Self {
            line: 0,
            column: 0,
            message: String::new(),
        }
    }

    /// Copy every diagnostic the compiler wrote into `buffer`, in the
    /// order it wrote them.
    ///
    /// # Safety
    ///
    /// `buffer` must belong to a parser that has not been freed.
    pub(crate) unsafe fn from_buffer(buffer: &[sys::mrb_parser_message]) -> Vec<Self> {
        buffer
            .iter()
            .filter(|slot| !slot.message.is_null())
            // SAFETY: the slot is live by the caller's guarantee.
            .map(|slot| unsafe { Self::from_slot(slot) })
            .collect()
    }

    /// Copy the first diagnostic the compiler wrote into `buffer`.
    ///
    /// A parser counts a diagnostic before it writes one, so a failure
    /// arriving between the two leaves an earlier slot unwritten. An
    /// unwritten slot carries no position, so it is passed over rather
    /// than reported as one.
    ///
    /// # Safety
    ///
    /// `buffer` must belong to a parser that has not been freed.
    pub(crate) unsafe fn first_from_buffer(buffer: &[sys::mrb_parser_message]) -> Self {
        buffer
            .iter()
            .find(|slot| !slot.message.is_null())
            // SAFETY: the slot is live by the caller's guarantee.
            .map_or_else(Self::without_diagnostic, |slot| unsafe {
                Self::from_slot(slot)
            })
    }

    /// Copy one slot of a parser's diagnostic buffer.
    ///
    /// A slot whose text pointer is NULL was never written — the
    /// position beside it is not a position the compiler recorded — so
    /// it reads back as `without_diagnostic`.
    ///
    /// # Safety
    ///
    /// `slot` must point at a live `mrb_parser_message` belonging to a
    /// parser that has not been freed.
    pub(crate) unsafe fn from_slot(slot: *const sys::mrb_parser_message) -> Self {
        // SAFETY: the caller guarantees `slot` points at a live slot, and
        // the parser copies a diagnostic's text with its terminator into
        // its own pool.
        let Some(message) = (unsafe { crate::sys::c_str_to_string_lossy((*slot).message) }) else {
            return Self::without_diagnostic();
        };
        Self {
            // SAFETY: as above.
            line: unsafe { (*slot).lineno },
            // SAFETY: as above.
            column: unsafe { (*slot).column },
            message,
        }
    }
}

#[cfg(all(test, feature = "compiler"))]
mod tests {
    use super::*;

    /// Build a diagnostic slot. `text` must outlive the slot's use.
    fn slot(lineno: u16, column: i32, text: Option<&std::ffi::CStr>) -> sys::mrb_parser_message {
        sys::mrb_parser_message {
            lineno,
            column,
            message: text.map_or(core::ptr::null_mut(), |t| t.as_ptr().cast_mut()),
        }
    }

    #[test]
    fn first_from_buffer_passes_over_a_slot_the_compiler_never_wrote() {
        // The parser counts a diagnostic before it writes one, so a
        // failure arriving between the two leaves slot 0 empty while
        // the diagnostic lands in slot 1.
        let buffer = [
            slot(0, 0, None),
            slot(7, 3, Some(c"memory allocation error")),
            slot(0, 0, None),
        ];

        let got = unsafe { ParseMessage::first_from_buffer(&buffer) };

        assert_eq!(got.line(), 7);
        assert_eq!(got.column(), 3);
        assert_eq!(got.message(), "memory allocation error");
    }

    #[test]
    fn first_from_buffer_reports_no_position_when_nothing_was_written() {
        let buffer = [slot(9, 9, None), slot(9, 9, None)];

        let got = unsafe { ParseMessage::first_from_buffer(&buffer) };

        assert_eq!(got, ParseMessage::without_diagnostic());
        assert_eq!(got.line(), 0);
        assert_eq!(got.column(), 0);
        assert_eq!(got.message(), "");
    }

    #[test]
    fn from_buffer_collects_every_written_slot_in_order() {
        let buffer = [
            slot(1, 0, Some(c"first")),
            slot(2, 4, Some(c"second")),
            slot(0, 0, None),
        ];

        let got = unsafe { ParseMessage::from_buffer(&buffer) };

        assert_eq!(got.len(), 2);
        assert_eq!(got[0].message(), "first");
        assert_eq!(got[1].line(), 2);
        assert_eq!(got[1].column(), 4);
    }
}
