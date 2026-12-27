use crate::support::open_mrb;
use crate::support::OwnedBytes;
use beni::prelude::*;
use beni::{Error, FromValue, Mrb, RString, Value};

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

/// Collect, then allocate enough to reuse every slot the collection freed.
fn reuse_freed_slots(mrb: &Mrb) {
    mrb.gc_start();
    for _ in 0..50 {
        mrb.str_new(b"unrelated").unwrap();
    }
}

#[test]
fn an_escaped_error_keeps_its_exception() {
    let mrb = open_mrb();
    let before = arena_index(&mrb);

    let scope = mrb.arena_scope();
    let _noise = mrb.str_new(b"released with the scope").unwrap();
    let err = scope.escape(Error::new(
        &mrb,
        mrb.exception_runtime_error().unwrap(),
        "kept",
    ));

    assert_eq!(arena_index(&mrb), before + 1);
    reuse_freed_slots(&mrb);
    assert_eq!(err.message(&mrb), "kept");
}

#[test]
fn an_escaped_result_keeps_whichever_variant_it_holds() {
    let mrb = open_mrb();

    let scope = mrb.arena_scope();
    let ok: Result<RString, Error> = scope.escape(mrb.str_new(b"value"));
    let scope = mrb.arena_scope();
    let err: Result<Value, Error> = scope.escape(Err(Error::new(
        &mrb,
        mrb.exception_runtime_error().unwrap(),
        "error",
    )));

    reuse_freed_slots(&mrb);
    assert_eq!(ok.unwrap().owned_bytes(&mrb), b"value");
    assert_eq!(err.unwrap_err().message(&mrb), "error");
}

#[test]
fn escaping_what_holds_no_value_protects_nothing() {
    let mrb = open_mrb();
    let before = arena_index(&mrb);

    let scope = mrb.arena_scope();
    let _noise = mrb.str_new(b"released with the scope").unwrap();
    let done: Result<(), Error> = scope.escape(Ok(()));
    assert!(done.is_ok());
    mrb.arena_scope().escape(());
    mrb.arena_scope()
        .escape(Error::Panic("no exception".into()));

    assert_eq!(arena_index(&mrb), before);
}
