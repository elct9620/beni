//! Virtual globals, from mruby 4.1: a global backed by a Rust getter and
//! setter instead of a stored value.

use crate::support::open_mrb;
use beni::{gv_getter, gv_setter, Error, Mrb, Value};
use std::sync::atomic::{AtomicI32, Ordering};

fn answer(_mrb: &Mrb) -> i32 {
    42
}

fn other_answer(_mrb: &Mrb) -> i32 {
    7
}

fn ignore(_mrb: &Mrb, _val: Value) {}

fn reject(mrb: &Mrb, _val: Value) -> Result<(), Error> {
    Err(Error::new(mrb, mrb.exception_name_error()?, "read-only"))
}

fn fail(mrb: &Mrb) -> Result<i32, Error> {
    Err(Error::new(
        mrb,
        mrb.exception_runtime_error()?,
        "getter failed",
    ))
}

fn explode(_mrb: &Mrb) -> i32 {
    panic!("getter exploded")
}

fn rescued(mrb: &Mrb, source: &str) -> String {
    mrb.eval::<String>(&format!(
        "begin; {source}; 'none'; rescue => e; \"#{{e.class}}: #{{e.message}}\"; end"
    ))
    .expect("the rescue evaluates")
}

#[test]
fn ruby_and_the_handle_read_through_the_getter() {
    let mrb = open_mrb();
    mrb.gv_define_virtual(c"$answer", gv_getter!(answer), gv_setter!(ignore))
        .expect("the definition succeeds");

    assert_eq!(mrb.eval::<i32>("$answer").unwrap(), 42);
    assert_eq!(mrb.gv_get::<_, i32>(c"$answer").unwrap(), 42);
}

static ASSIGNED: AtomicI32 = AtomicI32::new(0);

fn record(_mrb: &Mrb, val: i32) {
    ASSIGNED.store(val, Ordering::SeqCst);
}

#[test]
fn an_assignment_goes_to_the_setter_and_is_not_stored() {
    let mrb = open_mrb();
    mrb.gv_define_virtual(c"$sink", gv_getter!(answer), gv_setter!(record))
        .expect("the definition succeeds");

    assert_eq!(mrb.eval::<i32>("$sink = 5; $sink").unwrap(), 42);
    assert_eq!(ASSIGNED.load(Ordering::SeqCst), 5);
    mrb.gv_set(c"$sink", 9)
        .expect("the setter accepts an integer");
    assert_eq!(ASSIGNED.load(Ordering::SeqCst), 9);
}

#[test]
fn a_getter_err_is_raised_to_ruby_and_returned_to_the_handle() {
    let mrb = open_mrb();
    mrb.gv_define_virtual(c"$failing", gv_getter!(fail), gv_setter!(ignore))
        .expect("the definition succeeds");

    assert_eq!(rescued(&mrb, "$failing"), "RuntimeError: getter failed");
    assert!(mrb.gv_get::<_, Value>(c"$failing").is_err());
}

#[test]
fn a_setter_err_makes_the_global_read_only() {
    let mrb = open_mrb();
    mrb.gv_define_virtual(c"$fixed", gv_getter!(answer), gv_setter!(reject))
        .expect("the definition succeeds");

    assert_eq!(rescued(&mrb, "$fixed = 1"), "NameError: read-only");
    assert!(mrb.gv_set(c"$fixed", 1).is_err());
    assert_eq!(mrb.eval::<i32>("$fixed").unwrap(), 42);
}

#[test]
fn a_value_the_setter_cannot_take_raises_its_conversion_error() {
    let mrb = open_mrb();
    mrb.gv_define_virtual(c"$typed", gv_getter!(answer), gv_setter!(record))
        .expect("the definition succeeds");

    assert!(rescued(&mrb, "$typed = 'text'").starts_with("TypeError: "));
}

#[test]
fn a_panic_is_raised_as_runtime_error_carrying_its_message() {
    let mrb = open_mrb();
    mrb.gv_define_virtual(c"$exploding", gv_getter!(explode), gv_setter!(ignore))
        .expect("the definition succeeds");

    assert_eq!(rescued(&mrb, "$exploding"), "RuntimeError: getter exploded");
}

#[test]
fn a_definition_replaces_a_stored_or_virtual_global_of_the_name() {
    let mrb = open_mrb();
    mrb.gv_set(c"$replaced", 1).expect("the global stores");
    mrb.gv_define_virtual(c"$replaced", gv_getter!(answer), gv_setter!(ignore))
        .expect("the definition succeeds");
    assert_eq!(mrb.eval::<i32>("$replaced").unwrap(), 42);

    mrb.gv_define_virtual(c"replaced", gv_getter!(other_answer), gv_setter!(ignore))
        .expect("a name without `$` names the same global");
    assert_eq!(mrb.eval::<i32>("$replaced").unwrap(), 7);
}

#[test]
fn removal_drops_the_getter_and_setter() {
    let mrb = open_mrb();
    mrb.gv_define_virtual(c"$removed", gv_getter!(answer), gv_setter!(reject))
        .expect("the definition succeeds");
    mrb.gv_remove(c"$removed");

    assert!(mrb.eval::<Option<i32>>("$removed").unwrap().is_none());
    assert_eq!(mrb.eval::<i32>("$removed = 3; $removed").unwrap(), 3);
}

#[test]
fn a_virtual_global_is_defined_and_listed() {
    let mrb = open_mrb();
    mrb.gv_define_virtual(c"$listed", gv_getter!(answer), gv_setter!(ignore))
        .expect("the definition succeeds");

    assert_eq!(
        mrb.eval::<String>("defined?($listed)").unwrap(),
        "global-variable"
    );
    assert!(mrb
        .eval::<bool>("global_variables.include?(:$listed)")
        .unwrap());
}
