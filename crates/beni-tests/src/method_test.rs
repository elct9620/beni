use beni::prelude::*;
use beni::{Error, IntoValue, MethodDef, Mrb, RArray, RString, TryConvert, Value};
use std::sync::atomic::{AtomicBool, Ordering};

use crate::support::{open_mrb, pending_exception, Is};
use beni::Module;

static TYPE_ERROR_BODY_RAN: AtomicBool = AtomicBool::new(false);

fn add(_mrb: &Mrb, _self: Value, a: i32, b: i32) -> i32 {
    a + b
}

fn observed_add(_mrb: &Mrb, _self: Value, a: i32, b: i32) -> i32 {
    TYPE_ERROR_BODY_RAN.store(true, Ordering::SeqCst);
    a + b
}

fn boom(_mrb: &Mrb, _self: Value) -> Value {
    panic!("boom in registered method");
}

fn fallible(mrb: &Mrb, _self: Value) -> Result<i32, Error> {
    let runtime_error = mrb
        .exc_get(c"RuntimeError")
        .expect("RuntimeError is a core class");
    Err(Error::Exception(
        runtime_error
            .new_str(
                mrb,
                mrb.str_new("fallible body says no".as_bytes()).unwrap(),
            )
            .as_value(),
    ))
}

fn fresh_class(mrb: &Mrb, name: &core::ffi::CStr) -> beni::RClass {
    mrb.define_class(name, mrb.class_object())
        .expect("defining the test class must succeed")
}

#[test]
fn typed_method_roundtrips_scalars() {
    let mrb = open_mrb();
    let class = fresh_class(&mrb, c"BeniAdder");
    class
        .define_method(&mrb, c"add", beni::method!(add, 2))
        .expect("registering the typed method must succeed");

    let receiver = class
        .new_instance(&mrb, ())
        .expect("the receiver constructs without raising");
    let args = [1i32.into_value(&mrb), 2i32.into_value(&mrb)];
    let got = receiver
        .funcall(&mrb, c"add", args)
        .expect("the call must not raise");
    assert_eq!(i32::try_convert(got, &mrb).ok(), Some(3));
}

#[test]
fn fixed_arity_raises_argument_error_on_wrong_count() {
    let mrb = open_mrb();
    let class = fresh_class(&mrb, c"BeniArityAdder");
    class
        .define_method(&mrb, c"add", beni::method!(add, 2))
        .expect("registering the fixed-arity method must succeed");

    let receiver = class
        .new_instance(&mrb, ())
        .expect("the receiver constructs without raising");

    // `mrb_get_args` enforces the `MRB_ARGS_REQ(2)` count before any
    // `FromValue` conversion runs — both too few and too many
    // positionals reach the caller as `ArgumentError`.
    for wrong in [
        vec![1i32.into_value(&mrb)],
        vec![
            1i32.into_value(&mrb),
            2i32.into_value(&mrb),
            3i32.into_value(&mrb),
        ],
    ] {
        let err = receiver
            .funcall::<_, _, beni::Value>(&mrb, c"add", wrong.as_slice())
            .expect_err("a wrong argument count must surface as Err");
        match err {
            Error::Exception(exc) => assert_eq!(exc.classname(&mrb), "ArgumentError"),
            other => panic!("a wrong argument count must raise, not panic, got {other}"),
        }
    }

    // The count error left the VM intact: a correctly-counted
    // call still dispatches and returns.
    let got = receiver
        .funcall(&mrb, c"add", [1i32.into_value(&mrb), 2i32.into_value(&mrb)])
        .expect("the VM survives the count error and the next call runs");
    assert_eq!(i32::try_convert(got, &mrb).ok(), Some(3));
}

