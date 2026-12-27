//! The class registered for each path a `TypedData` type names, and what
//! a Ruby program can do to it.

use crate::support::open_mrb;
use beni::prelude::*;
use beni::value::Lazy;
use beni::{DataType, Error, Mrb, RClass, TryConvert, TypedData};
use core::ffi::CStr;
use std::collections::HashMap;
use std::sync::Mutex;

/// The `Lazy` holding the class registered for `path`, one per path.
fn registered(path: &'static CStr) -> &'static Lazy<RClass> {
    static CLASSES: Mutex<Option<HashMap<&'static CStr, &'static Lazy<RClass>>>> = Mutex::new(None);
    let mut classes = CLASSES.lock().expect("no case panics holding the classes");
    classes
        .get_or_insert_with(HashMap::new)
        .entry(path)
        .or_insert_with(|| Box::leak(Box::new(Lazy::new(|_| panic!("unregistered class")))))
}

fn register(mrb: &Mrb, path: &'static CStr) -> Result<RClass, Error> {
    mrb.register_class(registered(path), path)
}

fn held(mrb: &Mrb, path: &'static CStr) -> Option<RClass> {
    Lazy::try_get_inner(registered(path), mrb)
}

fn define(mrb: &Mrb, source: &str) {
    mrb.eval::<beni::Value>(source)
        .expect("defining the classes must succeed");
}

fn class(mrb: &Mrb, path: &str) -> RClass {
    let value = mrb.eval::<beni::Value>(path).expect("the class is defined");
    RClass::try_convert(value, mrb).expect("the constant is a class")
}

struct HandWritten;
static HAND_WRITTEN: DataType<HandWritten> = DataType::new(c"BeniRegisteredHandWritten");

// SAFETY: `register_classes` makes the class `class` returns a data class,
// and no value wraps before the test calls it.
unsafe impl TypedData for HandWritten {
    fn class(mrb: &Mrb) -> RClass {
        mrb.class_get(c"BeniRegisteredHandWritten")
            .expect("the test defines it before naming it")
    }

    fn data_type() -> &'static DataType<Self> {
        &HAND_WRITTEN
    }
}

#[test]
fn a_registered_path_returns_its_class_as_a_data_class() {
    let mrb = open_mrb();
    define(&mrb, "class BeniRegisteredPoint; end");

    let resolved = register(&mrb, c"BeniRegisteredPoint").expect("names a class");

    assert!(held(&mrb, c"BeniRegisteredPoint")
        .is_some_and(|held| held.as_value().is_equal(&mrb, resolved.as_value())));
    let err = mrb
        .eval::<beni::Value>("BeniRegisteredPoint.new")
        .expect_err("the registered class has its allocator undefined");
    assert_eq!(
        err.message(&mrb),
        "allocator undefined for BeniRegisteredPoint"
    );
}

#[test]
fn a_nested_path_resolves_one_constant_per_segment() {
    let mrb = open_mrb();
    define(&mrb, "module BeniRegisteredOuter; class Inner; end; end");

    let resolved = register(&mrb, c"BeniRegisteredOuter::Inner").expect("names a nested class");

    assert!(resolved
        .as_value()
        .is_equal(&mrb, class(&mrb, "BeniRegisteredOuter::Inner").as_value()));
}

#[test]
fn an_unregistered_path_holds_nothing() {
    let mrb = open_mrb();
    define(&mrb, "class BeniRegisteredNever; end");

    assert!(held(&mrb, c"BeniRegisteredNever").is_none());
}

#[test]
fn reading_an_unregistered_path_runs_no_ruby_a_program_defines() {
    let mrb = open_mrb();
    define(
        &mrb,
        "class BeniRegisteredHeld; end; class BeniRegisteredUnheld; end",
    );
    register(&mrb, c"BeniRegisteredHeld").expect("names a class");
    define(
        &mrb,
        "class Hash; def default(*) = $beni_default_ran = true; end",
    );

    let held = held(&mrb, c"BeniRegisteredUnheld");

    assert!(held.is_none());
    assert!(mrb
        .eval::<beni::Value>("$beni_default_ran")
        .expect("reading a global succeeds")
        .is_nil());
}

