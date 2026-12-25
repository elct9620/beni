//! `#[beni::wrap]` / `#[derive(beni::TypedData)]`: what the generated
//! implementation does with the class it names.

use crate::support::open_mrb;
use beni::prelude::*;
use beni::{Mrb, RClass, TryConvert, TypedData};
use std::panic::{catch_unwind, AssertUnwindSafe};

#[beni::wrap(class = "BeniWrapOuter::Inner")]
struct Nested;

#[beni::wrap(class = "BeniWrapDefaultName")]
struct DefaultName;

#[beni::wrap(class = "BeniWrapDefaultName", name = "BeniWrapCustom")]
struct CustomName;

#[beni::wrap(class = "BeniWrapMissing")]
struct Missing;

#[beni::wrap(class = "String")]
struct Stringly;

#[beni::wrap(class = "BeniWrapBase")]
struct Based;

#[beni::wrap(class = "BeniWrapUnregistered")]
struct Unregistered;

#[derive(beni::TypedData)]
#[beni(class = "BeniWrapShape")]
enum Shape {
    #[beni(class = "BeniWrapShape::Circle")]
    Circle,
    Square,
}

#[derive(beni::TypedData)]
#[beni(class = "BeniWrapSign")]
enum Sign {
    #[beni(class = "BeniWrapSign::Plus")]
    Plus,
    #[beni(class = "BeniWrapSign::Minus")]
    Minus,
}

fn define(mrb: &Mrb, source: &str) {
    mrb.eval::<beni::Value>(source)
        .expect("defining the classes must succeed");
}

fn class(mrb: &Mrb, path: &str) -> RClass {
    let value = mrb.eval::<beni::Value>(path).expect("the class is defined");
    RClass::try_convert(value, mrb).expect("the constant is a class")
}

fn panic_message(payload: Box<dyn std::any::Any + Send>) -> String {
    match payload.downcast::<String>() {
        Ok(message) => *message,
        Err(payload) => payload.downcast::<&str>().map(|m| m.to_string()).unwrap(),
    }
}

#[test]
fn a_nested_path_names_its_class_and_prepares_it_to_carry_data() {
    let mrb = open_mrb();
    define(&mrb, "module BeniWrapOuter; class Inner; end; end");
    Nested::register_classes(&mrb).expect("the path names a class");

    let wrapped = mrb.wrap(Nested);

    let inner = class(&mrb, "BeniWrapOuter::Inner");
    assert!(wrapped.as_value().is_kind_of(&mrb, inner));
    let err = mrb
        .eval::<beni::Value>("BeniWrapOuter::Inner.new")
        .expect_err("the named class has its allocator undefined");
    assert_eq!(
        err.message(&mrb),
        "allocator undefined for BeniWrapOuter::Inner"
    );
}

#[test]
fn the_data_type_is_named_after_the_class_unless_named_otherwise() {
    let mrb = open_mrb();
    define(&mrb, "class BeniWrapDefaultName; end");
    CustomName::register_classes(&mrb).expect("the path names a class");
    DefaultName::register_classes(&mrb).expect("the path names a class");

    let custom = mrb.wrap(CustomName).as_value();
    let default = mrb.wrap(DefaultName).as_value();

    let err = <&DefaultName>::try_convert(custom, &mrb).err().unwrap();
    assert!(err
        .message(&mrb)
        .ends_with("(expected BeniWrapDefaultName)"));
    let err = <&CustomName>::try_convert(default, &mrb).err().unwrap();
    assert!(err.message(&mrb).ends_with("(expected BeniWrapCustom)"));
}

#[test]
fn a_path_naming_no_class_surfaces_an_error() {
    let mrb = open_mrb();
    define(&mrb, "BeniWrapMissing = 1");

    let err = Missing::register_classes(&mrb).expect_err("the path names no class");

    assert_eq!(err.message(&mrb), "1 is not a class");
}

#[test]
fn a_class_with_a_built_in_layout_surfaces_an_error() {
    let mrb = open_mrb();

    let err =
        Stringly::register_classes(&mrb).expect_err("a string's layout cannot be a data class");

    assert!(err
        .message(&mrb)
        .contains("can't make a class a data class"));
    assert!(
        mrb.eval::<beni::Value>("String.new").is_ok(),
        "a refused class keeps its allocator"
    );
}

#[test]
fn each_variant_wraps_as_its_own_class_or_the_types() {
    let mrb = open_mrb();
    define(&mrb, "class BeniWrapShape; class Circle < self; end; end");
    Shape::register_classes(&mrb).expect("both paths name classes");

    let circle = mrb.wrap(Shape::Circle).as_value();
    let square = mrb.wrap(Shape::Square).as_value();

    assert_eq!(circle.classname(&mrb), "BeniWrapShape::Circle");
    assert_eq!(square.classname(&mrb), "BeniWrapShape");
}

