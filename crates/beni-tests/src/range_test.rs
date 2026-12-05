use crate::support::{open_mrb, pending_exception};
use beni::prelude::*;
use beni::{Ccontext, Error, FromValue, IntoValue, Range};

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
        pending_exception(&mrb).is_nil(),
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

/// The slice `source`'s Range covers of a collection `length` long.
fn beg_len(mrb: &beni::Mrb, source: &str, length: usize) -> Result<(usize, usize), Error> {
    let r: Range = mrb.eval(source).expect("a Range literal");
    r.beg_len(mrb, length)
}

#[test]
fn beg_len_resolves_bounds_against_the_length() {
    let mrb = open_mrb();

    // An inclusive end selects through it; a negative bound counts back
    // from the length; a missing bound stands in for the first or last
    // index.
    assert_eq!(beg_len(&mrb, "2..7", 10).unwrap(), (2, 6));
    assert_eq!(beg_len(&mrb, "2...7", 10).unwrap(), (2, 5));
    assert_eq!(beg_len(&mrb, "-3..-1", 10).unwrap(), (7, 3));
    assert_eq!(beg_len(&mrb, "2..", 10).unwrap(), (2, 8));
    assert_eq!(beg_len(&mrb, "..7", 10).unwrap(), (0, 8));
    // An end before the begin selects nothing.
    assert_eq!(beg_len(&mrb, "5..2", 10).unwrap(), (5, 0));
}

#[test]
fn beg_len_takes_an_end_past_the_length_as_given() {
    let mrb = open_mrb();

    // Neither end is clamped to the length, as magnus's (CRuby's
    // `err = 1`) slice leaves it.
    assert_eq!(beg_len(&mrb, "2..100", 10).unwrap(), (2, 99));
    assert_eq!(beg_len(&mrb, "20..30", 10).unwrap(), (20, 11));
}

#[test]
fn beg_len_answers_a_begin_before_the_start_as_range_error() {
    let mrb = open_mrb();

    let Err(err) = beg_len(&mrb, "-20..-1", 10) else {
        panic!("a begin before the start is out of range");
    };
    let range_error = mrb.exc_get(c"RangeError").unwrap();
    assert!(err.is_kind_of(&mrb, range_error));
    assert_eq!(err.message(&mrb), "-20..-1 out of range");
}

#[test]
fn beg_len_answers_a_non_integer_bound_as_type_error() {
    let mrb = open_mrb();

    let Err(err) = beg_len(&mrb, "'a'..'c'", 10) else {
        panic!("a String bound has no integer coercion");
    };
    let type_error = mrb.exc_get(c"TypeError").unwrap();
    assert!(err.is_kind_of(&mrb, type_error));
}

#[test]
fn beg_len_saturates_a_length_past_the_configured_width() {
    let mrb = open_mrb();

    // A length wider than the configured integer width saturates up to
    // the widest representable extent. A wrapping cast would land on a
    // negative length, and `-3` counted back from it would fall before
    // the start.
    let widest = beni::sys::mrb_int::MAX as usize;
    assert_eq!(
        beg_len(&mrb, "-3..-1", usize::MAX).unwrap(),
        (widest - 3, 3)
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

#[test]
fn a_rust_range_converts_into_a_ruby_range() {
    use beni::TryIntoValue;
    let mrb = open_mrb();
    let render = |value: beni::Value| value.inspect(&mrb);

    assert_eq!(render((1..3).try_into_value(&mrb).unwrap()), "1...3");
    assert_eq!(render((1..=3).try_into_value(&mrb).unwrap()), "1..3");
    assert_eq!(render((1..).try_into_value(&mrb).unwrap()), "1..");
    assert_eq!(render((..3).try_into_value(&mrb).unwrap()), "...3");
    assert_eq!(render((..=3).try_into_value(&mrb).unwrap()), "..3");
    assert_eq!(render((..).try_into_value(&mrb).unwrap()), "..");

    let one = 1.into_value(&mrb);
    let text = mrb.str_new(b"a").unwrap().as_value();
    let err = (one..text)
        .try_into_value(&mrb)
        .expect_err("an Integer and a String do not compare");
    assert_eq!(err.message(&mrb), "bad value for range");
}
