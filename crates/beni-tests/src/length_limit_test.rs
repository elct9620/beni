//! mruby's string and array length limits reached from Rust: each
//! surfaces as an `Err` carrying `ArgumentError`, never a raise across
//! Rust frames.

use crate::support::open_mrb;
use beni::prelude::*;
use beni::{Error, Mrb, RHash, TryIntoValue, Value};

/// One element past mruby's default `MRB_ARY_LENGTH_MAX`, which every
/// verification config keeps.
const PAST_ARRAY_LIMIT: usize = 131_073;

fn assert_argument_error(mrb: &Mrb, err: &Error) {
    let class = mrb
        .exc_get(c"ArgumentError")
        .expect("a core exception class");
    assert!(err.is_kind_of(mrb, class), "got {}", err.message(mrb));
}

#[test]
fn an_array_past_the_length_limit_is_an_err() {
    let mrb = open_mrb();

    let Err(err) = mrb.ary_new_capa(PAST_ARRAY_LIMIT) else {
        panic!("the capacity is past the limit");
    };
    assert_argument_error(&mrb, &err);

    let values = vec![beni::value::qnil().as_value(); PAST_ARRAY_LIMIT];
    let Err(err) = mrb.ary_new_from_values(&values) else {
        panic!("the values are past the limit");
    };
    assert_argument_error(&mrb, &err);
}

#[test]
fn a_vec_past_the_length_limit_fails_to_convert() {
    let mrb = open_mrb();

    let err = vec![0_i32; PAST_ARRAY_LIMIT]
        .try_into_value(&mrb)
        .expect_err("the Vec is past the limit");
    assert_argument_error(&mrb, &err);
}

#[test]
fn an_operation_handed_a_vec_past_the_limit_returns_its_err() {
    let mrb = open_mrb();
    let ary = mrb.ary_new();

    let err = ary
        .push(&mrb, vec![0_i32; PAST_ARRAY_LIMIT])
        .expect_err("the element fails to convert");
    assert_argument_error(&mrb, &err);
    assert!(ary.is_empty());

    let err = ary
        .as_value()
        .funcall::<_, _, Value>(&mrb, "push", (vec![0_i32; PAST_ARRAY_LIMIT],))
        .expect_err("the argument fails to convert");
    assert_argument_error(&mrb, &err);
}

fn too_long(_mrb: &Mrb, _self: Value) -> Vec<i32> {
    vec![0; PAST_ARRAY_LIMIT]
}

#[test]
fn a_method_returning_a_vec_past_the_limit_raises_to_its_caller() {
    let mrb = open_mrb();
    mrb.define_global_function("too_long", beni::method!(too_long, 0))
        .expect("registering the method succeeds");

    let class = mrb
        .eval::<String>("begin; too_long; rescue ArgumentError => e; e.class.to_s; end")
        .expect("the raise is rescued in Ruby");
    assert_eq!(class, "ArgumentError");
}

#[test]
fn keys_and_values_past_the_length_limit_are_an_err() {
    let mrb = open_mrb();
    let hash: RHash = mrb
        .eval(&format!(
            "h = {{}}; {PAST_ARRAY_LIMIT}.times {{ |i| h[i] = i }}; h"
        ))
        .expect("a Hash past the array limit");

    let Err(err) = hash.keys(&mrb) else {
        panic!("too many keys");
    };
    assert_argument_error(&mrb, &err);
    let Err(err) = hash.values(&mrb) else {
        panic!("too many values");
    };
    assert_argument_error(&mrb, &err);
}

#[test]
fn foreach_over_more_pairs_than_its_buffer_holds_is_an_err() {
    let mrb = open_mrb();
    let pairs = PAST_ARRAY_LIMIT / 2 + 1;
    let hash: RHash = mrb
        .eval(&format!("h = {{}}; {pairs}.times {{ |i| h[i] = i }}; h"))
        .expect("a Hash whose pairs overflow one Array");

    let err = hash
        .foreach(&mrb, |_: Value, _: Value| Ok(beni::ForEach::Continue))
        .expect_err("the pair buffer is past the limit");
    assert_argument_error(&mrb, &err);
}

/// mruby builds with no string limit for Linux, Apple, and the BSDs, and
/// with a 1 MiB one elsewhere; the float32 verification config sets it.
/// Where the limit holds the string is rejected, and elsewhere it builds.
#[test]
fn a_string_past_the_length_limit_is_an_err_where_the_limit_holds() {
    let mrb = open_mrb();
    let len = 1 << 20;

    match mrb.str_buf_new(len) {
        Ok(s) => assert!(s.is_empty()),
        Err(err) => assert_argument_error(&mrb, &err),
    }
    let bytes = vec![b'x'; len];
    match mrb.str_new(&bytes) {
        Ok(s) => assert_eq!(s.len(), len),
        Err(err) => assert_argument_error(&mrb, &err),
    }
    match "x".repeat(len).try_into_value(&mrb) {
        Ok(v) => assert_eq!(v.to_string(&mrb).len(), len),
        Err(err) => assert_argument_error(&mrb, &err),
    }
    let half = mrb.str_new(&bytes[..len / 2]).unwrap();
    match half.plus(&mrb, half) {
        Ok(s) => assert_eq!(s.len(), len),
        Err(err) => assert_argument_error(&mrb, &err),
    }
}

#[test]
fn an_error_message_past_the_string_limit_builds_its_argument_error() {
    let mrb = open_mrb();
    let runtime_error = mrb
        .exc_get(c"RuntimeError")
        .expect("a core exception class");

    let err = Error::new(&mrb, runtime_error, &"x".repeat(1 << 20));

    if !err.is_kind_of(&mrb, runtime_error) {
        assert_argument_error(&mrb, &err);
    }
}
