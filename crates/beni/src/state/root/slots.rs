//! The record of releasable roots before mruby 4.1, created on first use
//! and held as a lazy value for the interpreter's lifetime: slot 0 heads
//! the list of free slots, every other slot holds a root or the next free
//! slot. A write mruby refuses leaves a value rooted for the interpreter's
//! remaining lifetime: over-retention, never a value collected while a
//! guard still holds it.

use crate::value::Lazy;
use crate::{FromValue as _, Mrb, RArray, Value};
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
/// has any and growing the table when it does not. A refused write
/// roots `v` permanently instead; with both records full, more roots
/// are held at once than mruby can record, and the guard panics rather
/// than answer an unrooted value.
pub(super) fn claim(mrb: &Mrb, v: Value) -> usize {
    let table = mrb.get_inner(&TABLE);
    let stored = match free_head(mrb, table) {
        0 => table.push(mrb, v).map(|()| table.len() - 1),
        head => {
            let next = table.entry_value(mrb, head as isize);
            table
                .store(mrb, 0, next)
                .and_then(|()| table.store(mrb, head as isize, v))
                .map(|()| head)
        }
    };
    stored.unwrap_or_else(|_| {
        mrb.gc_register_mark_object(v)
            .expect("mruby records no more roots than its Array limit");
        PERMANENT
    })
}

/// Clear `slot` and thread it onto the front of the free list.
pub(super) fn release(mrb: &Mrb, slot: usize) {
    if slot == PERMANENT {
        return;
    }
    let table = mrb.get_inner(&TABLE);
    let head = table.entry_value(mrb, 0);
    // A refused write leaves the slot holding its value.
    let _ = table
        .store(mrb, slot as isize, head)
        .and_then(|()| table.store(mrb, 0, Value::from_int(mrb, slot as sys::mrb_int)));
}

/// The first free slot, or zero when there is none. Slot 0 always
/// holds the integer this module wrote there, so a read that does not
/// answer one means the table is unusable — reported as "no free
/// slot", which grows the table instead of reusing a wrong one.
fn free_head(mrb: &Mrb, table: RArray) -> usize {
    crate::Fixnum::from_value(table.entry_value(mrb, 0))
        .and_then(|head| usize::try_from(head.to_i64()).ok())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{RString, ReprValue};

    #[test]
    fn a_released_slot_is_reused_by_the_next_root() {
        let mrb = Mrb::open().expect("Mrb::open needs a staged mruby archive");
        let first = mrb.str_new(b"first").unwrap().as_value();
        let second = mrb.str_new(b"second").unwrap().as_value();

        let slot = claim(&mrb, first);
        release(&mrb, slot);
        let reused = claim(&mrb, second);

        assert_eq!(
            reused, slot,
            "a released slot must be reused rather than left to grow the table"
        );
        let table = mrb.get_inner(&TABLE);
        assert_eq!(
            RString::from_value(table.entry_value(&mrb, reused as isize))
                .expect("the reused slot holds the second value")
                .copy_bytes(),
            b"second"
        );
    }
}