#[test]
fn fixed_arity_reads_a_splatted_call_by_its_spread_count() {
    let mrb = open_mrb();
    let class = fresh_class(&mrb, c"BeniSplatAdder");
    class
        .define_method(&mrb, c"add", beni::method!(add, 2))
        .expect("registering the fixed-arity method must succeed");

    let got = mrb
        .eval::<beni::Value>("BeniSplatAdder.new.add(*[1, 2])")
        .expect("a splat spreading two values fills both parameters");
    assert_eq!(i32::try_convert(got, &mrb).ok(), Some(3));

    let err = mrb
        .eval::<beni::Value>("BeniSplatAdder.new.add(*[1, 2, 3])")
        .expect_err("a splat spreading three values is a wrong count");
    let Error::Exception(exc) = err else {
        panic!("a wrong argument count must raise, got {err}");
    };
    assert_eq!(exc.classname(&mrb), "ArgumentError");
}

#[test]
fn fixed_arity_takes_keywords_as_one_trailing_hash() {
    let mrb = open_mrb();
    let class = fresh_class(&mrb, c"BeniKeywordPass");
    class
        .define_method(&mrb, c"pass", beni::method!(passthrough, 1))
        .expect("registering the typed method must succeed");
    class
        .define_method(&mrb, c"add", beni::method!(add, 2))
        .expect("registering the fixed-arity method must succeed");

    let got = mrb
        .eval::<beni::Value>("BeniKeywordPass.new.pass(a: 1) == { a: 1 }")
        .expect("keywords alone fill the one parameter");
    assert_eq!(bool::try_convert(got, &mrb).ok(), Some(true));

    let err = mrb
        .eval::<beni::Value>("BeniKeywordPass.new.add(1, a: 2)")
        .expect_err("the keyword hash fills the second parameter, which wants an Integer");
    let Error::Exception(exc) = err else {
        panic!("a failed conversion must raise, got {err}");
    };
    assert_eq!(exc.classname(&mrb), "TypeError");

    let err = mrb
        .eval::<beni::Value>("BeniKeywordPass.new.pass(1, a: 2)")
        .expect_err("a full positional count plus keywords is one argument too many");
    let Error::Exception(exc) = err else {
        panic!("a wrong argument count must raise, got {err}");
    };
    assert_eq!(exc.classname(&mrb), "ArgumentError");
}

#[test]
fn conversion_failure_raises_before_body_runs() {
    let mrb = open_mrb();
    let class = fresh_class(&mrb, c"BeniStrictAdder");
    class
        .define_method(&mrb, c"add", beni::method!(observed_add, 2))
        .expect("registering the typed method must succeed");

    // A String argument fails the i32 conversion: the trampoline must
    // raise mruby's TypeError to the Ruby caller and the wrapped
    // function must never run.
    let receiver = class
        .new_instance(&mrb, ())
        .expect("the receiver constructs without raising");
    let args = [mrb.str_new(b"x").unwrap().as_value(), 2i32.into_value(&mrb)];
    let err = receiver
        .funcall::<_, _, beni::Value>(&mrb, c"add", args)
        .expect_err("the conversion failure must surface as a raise");
    assert_eq!(err.message(&mrb), "String cannot be converted to Integer");
    assert!(
        !TYPE_ERROR_BODY_RAN.load(Ordering::SeqCst),
        "the wrapped function must not run on conversion failure"
    );
}

#[test]
fn a_float_argument_truncates_into_an_integer_parameter() {
    let mrb = open_mrb();
    let class = fresh_class(&mrb, c"BeniTruncatingAdder");
    class
        .define_method(&mrb, c"add", beni::method!(add, 2))
        .expect("registering the method must succeed");

    let receiver = class
        .new_instance(&mrb, ())
        .expect("the receiver constructs without raising");
    let got = receiver
        .funcall(
            &mrb,
            c"add",
            [1.5f32.into_value(&mrb), 2.75f32.into_value(&mrb)],
        )
        .expect("a Float argument converts into an i32 parameter");
    assert_eq!(i32::try_convert(got, &mrb).ok(), Some(3));
}