#[test]
fn an_enum_whose_every_variant_names_a_class_wraps_each_as_it() {
    let mrb = open_mrb();
    define(
        &mrb,
        "class BeniWrapSign; class Plus < self; end; class Minus < self; end; end",
    );
    Sign::register_classes(&mrb).expect("every path names a class");

    let plus = mrb.wrap(Sign::Plus).as_value();
    let minus = mrb.wrap(Sign::Minus).as_value();

    assert_eq!(plus.classname(&mrb), "BeniWrapSign::Plus");
    assert_eq!(minus.classname(&mrb), "BeniWrapSign::Minus");
}

#[test]
fn a_subclass_defined_before_the_class_is_named_cannot_be_wrapped_into() {
    let mrb = open_mrb();
    define(
        &mrb,
        "class BeniWrapBase; end; class BeniWrapEarly < BeniWrapBase; end",
    );
    let early = class(&mrb, "BeniWrapEarly");
    Based::register_classes(&mrb).expect("the path names a class");

    let wrapped = catch_unwind(AssertUnwindSafe(|| mrb.wrap_as(Based, early)));

    assert!(wrapped.is_err(), "the earlier subclass is no data class");
}

#[test]
fn a_subclass_defined_after_the_class_is_named_carries_data() {
    let mrb = open_mrb();
    define(&mrb, "class BeniWrapBase; end");
    Based::register_classes(&mrb).expect("the path names a class");
    define(&mrb, "class BeniWrapLate < BeniWrapBase; end");
    let late = class(&mrb, "BeniWrapLate");

    let wrapped = mrb.wrap_as(Based, late);

    assert!(wrapped.as_value().is_kind_of(&mrb, late));
}

#[test]
fn each_interpreter_resolves_its_own_class() {
    let first = open_mrb();
    let second = open_mrb();
    define(&first, "module BeniWrapOuter; class Inner; end; end");
    define(&second, "module BeniWrapOuter; class Inner; end; end");
    Nested::register_classes(&first).expect("the path names a class");
    Nested::register_classes(&second).expect("the path names a class");

    let in_first = first.wrap(Nested);
    let in_second = second.wrap(Nested);

    assert!(in_first
        .as_value()
        .is_kind_of(&first, class(&first, "BeniWrapOuter::Inner")));
    assert!(in_second
        .as_value()
        .is_kind_of(&second, class(&second, "BeniWrapOuter::Inner")));
}

#[test]
fn naming_a_class_whose_name_is_unregistered_panics() {
    let mrb = open_mrb();
    define(&mrb, "class BeniWrapUnregistered; end");

    let payload = catch_unwind(AssertUnwindSafe(|| mrb.wrap(Unregistered)))
        .err()
        .unwrap();

    let message = panic_message(payload);
    assert!(message.starts_with("BeniWrapUnregistered is not registered with this interpreter"));
    assert!(
        message.contains("register_classes"),
        "the panic names what would have registered it: {message}"
    );
}

#[test]
fn a_program_redefining_const_get_names_no_registered_class() {
    let mrb = open_mrb();
    define(&mrb, "class BeniWrapDefaultName; end");
    DefaultName::register_classes(&mrb).expect("the path names a class");
    define(
        &mrb,
        "class BeniWrapImpostor; end; def Object.const_get(name); BeniWrapImpostor; end",
    );

    let wrapped = mrb.wrap(DefaultName);

    assert_eq!(wrapped.as_value().classname(&mrb), "BeniWrapDefaultName");
}

#[test]
fn a_program_binding_over_the_path_names_no_registered_class() {
    let mrb = open_mrb();
    define(&mrb, "class BeniWrapDefaultName; end");
    DefaultName::register_classes(&mrb).expect("the path names a class");
    define(&mrb, "Object.const_set(:BeniWrapDefaultName, Class.new)");

    let wrapped = mrb.wrap(DefaultName);

    assert_eq!(wrapped.as_value().classname(&mrb), "BeniWrapDefaultName");
    assert!(
        mrb.eval::<beni::Value>("BeniWrapDefaultName.new").is_ok(),
        "the class the program bound is its own, and keeps its allocator"
    );
}

#[test]
fn no_named_class_allocates_an_empty_data_object_once_registered() {
    let mrb = open_mrb();
    define(&mrb, "class BeniWrapShape; class Circle < self; end; end");

    Shape::register_classes(&mrb).expect("both paths name classes");

    for src in ["BeniWrapShape.allocate", "BeniWrapShape::Circle.allocate"] {
        let err = mrb
            .eval::<beni::Value>(src)
            .expect_err("no program allocates an empty data object");
        assert!(err.message(&mrb).starts_with("allocator undefined for"));
    }
}

#[test]
fn a_program_binding_a_non_class_over_the_path_still_wraps() {
    let mrb = open_mrb();
    define(&mrb, "class BeniWrapBase; end");
    Based::register_classes(&mrb).expect("the path names a class");
    define(&mrb, "Object.const_set(:BeniWrapBase, 1)");

    let wrapped = mrb.wrap(Based);

    assert_eq!(wrapped.as_value().classname(&mrb), "BeniWrapBase");
}