#[test]
fn a_path_naming_no_class_holds_nothing() {
    let mrb = open_mrb();
    define(&mrb, "BeniRegisteredNotAClass = 1");

    let missing =
        register(&mrb, c"BeniRegisteredMissing").expect_err("no constant is bound under the path");
    let not_a_class =
        register(&mrb, c"BeniRegisteredNotAClass").expect_err("the constant is not a class");
    let rejected = register(&mrb, c"String").expect_err("a string's layout cannot be a data class");

    assert!(missing.message(&mrb).contains("BeniRegisteredMissing"));
    assert_eq!(not_a_class.message(&mrb), "1 is not a class");
    assert!(rejected
        .message(&mrb)
        .contains("can't make a class a data class"));
    assert!(held(&mrb, c"BeniRegisteredMissing").is_none());
    assert!(held(&mrb, c"BeniRegisteredNotAClass").is_none());
}

#[test]
fn a_path_segment_no_constant_can_be_named_is_rejected() {
    let mrb = open_mrb();
    let attached = beni::RObject::from_value(
        mrb.eval::<beni::Value>("o = Object.new; o.singleton_class; o")
            .expect("an object with a singleton class"),
    )
    .expect("Object.new returns an object");
    mrb.gv_set(c"$beni_registered_holder", attached.as_value())
        .expect("assigning a global succeeds");
    define(
        &mrb,
        "BeniRegisteredHolder = $beni_registered_holder.singleton_class",
    );

    let rejected = register(&mrb, c"BeniRegisteredHolder::__attached__")
        .expect_err("a segment Ruby could not write as a constant is rejected");

    assert_eq!(rejected.message(&mrb), "wrong constant name __attached__");
}

#[test]
fn registering_a_path_again_replaces_the_class_it_holds() {
    let mrb = open_mrb();
    define(&mrb, "class BeniRegisteredFirst; end");
    register(&mrb, c"BeniRegisteredFirst").expect("names a class");
    define(
        &mrb,
        "BeniRegisteredOther = Class.new; Object.const_set(:BeniRegisteredFirst, BeniRegisteredOther)",
    );

    let replaced =
        register(&mrb, c"BeniRegisteredFirst").expect("the path now names the other class");

    assert!(replaced
        .as_value()
        .is_equal(&mrb, class(&mrb, "BeniRegisteredOther").as_value()));
}

#[test]
fn no_ruby_program_reaches_the_record_through_a_global() {
    let mrb = open_mrb();
    define(&mrb, "class BeniRegisteredGuarded; end");
    let resolved = register(&mrb, c"BeniRegisteredGuarded").expect("names a class");

    define(&mrb, "$beni_lazy = nil; beni_lazy = nil");

    assert!(held(&mrb, c"BeniRegisteredGuarded")
        .is_some_and(|held| held.as_value().is_equal(&mrb, resolved.as_value())));
}

#[test]
fn each_interpreter_holds_its_own_record() {
    let first = open_mrb();
    let second = open_mrb();
    define(&first, "class BeniRegisteredPerState; end");
    define(&second, "class BeniRegisteredPerState; end");

    register(&first, c"BeniRegisteredPerState").expect("names a class");

    assert!(held(&first, c"BeniRegisteredPerState").is_some());
    assert!(held(&second, c"BeniRegisteredPerState").is_none());
}

#[test]
fn a_hand_written_implementation_registers_the_class_it_names() {
    let mrb = open_mrb();
    define(&mrb, "class BeniRegisteredHandWritten; end");

    HandWritten::register_classes(&mrb).expect("the class accepts a data layout");

    let wrapped = mrb.wrap(HandWritten);
    assert!(wrapped
        .as_value()
        .is_kind_of(&mrb, class(&mrb, "BeniRegisteredHandWritten")));
    let err = mrb
        .eval::<beni::Value>("BeniRegisteredHandWritten.new")
        .expect_err("registering undefines the default allocator");
    assert_eq!(
        err.message(&mrb),
        "allocator undefined for BeniRegisteredHandWritten"
    );
}

#[test]
fn the_record_keeps_its_class_through_a_collection() {
    let mrb = open_mrb();
    define(&mrb, "class BeniRegisteredHeld; end");
    let resolved = register(&mrb, c"BeniRegisteredHeld").expect("names a class");

    define(&mrb, "Object.const_set(:BeniRegisteredHeld, Class.new)");
    mrb.gc_start();

    let held = held(&mrb, c"BeniRegisteredHeld")
        .expect("the record still holds the class the constant let go of");
    assert!(held.as_value().is_equal(&mrb, resolved.as_value()));
    assert_eq!(
        held.name(&mrb),
        "BeniRegisteredHeld",
        "the class is alive enough to return its own name"
    );
}