#[test]
fn panicking_method_raises_a_ruby_exception() {
    let mrb = open_mrb();
    let class = fresh_class(&mrb, c"BeniPanicker");
    class
        .define_method(&mrb, c"detonate", beni::method!(boom, 0))
        .expect("registering the panicking method must succeed");

    // The panic must be caught at the trampoline and re-raised as a
    // RuntimeError the Ruby-side caller (here: the protect frame)
    // observes — never an unwind through mruby's C frames.
    let receiver = class
        .new_instance(&mrb, ())
        .expect("the receiver constructs without raising");
    let err = receiver
        .funcall::<_, _, beni::Value>(&mrb, c"detonate", ())
        .expect_err("the panic must surface as a Ruby exception");
    assert!(matches!(err, Error::Exception(_)));
    assert!(
        err.message(&mrb).contains("boom in registered method"),
        "the RuntimeError must carry the panic message: {}",
        err.message(&mrb)
    );
}

#[test]
fn result_returning_method_raises_its_err() {
    let mrb = open_mrb();
    let class = fresh_class(&mrb, c"BeniFallible");
    class
        .define_method(&mrb, c"try", beni::method!(fallible, 0))
        .expect("registering the fallible method must succeed");

    let receiver = class
        .new_instance(&mrb, ())
        .expect("the receiver constructs without raising");
    let err = receiver
        .funcall::<_, _, beni::Value>(&mrb, c"try", ())
        .expect_err("the body's Err must surface as a raise");
    assert!(
        err.message(&mrb).contains("fallible body says no"),
        "the raised exception must be the body's own: {}",
        err.message(&mrb)
    );
}

fn settle(_mrb: &Mrb, _self: Value) -> Result<(), Error> {
    Ok(())
}

#[test]
fn unit_returning_method_returns_nil() {
    let mrb = open_mrb();
    let class = fresh_class(&mrb, c"BeniSettled");
    class
        .define_method(&mrb, c"settle", beni::method!(settle, 0))
        .expect("registering the unit-returning method must succeed");

    let receiver = class
        .new_instance(&mrb, ())
        .expect("the receiver constructs without raising");
    let answer = receiver
        .funcall::<_, _, beni::Value>(&mrb, c"settle", ())
        .expect("an Ok body must not raise");
    assert!(answer.is_nil());
}

fn echo_string(_mrb: &Mrb, _self: Value, v: beni::RString) -> beni::RString {
    v
}

fn echo_array(_mrb: &Mrb, _self: Value, v: beni::RArray) -> beni::RArray {
    v
}

fn echo_hash(_mrb: &Mrb, _self: Value, v: beni::RHash) -> beni::RHash {
    v
}

fn echo_proc(_mrb: &Mrb, _self: Value, v: beni::Proc) -> beni::Proc {
    v
}

fn echo_range(_mrb: &Mrb, _self: Value, v: beni::Range) -> beni::Range {
    v
}

fn echo_class(_mrb: &Mrb, _self: Value, v: beni::RClass) -> beni::RClass {
    v
}

fn kernel_module(mrb: &Mrb, _self: Value) -> beni::RModule {
    mrb.module_get(c"Kernel").expect("Kernel is a core module")
}

