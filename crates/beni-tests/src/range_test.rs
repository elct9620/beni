use crate::support::open_mrb;
use beni::prelude::*;
use beni::{Ccontext, Error, FromValue, IntoValue, Range, RangeBegLen};

#[test]
fn range_new_constructs_and_reads_back_its_bounds() {
    let mrb = open_mrb();

    // An inclusive integer range round-trips its begin, end, and
    // exclude-end flag.
    let r = mrb
        .range_new(0.into_value(&mrb), 10.into_value(&mrb), false)
        .expect("a comparable integer range constructs");
    assert_eq!(r.beg::<i32>(&mrb).ok(), Some(0));
    assert_eq!(r.end::<i32>(&mrb).ok(), Some(10));
    assert!(!r.excl(&mrb));
    // A bound converts through TryConvert, so a target it misses is an Err.
    assert!(matches!(r.beg::<String>(&mrb), Err(Error::Exception(_))));
}

#[test]
fn range_new_carries_the_exclusive_flag() {
    let mrb = open_mrb();

    let r = mrb
        .range_new(1.into_value(&mrb), 5.into_value(&mrb), true)
        .expect("a comparable integer range constructs");
    assert!(r.excl(&mrb));
}

#[test]
fn range_new_surfaces_incomparable_bounds_as_err() {
    let mrb = open_mrb();

    // A String and an Integer share no ordering, so mruby raises
    // ArgumentError ("bad value for range") — protect catches it into
    // Err rather than long-jumping across FFI.
    let result = mrb.range_new(
        mrb.str_new(b"a").unwrap().as_value(),
        42.into_value(&mrb),
        false,
    );
    assert!(matches!(result, Err(Error::Exception(_))));
}

#[test]
fn from_value_downcasts_by_the_range_tag() {
    let mrb = open_mrb();
    let mut cxt = Ccontext::new(&mrb).expect("allocating the context must succeed");
    cxt.filename(c"range_test.rb");

    // A Range-tagged value downcasts to the typed handle; a non-range
    // tag rejects instead of wrapping a value the range reads would
    // misread.
    let range_val = cxt
        .load_nstring(b"(1..5)")
        .expect("the test source must compile and run");
    assert!(
        mrb.pending_exc().is_nil(),
        "building the range literal must not raise"
    );
    assert!(Range::from_value(range_val).is_some());
    assert!(Range::from_value(42.into_value(&mrb)).is_none());
}

#[test]
fn reads_track_an_exclusive_literal() {
    let mrb = open_mrb();
    let mut cxt = Ccontext::new(&mrb).expect("allocating the context must succeed");
    cxt.filename(c"range_test.rb");

    // A `(1...5)` literal is exclusive; its bounds read back unchanged.
    let r = Range::from_value(
        cxt.load_nstring(b"(1...5)")
            .expect("the test source must compile and run"),
    )
    .expect("a Range literal is Range-tagged");
    assert_eq!(r.beg::<i32>(&mrb).ok(), Some(1));
    assert_eq!(r.end::<i32>(&mrb).ok(), Some(5));
    assert!(r.excl(&mrb));
}

#[test]
fn beg_len_maps_an_in_range_slice() {
    let mrb = open_mrb();
    let mut cxt = Ccontext::new(&mrb).expect("allocating the context");
    cxt.filename(c"range_test.rb");

    // `2..7` against a length-10 collection selects 6 elements from
    // offset 2 (inclusive end, so 7 - 2 + 1). A negative end counts
    // back from the length.
    let r = Range::from_value(
        cxt.load_nstring(b"(2..7)")
            .expect("the test source must compile and run"),
    )
    .expect("a Range literal");
    assert_eq!(
        r.beg_len(&mrb, 10, false)
            .expect("an integer range never raises"),
        RangeBegLen::Ok { beg: 2, len: 6 }
    );

    let r = Range::from_value(
        cxt.load_nstring(b"(-3..-1)")
            .expect("the test source must compile and run"),
    )
    .expect("a Range literal");
    assert_eq!(
        r.beg_len(&mrb, 10, false)
            .expect("an integer range never raises"),
        RangeBegLen::Ok { beg: 7, len: 3 }
    );
}

