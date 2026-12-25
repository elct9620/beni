//! The record of releasable roots before mruby 4.1, created on first use
//! and held as a lazy value for the interpreter's lifetime: slot 0 heads
//! the list of free slots, every other slot holds a root or the next free
//! slot. A growth mruby refuses leaves a value rooted for the interpreter's
//! remaining lifetime: over-retention, never a value collected while a
//! guard still holds it.

use crate::value::Lazy;
use crate::{sys::AsRawValue as _, FromValue as _, Mrb, RArray, ReprValue as _, Value};
use beni_sys as sys;

/// The slot of a root mruby refused to record, which no release
/// touches.
const PERMANENT: usize = 0;

static TABLE: Lazy<RArray> = Lazy::new(|mrb| {
    let table = mrb.hidden_ary_new();
    table
        .push(mrb, Value::from_int(mrb, 0))
        .expect("a fresh Array accepts a push");
    table
});

/// Store `v` in a free slot, reusing a released one when the free list
/// has any and growing the table when it does not. A refused growth
/// roots `v` permanently instead; with both records full, more roots
/// are held at once than mruby can record, and the guard panics rather
/// than answer an unrooted value.
pub(super) fn claim(mrb: &Mrb, v: Value) -> usize {
    let table = mrb.get_inner(&TABLE);
    let head = free_head(table);
    if head != 0 {
        // SAFETY: slot 0 and the free slot it names are within the table
        // and hold links, and `v` belongs to `mrb`.
        unsafe {
            overwrite(mrb, table, 0, link(table, head));
            overwrite(mrb, table, head, v);
        }
        return head;
    }
    match table.push(mrb, v) {
        Ok(()) => table.len() - 1,
        Err(_) => {
            mrb.gc_register_mark_object(v)
                .expect("mruby records no more roots than its Array limit");
            PERMANENT
        }
    }
}

/// Clear `slot` and thread it onto the front of the free list.
///
/// # Safety
///
/// `slot` must come from a `claim` on `mrb` that no release has undone:
/// a second release would hand the slot to two roots.
pub(super) unsafe fn release(mrb: &Mrb, slot: usize) {
    if slot == PERMANENT {
        return;
    }
    let table = mrb.get_inner(&TABLE);
    // SAFETY: slot 0 holds a link, and the caller's `slot` is one the
    // table has.
    unsafe {
        overwrite(mrb, table, slot, link(table, 0));
        overwrite(mrb, table, 0, Value::from_int(mrb, slot as sys::mrb_int));
    }
}

/// The first free slot, or zero when there is none. Slot 0 always
/// holds the integer this module wrote there, so a read that does not
/// answer one means the table is unusable — reported as "no free
/// slot", which grows the table instead of reusing a wrong one.
fn free_head(table: RArray) -> usize {
    // SAFETY: slot 0 holds a link.
    crate::Fixnum::from_value(unsafe { link(table, 0) })
        .and_then(|head| usize::try_from(head.to_i64()).ok())
        .unwrap_or(0)
}

/// The free slot that `slot` names as the next.
///
/// # Safety
///
/// `slot` must be slot 0 or a free one: any other holds a root, which
/// this read would answer unheld.
unsafe fn link(table: RArray, slot: usize) -> Value {
    // SAFETY: the caller names a slot holding a link, an integer and so
    // an immediate the collector never reclaims.
    unsafe { table.entry_unheld(slot) }
}

/// Write `v` over a slot the table already has.
///
/// # Safety
///
/// `table` must be this module's, `slot` below its length, and both
/// `table` and `v` belong to `mrb`: a slot past the end grows the table,
/// which may raise with no protect frame to catch it.
unsafe fn overwrite(mrb: &Mrb, table: RArray, slot: usize, v: Value) {
    // SAFETY: the caller keeps `slot` within a table no Ruby program
    // reaches, so never frozen or shared: the write neither raises nor
    // allocates (`mrb_ary_set`, `vendor/mruby/src/array.c`).
    unsafe {
        sys::mrb_ary_set(
            mrb.as_ptr(),
            table.as_value().as_raw(),
            slot as sys::mrb_int,
            v.as_raw(),
        )
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::RString;

    #[test]
    fn released_slots_are_reused_before_the_table_grows() {
        let mrb = Mrb::open().expect("Mrb::open needs a staged mruby archive");
        let root = |text: &[u8]| claim(&mrb, mrb.str_new(text).unwrap().as_value());
        let released = [root(b"a"), root(b"b"), root(b"c")];
        for slot in released {
            // SAFETY: `claim` answered each slot, released once here.
            unsafe { release(&mrb, slot) };
        }

        let texts: [&[u8]; 3] = [b"d", b"e", b"f"];
        let reused = texts.map(root);

        let mut slots = reused;
        slots.sort_unstable();
        assert_eq!(
            slots, released,
            "every released slot must be reused rather than left to grow the table"
        );
        let table = mrb.get_inner(&TABLE);
        for (slot, text) in reused.into_iter().zip(texts) {
            assert_eq!(
                RString::from_value(table.entry_value(&mrb, slot as isize))
                    .expect("a reused slot holds its new root")
                    .copy_bytes(),
                text
            );
        }
    }
}