#[test]
fn a_returned_handle_reaches_ruby_as_the_object_it_names() {
    let mrb = open_mrb();
    let class = fresh_class(&mrb, c"BeniHandleEcho");
    for (name, method) in [
        (c"string", beni::method!(echo_string, 1)),
        (c"array", beni::method!(echo_array, 1)),
        (c"hash", beni::method!(echo_hash, 1)),
        (c"proc", beni::method!(echo_proc, 1)),
        (c"range", beni::method!(echo_range, 1)),
        (c"klass", beni::method!(echo_class, 1)),
        (c"kernel", beni::method!(kernel_module, 0)),
    ] {
        class
            .define_method(&mrb, name, method)
            .expect("registering the handle-returning method must succeed");
    }

    let mut cxt = beni::Ccontext::new(&mrb).expect("allocating the compiler context must succeed");
    cxt.filename(c"handle_echo_test.rb");
    for probe in [
        "s = 'beni'; BeniHandleEcho.new.string(s).equal?(s)",
        "a = [1]; BeniHandleEcho.new.array(a).equal?(a)",
        "h = { a: 1 }; BeniHandleEcho.new.hash(h).equal?(h)",
        "pr = proc {}; BeniHandleEcho.new.proc(pr).equal?(pr)",
        "r = (1..2); BeniHandleEcho.new.range(r).equal?(r)",
        "BeniHandleEcho.new.klass(String).equal?(String)",
        "BeniHandleEcho.new.kernel.equal?(Kernel)",
    ] {
        let got = cxt
            .load_nstring::<beni::Value>(probe.as_bytes())
            .expect("the probe must compile and run");
        assert!(
            pending_exception(&mrb).is_nil(),
            "`{probe}` must not raise: {}",
            pending_exception(&mrb).to_string(&mrb)
        );
        assert!(
            got.is::<beni::Qtrue>(),
            "`{probe}` must return the same object"
        );
    }
}

// A reporter whose location parts may each be nil: renders what it was
// given, with `-` for an absent part.
fn report(
    mrb: &Mrb,
    _self: Value,
    message: String,
    file: Option<String>,
    line: Option<i64>,
) -> RString {
    let file = file.unwrap_or_else(|| "-".to_owned());
    let line = line.map_or_else(|| "-".to_owned(), |l| l.to_string());
    mrb.str_new(format!("{message}@{file}:{line}").as_bytes())
        .unwrap()
}

fn passthrough(_mrb: &Mrb, _self: Value, value: Value) -> Value {
    value
}

fn rendered(mrb: &Mrb, value: Value) -> String {
    String::try_convert(value, mrb)
        .ok()
        .unwrap_or_else(|| panic!("expected a String, got {}", value.classname(mrb)))
}

#[test]
fn nilable_parameters_bind_none_for_nil_and_the_value_otherwise() {
    let mrb = open_mrb();
    let class = fresh_class(&mrb, c"BeniReporter");
    class
        .define_method(&mrb, c"error", beni::method!(report, 3))
        .expect("registering the typed method must succeed");
    let receiver = class
        .new_instance(&mrb, ())
        .expect("the receiver constructs");
    let message = mrb.str_new(b"boom").unwrap().as_value();

    let absent = receiver
        .funcall(
            &mrb,
            c"error",
            [
                message,
                beni::value::qnil().as_value(),
                beni::value::qnil().as_value(),
            ],
        )
        .expect("nil is accepted for a nilable parameter");
    let present = receiver
        .funcall(
            &mrb,
            c"error",
            [
                message,
                mrb.str_new(b"a.rb").unwrap().as_value(),
                42i32.into_value(&mrb),
            ],
        )
        .expect("the inner type is accepted for a nilable parameter");

    assert_eq!(rendered(&mrb, absent), "boom@-:-");
    assert_eq!(rendered(&mrb, present), "boom@a.rb:42");
}

#[test]
fn a_nilable_parameter_still_rejects_what_its_inner_type_rejects() {
    let mrb = open_mrb();
    let class = fresh_class(&mrb, c"BeniStrictReporter");
    class
        .define_method(&mrb, c"error", beni::method!(report, 3))
        .expect("registering the typed method must succeed");
    let receiver = class
        .new_instance(&mrb, ())
        .expect("the receiver constructs");

    let err = receiver
        .funcall::<_, _, beni::Value>(
            &mrb,
            c"error",
            [
                mrb.str_new(b"boom").unwrap().as_value(),
                1i32.into_value(&mrb),
                beni::value::qnil().as_value(),
            ],
        )
        .expect_err("an Integer where a nilable String is expected must raise");

    let Error::Exception(exc) = &err else {
        panic!("a rejected argument raises, got {err:?}");
    };
    assert_eq!(exc.classname(&mrb), "TypeError");
}