#[test]
fn beg_len_reports_a_begin_before_the_start_as_out() {
    let mrb = open_mrb();
    let mut cxt = Ccontext::new(&mrb).expect("allocating the context");
    cxt.filename(c"range_test.rb");

    // `-20` counts back past the start of a length-10 collection, so
    // the begin offset is out of range.
    let r = Range::from_value(
        cxt.load_nstring(b"(-20..-1)")
            .expect("the test source must compile and run"),
    )
    .expect("a Range literal");
    assert_eq!(
        r.beg_len(&mrb, 10, false)
            .expect("an integer range never raises"),
        RangeBegLen::Out
    );
}

#[test]
fn beg_len_truncates_an_over_long_end() {
    let mrb = open_mrb();
    let mut cxt = Ccontext::new(&mrb).expect("allocating the context");
    cxt.filename(c"range_test.rb");

    // `2..100` overruns a length-10 collection. With truncation the end
    // clamps to the length, selecting offsets 2 through 9; without it
    // the raw bounds yield a longer span.
    let r = Range::from_value(
        cxt.load_nstring(b"(2..100)")
            .expect("the test source must compile and run"),
    )
    .expect("a Range literal");
    assert_eq!(
        r.beg_len(&mrb, 10, true)
            .expect("an integer range never raises"),
        RangeBegLen::Ok { beg: 2, len: 8 }
    );
    assert_eq!(
        r.beg_len(&mrb, 10, false)
            .expect("an integer range never raises"),
        RangeBegLen::Ok { beg: 2, len: 99 }
    );
}

#[test]
fn beg_len_saturates_a_length_past_the_configured_width() {
    let mrb = open_mrb();
    let mut cxt = Ccontext::new(&mrb).expect("allocating the context");
    cxt.filename(c"range_test.rb");

    // A length wider than the configured integer width saturates up to
    // the widest representable extent, so truncating `2..7` still selects
    // offsets 2 through 7. A wrapping cast would land on a negative
    // length, and truncation against it would report the begin as out of
    // range.
    let r = Range::from_value(
        cxt.load_nstring(b"(2..7)")
            .expect("the test source must compile and run"),
    )
    .expect("a Range literal");
    assert_eq!(
        r.beg_len(&mrb, usize::MAX, true)
            .expect("an integer range never raises"),
        RangeBegLen::Ok { beg: 2, len: 6 }
    );
}

#[test]
fn beg_len_rejects_a_non_range_as_mismatch() {
    let mrb = open_mrb();

    // A non-Range receiver wrapped through the unchecked cast reports a
    // type mismatch rather than reading a malformed field.
    let not_a_range = unsafe { Range::from_value_unchecked(42.into_value(&mrb)) };
    assert_eq!(
        not_a_range
            .beg_len(&mrb, 10, false)
            .expect("a mismatch is a return, not a raise"),
        RangeBegLen::TypeMismatch
    );
}

#[test]
fn a_range_nothing_initialized_is_no_range_handle() {
    let mrb = open_mrb();
    let bare = mrb
        .eval::<beni::Value>("Range.allocate")
        .expect("allocating a Range runs");

    assert!(Range::from_value(bare).is_none());
    match <Range as beni::TryConvert>::try_convert(bare, &mrb) {
        Err(Error::Exception(exc)) => {
            assert_eq!(exc.classname(&mrb), "ArgumentError");
            assert_eq!(Error::Exception(exc).message(&mrb), "uninitialized range");
        }
        Err(other) => panic!("surfaced a non-exception error: {other:?}"),
        Ok(_) => panic!("an uninitialized Range must not convert"),
    }

    let set_up = mrb
        .eval::<beni::Value>("r = Range.allocate; r.__send__(:initialize, 1, 2); r")
        .expect("initializing an allocated Range runs");
    let range = Range::from_value(set_up).expect("an initialized Range downcasts");
    assert_eq!(range.end::<i32>(&mrb).ok(), Some(2));
}
