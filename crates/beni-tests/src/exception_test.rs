use crate::support::open_mrb;
use beni::prelude::*;
use beni::{Error, ExceptionClass, Mrb, TryConvert};

type Lookup = fn(&Mrb) -> Result<ExceptionClass, Error>;

fn name(mrb: &Mrb, class: ExceptionClass) -> String {
    class.as_value().inspect(mrb)
}

#[test]
fn each_core_accessor_returns_the_class_of_its_name() {
    let mrb = open_mrb();
    let lookups: [(Lookup, &str); 20] = [
        (Mrb::exception_arg_error, "ArgumentError"),
        (Mrb::exception_float_domain_error, "FloatDomainError"),
        (Mrb::exception_frozen_error, "FrozenError"),
        (Mrb::exception_index_error, "IndexError"),
        (Mrb::exception_key_error, "KeyError"),
        (Mrb::exception_local_jump_error, "LocalJumpError"),
        (Mrb::exception_name_error, "NameError"),
        (
            Mrb::exception_no_matching_pattern_error,
            "NoMatchingPatternError",
        ),
        (Mrb::exception_no_mem_error, "NoMemoryError"),
        (Mrb::exception_no_method_error, "NoMethodError"),
        (Mrb::exception_not_imp_error, "NotImplementedError"),
        (Mrb::exception_range_error, "RangeError"),
        (Mrb::exception_regexp_error, "RegexpError"),
        (Mrb::exception_runtime_error, "RuntimeError"),
        (Mrb::exception_script_error, "ScriptError"),
        (Mrb::exception_stop_iteration, "StopIteration"),
        (Mrb::exception_syntax_error, "SyntaxError"),
        (Mrb::exception_sys_stack_error, "SystemStackError"),
        (Mrb::exception_type_error, "TypeError"),
        (Mrb::exception_zero_div_error, "ZeroDivisionError"),
    ];

    assert_eq!(name(&mrb, mrb.exception_exception()), "Exception");
    assert_eq!(name(&mrb, mrb.exception_standard_error()), "StandardError");
    for (lookup, expected) in lookups {
        let class =
            lookup(&mrb).unwrap_or_else(|err| panic!("{expected} is a core class, got {err}"));
        assert_eq!(name(&mrb, class), expected);
    }
}

#[test]
fn a_looked_up_accessor_follows_its_constant() {
    let mrb = open_mrb();
    let original = mrb.exception_key_error().expect("KeyError is a core class");

    mrb.eval::<beni::Value>("Object.send(:remove_const, :KeyError)")
        .expect("removing the constant succeeds");
    assert!(
        mrb.exception_key_error().is_err(),
        "a removed constant returns the lookup's Err"
    );

    mrb.eval::<beni::Value>("KeyError = Class.new(StandardError)")
        .expect("rebinding the constant succeeds");
    let rebound = mrb
        .exception_key_error()
        .expect("the rebound constant is an exception class");
    assert!(!rebound.as_value().is_equal(&mrb, original.as_value()));
}

#[test]
fn the_interpreter_held_accessors_ignore_their_constants() {
    let mrb = open_mrb();
    let exception = mrb.exception_exception();
    let standard_error = mrb.exception_standard_error();

    mrb.eval::<beni::Value>(
        "Object.send(:remove_const, :Exception); Object.send(:remove_const, :StandardError)",
    )
    .expect("removing the constants succeeds");

    assert!(mrb
        .exception_exception()
        .as_value()
        .is_equal(&mrb, exception.as_value()));
    assert!(mrb
        .exception_standard_error()
        .as_value()
        .is_equal(&mrb, standard_error.as_value()));
}

fn takes_array(_mrb: &Mrb, _self: beni::Value, array: beni::RArray) -> i32 {
    array.len() as i32
}

fn panics(_mrb: &Mrb, _self: beni::Value) -> beni::Value {
    panic!("raised as a RuntimeError");
}

/// An interpreter whose `Object` responds to `takes_array`, converting its
/// argument to an Array, and `panics`.
fn interpreter_raising_its_own() -> Mrb {
    let mrb = open_mrb();
    let object = mrb.class_object();
    object
        .define_method(&mrb, c"takes_array", beni::method!(takes_array, 1))
        .expect("registering the converting method must succeed");
    object
        .define_method(&mrb, c"panics", beni::method!(panics, 0))
        .expect("registering the panicking method must succeed");
    mrb
}

/// The class name and message of the exception `source` rescues.
fn rescued(mrb: &Mrb, source: &str) -> String {
    let rescuing =
        format!("begin; {source}; rescue Exception => e; \"#{{e.class}}: #{{e.message}}\"; end");
    let returned = mrb
        .eval::<beni::Value>(&rescuing)
        .unwrap_or_else(|err| panic!("{source} escaped its rescue: {}", err.message(mrb)));
    String::try_convert(returned, mrb).expect("the rescue returns a string")
}

#[test]
fn a_conversion_exception_names_the_class_its_constant_is_rebound_to() {
    let mrb = interpreter_raising_its_own();
    mrb.eval::<beni::Value>("class Rebound < StandardError; end; Object.send(:remove_const, :TypeError); TypeError = Rebound")
    .expect("rebinding the constant succeeds");

    assert_eq!(
        rescued(&mrb, "takes_array(1)"),
        "Rebound: Integer cannot be converted to Array"
    );
}

#[test]
fn a_conversion_exception_whose_constant_is_removed_raises_what_mruby_raises() {
    let mrb = interpreter_raising_its_own();
    mrb.eval::<beni::Value>("Object.send(:remove_const, :TypeError)")
        .expect("removing the constant succeeds");

    assert_eq!(
        rescued(&mrb, "takes_array(1)"),
        rescued(&mrb, "[].concat(1)"),
        "beni's own TypeError and mruby's own surface the same exception"
    );
    assert_eq!(
        rescued(&mrb, "takes_array(1)"),
        "Exception: exception corrupted"
    );
}