#[test]
fn a_value_parameter_receives_the_argument_itself() {
    let mrb = open_mrb();
    let class = fresh_class(&mrb, c"BeniPassthrough");
    class
        .define_method(&mrb, c"pass", beni::method!(passthrough, 1))
        .expect("registering the typed method must succeed");
    let receiver = class
        .new_instance(&mrb, ())
        .expect("the receiver constructs");
    let argument = mrb.str_new(b"same").unwrap().as_value();

    let got = receiver
        .funcall::<_, _, beni::Value>(&mrb, c"pass", [argument])
        .expect("any value is accepted");

    assert!(got.is_equal(&mrb, argument));
}

static STRING_RECEIVER_BODY_RAN: AtomicBool = AtomicBool::new(false);

// The receiver arrives as the typed handle the function asks for.
fn receiver_len(_mrb: &Mrb, rb_self: RString, suffix: i32) -> i32 {
    STRING_RECEIVER_BODY_RAN.store(true, Ordering::SeqCst);
    rb_self.len() as i32 + suffix
}

fn any_arity_receiver_len(_mrb: &Mrb, rb_self: RString, _args: &[Value]) -> i32 {
    rb_self.len() as i32
}

#[test]
fn a_typed_receiver_converts_before_the_body_runs() {
    let mrb = open_mrb();
    mrb.class_object()
        .define_method(&mrb, c"typed_len", beni::method!(receiver_len, 1))
        .expect("registering the typed-receiver method must succeed");

    let got = mrb
        .str_new(b"abc")
        .unwrap()
        .as_value()
        .funcall(&mrb, c"typed_len", [10i32.into_value(&mrb)])
        .expect("a String receiver converts");
    assert_eq!(i32::try_convert(got, &mrb).ok(), Some(13));

    STRING_RECEIVER_BODY_RAN.store(false, Ordering::SeqCst);
    let err = 1i32
        .into_value(&mrb)
        .funcall::<_, _, beni::Value>(&mrb, c"typed_len", [10i32.into_value(&mrb)])
        .expect_err("an Integer receiver fails the String conversion");
    assert_eq!(err.message(&mrb), "Integer cannot be converted to String");
    assert!(
        !STRING_RECEIVER_BODY_RAN.load(Ordering::SeqCst),
        "the wrapped function must not run when the receiver fails to convert"
    );
}

#[test]
fn a_wrong_count_raises_before_the_receiver_converts() {
    let mrb = open_mrb();
    mrb.class_object()
        .define_method(&mrb, c"typed_len", beni::method!(receiver_len, 1))
        .expect("registering the typed-receiver method must succeed");

    // Both the count and the receiver are wrong: the count check wins.
    let err = 1i32
        .into_value(&mrb)
        .funcall::<_, _, beni::Value>(&mrb, c"typed_len", ())
        .expect_err("a wrong count must surface as Err");
    match err {
        Error::Exception(exc) => assert_eq!(exc.classname(&mrb), "ArgumentError"),
        other => panic!("a wrong argument count must raise, got {other}"),
    }
}

#[test]
fn an_any_arity_method_converts_its_receiver() {
    let mrb = open_mrb();
    mrb.class_object()
        .define_method(&mrb, c"any_len", beni::method!(any_arity_receiver_len, -1))
        .expect("registering the any-arity method must succeed");

    let got = mrb
        .str_new(b"abcd")
        .unwrap()
        .as_value()
        .funcall(&mrb, c"any_len", ())
        .expect("a String receiver converts");
    assert_eq!(i32::try_convert(got, &mrb).ok(), Some(4));

    let err = beni::value::qnil()
        .as_value()
        .funcall::<_, _, beni::Value>(&mrb, c"any_len", ())
        .expect_err("nil fails the String conversion");
    assert_eq!(err.message(&mrb), "nil cannot be converted to String");
}

