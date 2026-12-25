use crate::support::open_mrb;
use crate::support::OwnedBytes;
use beni::prelude::*;
use beni::{FromValue, Mrb, RString};

/// Current arena index — mruby's save helper only reads it.
fn arena_index(mrb: &Mrb) -> core::ffi::c_int {
    // SAFETY: `mrb` is alive by the borrow.
    unsafe { beni::sys::mrb_gc_arena_save_func(mrb.as_ptr()) }
}

#[test]
fn scope_drop_restores_the_arena_index() {
    let mrb = open_mrb();
    let before = arena_index(&mrb);

    {
        let _scope = mrb.arena_scope();
        for _ in 0..8 {
            let _ = mrb.str_new(b"arena growth").unwrap();
        }
        assert!(
            arena_index(&mrb) > before,
            "allocations inside the scope must grow the arena"
        );
    }

    assert_eq!(
        arena_index(&mrb),
        before,
        "dropping the scope must restore the arena index"
    );
}

#[test]
fn escape_restores_the_arena_and_protects_the_survivor() {
    let mrb = open_mrb();
    let before = arena_index(&mrb);

    let scope = mrb.arena_scope();
    let _noise = mrb.str_new(b"released with the scope").unwrap();
    let survivor = scope.escape(mrb.str_new(b"survivor").unwrap().as_value());

    assert_eq!(
        arena_index(&mrb),
        before + 1,
        "escape must restore the arena and re-protect exactly one slot"
    );

    // The re-protected slot keeps the survivor alive across a
    // full GC.
    // SAFETY: `mrb` is alive.
    unsafe { beni::sys::mrb_full_gc(mrb.as_ptr()) };
    // The survivor's bytes are still readable after the GC.
    let survived = RString::from_value(survivor).expect("the survivor is String-tagged");
    assert_eq!(survived.owned_bytes(&mrb), b"survivor");
}

#[test]
fn an_escaped_survivor_counts_as_created_in_the_opening_context() {
    let mrb = open_mrb();
    let before = arena_index(&mrb);

    // The inner survivor lands in the outer scope's region, so
    // the outer drop releases it — the spec's "counts as created
    // where its scope was opened".
    let outer = mrb.arena_scope();
    let inner = mrb.arena_scope();
    let _survivor = inner.escape(mrb.str_new(b"outer-owned").unwrap().as_value());
    drop(outer);

    assert_eq!(
        arena_index(&mrb),
        before,
        "dropping the outer scope must release the escaped survivor's slot"
    );
}

#[test]
fn a_scope_ending_after_an_earlier_one_releases_nothing_more() {
    let mrb = open_mrb();
    let before = arena_index(&mrb);

    let outer = mrb.arena_scope();
    let _ = mrb.str_new(b"between the openings").unwrap();
    let inner = mrb.arena_scope();
    drop(outer);
    drop(inner);

    assert_eq!(
        arena_index(&mrb),
        before,
        "the later end must not raise the index the earlier end lowered"
    );
}

#[test]
fn escape_after_an_earlier_scope_ended_protects_only_its_survivor() {
    let mrb = open_mrb();
    let before = arena_index(&mrb);

    let outer = mrb.arena_scope();
    let _ = mrb.str_new(b"between the openings").unwrap();
    let inner = mrb.arena_scope();
    drop(outer);
    let made = arena_index(&mrb);
    let survivor = inner.escape(mrb.str_new(b"survivor").unwrap().as_value());

    assert_eq!(made, before, "the earlier end must lower the index");
    assert!(
        arena_index(&mrb) <= made + 2,
        "escape must protect nothing beyond its survivor"
    );
    // SAFETY: `mrb` is alive.
    unsafe { beni::sys::mrb_full_gc(mrb.as_ptr()) };
    let survived = RString::from_value(survivor).expect("the survivor is String-tagged");
    assert_eq!(survived.owned_bytes(&mrb), b"survivor");
}
