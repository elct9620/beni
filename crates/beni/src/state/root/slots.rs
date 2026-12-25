//! The record of releasable roots before mruby 4.1, held as a lazy value
//! for the interpreter's lifetime. mruby limits an Array's length, so the
//! record is a chain of tables, each an Array: slot 0 heads the list of
//! its free slots, slot 1 holds the table filled before it, and every
//! other slot holds a root or the next free slot. A table stays in the
//! chain once added, so a root's table outlives the root.

use crate::value::{qnil, Lazy};
use crate::{sys::AsRawValue as _, FromValue as _, Mrb, RArray, ReprValue as _, Value};
use beni_sys as sys;

/// The slot heading a table's free list, zero when nothing is free.
const FREE_HEAD: usize = 0;

/// The slot holding the table filled before this one, or nil.
const PREVIOUS: usize = 1;

/// The newest table of the chain.
static TABLE: Lazy<RArray> = Lazy::new(|mrb| table_after(mrb, qnil().as_value()));

/// Where one root is recorded.
pub(super) struct RootIndex {
    table: RArray,
    slot: usize,
}

/// Record `v` as a root: in a free slot of the newest table, else by
/// growing it, else in a slot an older table has free, else in a new
/// table.
pub(super) fn register(mrb: &Mrb, v: Value) -> RootIndex {
    let newest = mrb.get_inner(&TABLE);
    if let Some(root) = reuse(mrb, newest, v) {
        return root;
    }
    if let Some(root) = grow(mrb, newest, v) {
        return root;
    }
    core::iter::successors(previous(newest), |table| previous(*table))
        .find_map(|table| reuse(mrb, table, v))
        .unwrap_or_else(|| {
            let table = table_after(mrb, newest.as_value());
            Lazy::set(&TABLE, mrb, table);
            grow(mrb, table, v).expect("a fresh Array accepts a push")
        })
}

/// Clear the root's slot and thread it onto the front of its table's
/// free list.
///
/// # Safety
///
/// `root` must come from a `register` on `mrb` that no `unregister` has undone:
/// a second one would hand the slot to two roots.
pub(super) unsafe fn unregister(mrb: &Mrb, &RootIndex { table, slot }: &RootIndex) {
    // SAFETY: the head holds a link, and `register` answered a slot the
    // table has.
    unsafe {
        overwrite(mrb, table, slot, next_free(table, FREE_HEAD));
        overwrite(
            mrb,
            table,
            FREE_HEAD,
            Value::from_int(mrb, slot as sys::mrb_int),
        );
    }
}

/// A table with no root yet, following `previous` in the chain.
fn table_after(mrb: &Mrb, previous: Value) -> RArray {
    let table = mrb.hidden_ary_new();
    for v in [Value::from_int(mrb, 0), previous] {
        table.push(mrb, v).expect("a fresh Array accepts a push");
    }
    table
}

/// The table filled before `table`.
fn previous(table: RArray) -> Option<RArray> {
    // SAFETY: the chain keeps every table reachable for the interpreter's
    // lifetime.
    RArray::from_value(unsafe { table.entry_unprotected(PREVIOUS) })
}

/// Record `v` in the first free slot of `table`, when it has one.
fn reuse(mrb: &Mrb, table: RArray, v: Value) -> Option<RootIndex> {
    let slot = first_free(table)?;
    // SAFETY: the head and the free slot it names are within the table
    // and hold links, and `v` belongs to `mrb`.
    unsafe {
        overwrite(mrb, table, FREE_HEAD, next_free(table, slot));
        overwrite(mrb, table, slot, v);
    }
    Some(RootIndex { table, slot })
}

/// Record `v` in a slot added to `table`, unless mruby's length limit
/// refuses it.
fn grow(mrb: &Mrb, table: RArray, v: Value) -> Option<RootIndex> {
    table.push(mrb, v).ok()?;
    Some(RootIndex {
        table,
        slot: table.len() - 1,
    })
}

/// The first free slot of `table`.
fn first_free(table: RArray) -> Option<usize> {
    // SAFETY: the head holds a link.
    crate::Fixnum::from_value(unsafe { next_free(table, FREE_HEAD) })
        .and_then(|head| usize::try_from(head.to_i64()).ok())
        .filter(|&slot| slot != 0)
}

/// The free slot that `slot` names as the next.
///
/// # Safety
///
/// `slot` must be `FREE_HEAD` or a free one: any other holds a value,
/// which this read would answer unprotected.
unsafe fn next_free(table: RArray, slot: usize) -> Value {
    // SAFETY: the caller names a slot holding a link, an integer and so
    // an immediate the collector never reclaims.
    unsafe { table.entry_unprotected(slot) }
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
        let root = |text: &[u8]| register(&mrb, mrb.str_new(text).unwrap().as_value());
        let registered = [root(b"a"), root(b"b"), root(b"c")];
        let released = registered.each_ref().map(|root| root.slot);
        for root in &registered {
            // SAFETY: `register` answered each root, unregistered once here.
            unsafe { unregister(&mrb, root) };
        }

        let texts: [&[u8]; 3] = [b"d", b"e", b"f"];
        let reused = texts.map(root);

        let mut slots = reused.each_ref().map(|root| root.slot);
        slots.sort_unstable();
        assert_eq!(
            slots, released,
            "every released slot must be reused rather than left to grow the table"
        );
        for (root, text) in reused.into_iter().zip(texts) {
            assert_eq!(
                RString::from_value(root.table.entry_value(&mrb, root.slot as isize))
                    .expect("a reused slot holds its new root")
                    .copy_bytes(),
                text
            );
        }
    }

    #[test]
    fn a_full_table_leaves_the_next_root_to_an_older_tables_free_slot() {
        let mrb = Mrb::open().expect("Mrb::open needs a staged mruby archive");
        let v = qnil().as_value();
        let depth = |root: &RootIndex| {
            core::iter::successors(Some(root.table), |table| previous(*table)).count()
        };
        let first = register(&mrb, v);
        // One table's worth of roots, mruby's default length limit.
        let mut registrations = core::iter::repeat_with(|| register(&mrb, v)).take(131072);
        assert!(
            registrations.any(|root| depth(&root) == 2),
            "the table fills"
        );
        // SAFETY: `register` answered the root, unregistered once here.
        unsafe { unregister(&mrb, &first) };

        let reused = core::iter::repeat_with(|| register(&mrb, v))
            .take(131072)
            .find(|root| depth(root) != 2)
            .expect("the newest table fills");

        assert_eq!((depth(&reused), reused.slot), (1, first.slot));
    }
}