fn words(_mrb: &Mrb, _self: Value, line: String) -> Vec<String> {
    line.split(' ').map(str::to_owned).collect()
}

#[test]
fn typed_method_returns_rust_text_and_collections() {
    let mrb = open_mrb();
    let class = fresh_class(&mrb, c"BeniWords");
    class
        .define_method(&mrb, c"words", beni::method!(words, 1))
        .expect("registering the typed method must succeed");

    let got = mrb
        .eval::<beni::Value>("BeniWords.new.words('a bc')")
        .expect("the call must not raise");
    assert_eq!(got.inspect(&mrb), "[\"a\", \"bc\"]");
}

#[test]
fn a_method_takes_up_to_fifteen_positionals() {
    let mrb = open_mrb();
    let class = fresh_class(&mrb, c"BeniFifteen");
    class
        .define_method(
            &mrb,
            c"sum",
            beni::method!(
                |_mrb: &Mrb,
                 _self: Value,
                 a: i32,
                 b: i32,
                 c: i32,
                 d: i32,
                 e: i32,
                 f: i32,
                 g: i32,
                 h: i32,
                 i: i32,
                 j: i32,
                 k: i32,
                 l: i32,
                 m: i32,
                 n: i32,
                 o: i32|
                 -> i32 {
                    a + b + c + d + e + f + g + h + i + j + k + l + m + n + o
                },
                15
            ),
        )
        .expect("registering the method must succeed");

    let got: i32 = mrb
        .eval("BeniFifteen.new.sum(*(1..15).to_a)")
        .expect("fifteen positionals reach the body");
    assert_eq!(got, 120);
    let err = mrb
        .eval::<Value>("BeniFifteen.new.sum(1)")
        .expect_err("one positional is a wrong count");
    assert_eq!(
        err.message(&mrb),
        "wrong number of arguments (given 1, expected 15)"
    );
}

fn args_as_array(_mrb: &Mrb, _self: Value, args: RArray) -> RArray {
    args
}

#[test]
fn a_method_of_arity_minus_two_takes_its_arguments_as_an_array() {
    let mrb = open_mrb();
    let class = fresh_class(&mrb, c"BeniRbAry");
    class
        .define_method(&mrb, c"args", beni::method!(args_as_array, -2))
        .expect("registering the method must succeed");

    let got: Vec<i64> = mrb
        .eval("BeniRbAry.new.args(1, 2, 3)")
        .expect("the arguments reach the body");
    assert_eq!(got, [1, 2, 3]);
    let inspected: String = mrb
        .eval("BeniRbAry.new.args(1, k: 2).inspect")
        .expect("a keyword hash trails the positionals");
    assert_eq!(inspected, "[1, {k: 2}]");
}

fn double(_mrb: &Mrb, n: i32) -> i32 {
    n * 2
}

fn count(_mrb: &Mrb, args: &[Value]) -> i32 {
    i32::try_from(args.len()).expect("a short call")
}

fn first(mrb: &Mrb, args: RArray) -> Result<Value, Error> {
    args.entry(mrb, 0)
}

#[test]
fn a_function_ignores_its_receiver() {
    let mrb = open_mrb();
    let module = mrb
        .define_module(c"BeniFunctions")
        .expect("defining the module must succeed");
    module
        .define_module_function(&mrb, c"double", beni::function!(double, 1))
        .expect("registering the function must succeed");
    module
        .define_module_function(&mrb, c"count", beni::function!(count, -1))
        .expect("registering the function must succeed");
    module
        .define_module_function(&mrb, c"first", beni::function!(first, -2))
        .expect("registering the function must succeed");

    assert_eq!(mrb.eval::<i32>("BeniFunctions.double(21)").unwrap(), 42);
    assert_eq!(mrb.eval::<i32>("BeniFunctions.count(1, 2, 3)").unwrap(), 3);
    assert_eq!(mrb.eval::<i32>("BeniFunctions.first(7, 8)").unwrap(), 7);
    let err = mrb
        .eval::<Value>("BeniFunctions.double")
        .expect_err("a missing positional is a wrong count");
    assert_eq!(
        err.message(&mrb),
        "wrong number of arguments (given 0, expected 1)"
    );
}