#[test]
fn a_conversion_outside_any_call_surfaces_the_lookup_exception_as_err() {
    let mrb = open_mrb();
    let one = mrb
        .eval::<beni::Value>("Object.send(:remove_const, :TypeError); 1")
        .expect("removing the constant succeeds");

    let Err(err) = beni::RArray::try_convert(one, &mrb) else {
        panic!("an Integer is no Array");
    };

    assert!(err.is_kind_of(&mrb, mrb.exception_exception()));
    assert_eq!(err.message(&mrb), "exception corrupted");
}

#[test]
fn naming_a_removed_class_runs_no_const_missing() {
    let mrb = interpreter_raising_its_own();
    mrb.eval::<beni::Value>(
        "$missing = nil; def Object.const_missing(name); $missing = name; raise 'hooked'; end; \
          Object.send(:remove_const, :TypeError)",
    )
    .expect("installing the hook succeeds");

    assert_eq!(
        rescued(&mrb, "takes_array(1)"),
        "Exception: exception corrupted"
    );
    let missing = mrb
        .eval::<beni::Value>("$missing")
        .expect("reading the global succeeds");
    assert!(
        missing.is_nil(),
        "const_missing ran for {}",
        missing.inspect(&mrb)
    );
}

#[test]
fn a_panic_whose_runtime_error_is_removed_raises_what_mruby_raises() {
    let mrb = interpreter_raising_its_own();
    mrb.eval::<beni::Value>("Object.send(:remove_const, :RuntimeError)")
        .expect("removing the constant succeeds");

    assert_eq!(rescued(&mrb, "panics"), "Exception: exception corrupted");
}

/// Whether mruby-exit defined `exit` and `SystemExit`, which mruby's
/// upstream default config leaves out.
fn exits(mrb: &Mrb) -> bool {
    mrb.eval::<bool>("Object.const_defined?(:SystemExit)")
        .unwrap()
}

/// The `SystemExit` that `raise` raises, rescued.
fn system_exit(mrb: &Mrb, raise: &str) -> beni::Exception {
    mrb.eval(&format!("begin; {raise}; rescue SystemExit => e; e; end"))
        .unwrap_or_else(|err| panic!("`{raise}` raises a SystemExit, got {err}"))
}

#[test]
fn an_exception_exit_did_not_raise_holds_no_exit_status() {
    let mrb = open_mrb();
    let exc: beni::Exception = mrb.eval("begin; raise 'x'; rescue => e; e; end").unwrap();

    assert!(!exc.is_exit(), "only `exit` sets the exit flag");
    let err = exc.exit_status(&mrb).expect_err("no status to read");
    assert!(err.is_kind_of(&mrb, mrb.exception_type_error().unwrap()));
}

#[test]
fn an_exit_escaping_a_load_returns_its_status() {
    let mrb = open_mrb();
    if !exits(&mrb) {
        return;
    }
    let Err(Error::Exception(raised)) = mrb.eval::<beni::Value>("exit 3") else {
        panic!("`exit` must escape the load as an exception");
    };
    let exc = <beni::Exception as beni::convert::FromValue>::from_value(raised)
        .expect("`exit` raises an exception object");

    assert!(exc.is_exit());
    assert_eq!(exc.exit_status(&mrb).unwrap(), 3);
}

#[test]
fn exit_status_reads_true_and_false_as_success_and_failure() {
    let mrb = open_mrb();
    if !exits(&mrb) {
        return;
    }
    assert_eq!(system_exit(&mrb, "exit true").exit_status(&mrb).unwrap(), 0);
    assert_eq!(
        system_exit(&mrb, "exit false").exit_status(&mrb).unwrap(),
        1
    );
    assert_eq!(system_exit(&mrb, "exit").exit_status(&mrb).unwrap(), 0);
}

#[test]
fn a_raised_system_exit_carries_no_exit_status() {
    let mrb = open_mrb();
    if !exits(&mrb) {
        return;
    }
    let exc = system_exit(&mrb, "raise SystemExit");

    assert!(!exc.is_exit(), "only `exit` sets the exit flag");
    let err = exc.exit_status(&mrb).expect_err("no status to read");
    assert!(err.is_kind_of(&mrb, mrb.exception_type_error().unwrap()));
}

#[cfg(mruby_gte_4_1)]
#[test]
fn a_rebound_status_that_is_no_integer_returns_err() {
    let mrb = open_mrb();
    if !exits(&mrb) {
        return;
    }
    let exc: beni::Exception = mrb
        .eval(
            "begin; exit 3; rescue SystemExit => e; e.instance_variable_set(:@status, 'x'); e; end",
        )
        .unwrap();

    assert!(exc.is_exit());
    let err = exc.exit_status(&mrb).expect_err("a String is no status");
    assert!(err.is_kind_of(&mrb, mrb.exception_type_error().unwrap()));
}

#[cfg(all(mruby_gte_4_1, mrb_bigint))]
#[test]
fn a_rebound_status_past_the_integer_width_returns_err() {
    let mrb = open_mrb();
    if !exits(&mrb) {
        return;
    }
    let exc: beni::Exception = mrb
        .eval("begin; exit 3; rescue SystemExit => e; e.instance_variable_set(:@status, 2**200); e; end")
        .unwrap();

    let err = exc
        .exit_status(&mrb)
        .expect_err("a bigint past mrb_int is no status");
    assert!(err.is_kind_of(&mrb, mrb.exception_range_error().unwrap()));
}