fn call_block(mrb: &Mrb, _self: Value) -> Result<Value, Error> {
    mrb.block_proc()?.call(mrb, (5,))
}

#[test]
fn block_proc_reads_the_passed_block_or_raises_without_one() {
    let mrb = open_mrb();
    let class = fresh_class(&mrb, c"BeniBlockProc");
    class
        .define_method(&mrb, c"call_block", beni::method!(call_block, 0))
        .expect("registering the method must succeed");

    let got: i32 = mrb
        .eval("BeniBlockProc.new.call_block { |n| n + 1 }")
        .expect("the block runs");
    assert_eq!(got, 6);
    let err = mrb
        .eval::<Value>("BeniBlockProc.new.call_block")
        .expect_err("no block was passed");
    let argument_error = mrb.exc_get(c"ArgumentError").unwrap();
    assert!(err.is_kind_of(&mrb, argument_error));
    assert_eq!(err.message(&mrb), "no block given");
}

fn yield_one(mrb: &Mrb, _self: Value) -> Result<Value, Error> {
    mrb.yield_value(5)
}

fn yield_two(mrb: &Mrb, _self: Value) -> Result<Value, Error> {
    mrb.yield_values((5, 7))
}

fn yield_spread(mrb: &Mrb, _self: Value) -> Result<Value, Error> {
    let vals = mrb.ary_new();
    vals.push(mrb, 5i32.into_value(mrb))?;
    vals.push(mrb, 7i32.into_value(mrb))?;
    mrb.yield_splat(vals)
}

#[test]
fn yields_reach_the_passed_block_as_rubys_yield_does() {
    let mrb = open_mrb();
    let class = fresh_class(&mrb, c"BeniYields");
    class
        .define_method(&mrb, c"yield_one", beni::method!(yield_one, 0))
        .expect("registering the method must succeed");
    class
        .define_method(&mrb, c"yield_two", beni::method!(yield_two, 0))
        .expect("registering the method must succeed");
    class
        .define_method(&mrb, c"yield_spread", beni::method!(yield_spread, 0))
        .expect("registering the method must succeed");

    let got: Vec<i32> = mrb
        .eval(
            "y = BeniYields.new; \
             [y.yield_one { |a, b| a.to_i + b.to_i }, \
              y.yield_two { |a, b| a * 10 + b }, \
              y.yield_spread { |a, b| a * 10 + b }, \
              y.yield_two { |a| a }]",
        )
        .expect("each block runs");
    assert_eq!(got, vec![5, 57, 57, 5]);

    let argument_error = mrb.exc_get(c"ArgumentError").unwrap();
    for call in ["yield_one", "yield_two", "yield_spread"] {
        let err = mrb
            .eval::<Value>(&format!("BeniYields.new.{call}"))
            .expect_err("no block was passed");
        assert!(err.is_kind_of(&mrb, argument_error));
        assert_eq!(err.message(&mrb), "no block given");
    }
}

struct Rejection(&'static str);

impl beni::error::IntoError for Rejection {
    fn into_error(self, mrb: &Mrb) -> Error {
        Error::new(mrb, mrb.exc_get(c"RuntimeError").unwrap(), self.0)
    }
}

fn reject(_mrb: &Mrb, _self: Value) -> Result<i32, Rejection> {
    Err(Rejection("rejected by its own error type"))
}

#[test]
fn a_body_error_of_its_own_type_raises_through_into_error() {
    let mrb = open_mrb();
    let class = fresh_class(&mrb, c"BeniRejecter");
    class
        .define_method(&mrb, c"reject", beni::method!(reject, 0))
        .expect("registering the method must succeed");

    let err = mrb
        .eval::<Value>("BeniRejecter.new.reject")
        .expect_err("the body's error raises");
    assert_eq!(err.message(&mrb), "rejected by its own error type");
}

static ADD: MethodDef = beni::method!(add, 2);

fn runs_add(mrb: &Mrb, source: &str) -> bool {
    mrb.eval::<Value>(source)
        .expect("the receiver evaluates")
        .is_func_basic(mrb, c"add", &ADD)
}

fn mrb_with_add() -> Mrb {
    let mrb = open_mrb();
    fresh_class(&mrb, c"BeniBasic")
        .define_method(&mrb, c"add", ADD)
        .expect("registering the method must succeed");
    mrb
}

#[test]
fn is_func_basic_returns_true_while_a_call_runs_the_registration() {
    let mrb = mrb_with_add();
    for source in ["BeniBasic.new", "Class.new(BeniBasic).new"] {
        assert!(runs_add(&mrb, source), "{source}");
    }
}

#[test]
fn is_func_basic_returns_false_once_the_lookup_reaches_another_definition() {
    let mrb = mrb_with_add();
    for source in [
        "Class.new(BeniBasic) { def add(a, b) = super }.new",
        "Class.new(BeniBasic) { include Module.new { def add(a, b) = super } }.new",
        "Class.new(BeniBasic) { prepend Module.new { def add(a, b) = super } }.new",
        "Class.new(BeniBasic) { undef_method :add }.new",
        "o = BeniBasic.new; def o.add(a, b) = super; o",
        "BeniBasic.new.extend(Module.new { def add(a, b) = super })",
        "Object.new",
        "nil",
    ] {
        assert!(!runs_add(&mrb, source), "{source}");
    }
}

#[test]
fn is_func_basic_follows_a_change_to_a_live_objects_class() {
    for change in [
        "class BeniBasic; def add(a, b) = 0; end",
        "class BeniBasic; prepend Module.new { def add(a, b) = super }; end",
        "class BeniBasic; undef_method :add; end",
    ] {
        let mrb = mrb_with_add();
        let source = "$basic ||= BeniBasic.new";
        assert!(runs_add(&mrb, source), "before {change}");
        mrb.eval::<Value>(change).expect("the change evaluates");
        assert!(!runs_add(&mrb, source), "{change}");
    }
}

#[test]
fn is_func_basic_tells_registrations_and_names_apart() {
    static BOOM: MethodDef = beni::method!(boom, 0);
    let mrb = mrb_with_add();
    let receiver = mrb.eval::<Value>("BeniBasic.new").unwrap();

    assert!(!receiver.is_func_basic(&mrb, c"add", &BOOM));
    assert!(!receiver.is_func_basic(&mrb, c"other", &ADD));
    assert!(!receiver.is_func_basic(&mrb, "a".repeat(70_000).as_str(), &ADD));
}

fn seven(_mrb: &Mrb) -> i32 {
    7
}

#[test]
fn is_func_basic_tests_a_function_registered_on_a_singleton_class() {
    static SEVEN: MethodDef = beni::function!(seven, 0);
    let mrb = open_mrb();
    let class = fresh_class(&mrb, c"BeniSeven");
    class
        .define_singleton_method(&mrb, c"seven", SEVEN)
        .expect("registering the function must succeed");
    assert!(class.is_func_basic(&mrb, c"seven", &SEVEN));

    mrb.eval::<Value>("def BeniSeven.seven = 0")
        .expect("the redefinition evaluates");
    assert!(!class.is_func_basic(&mrb, c"seven", &SEVEN));
}
