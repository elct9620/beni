use crate::support::{open_mrb, pending_exception, Is};
use beni::prelude::*;
use beni::{Ccontext, Error, Module, Mrb, TryConvert, Value};

#[test]
fn load_nstring_evaluates_source_under_the_stamped_filename() {
    let mrb = open_mrb();
    let mut cxt = Ccontext::new(&mrb).expect("allocating the compile context must succeed");
    cxt.filename(c"ccontext_test.rb");

    let got = cxt
        .load_nstring(b"1 + 1")
        .expect("plain arithmetic must compile and run");

    assert_eq!(i32::try_convert(got, &mrb).ok(), Some(2));
}

#[test]
fn load_nstring_surfaces_a_raise_as_an_exception_error() {
    let mrb = open_mrb();
    let mut cxt = Ccontext::new(&mrb).expect("allocating the compile context must succeed");
    cxt.filename(c"ccontext_test.rb");

    let err = cxt
        .load_nstring::<beni::Value>(b"raise 'kaboom'")
        .expect_err("a raise must surface as Err");

    match err {
        Error::Exception(exc) => {
            assert_eq!(exc.classname(&mrb), "RuntimeError");
            assert!(Error::Exception(exc).message(&mrb).contains("kaboom"));
        }
        other => panic!("a raise must surface as Error::Exception, got {other}"),
    }
    assert!(
        pending_exception(&mrb).is_nil(),
        "the exception crosses out as Err with the handle left clean"
    );
}

#[test]
fn load_nstring_surfaces_a_parse_failure_with_its_location() {
    let mrb = open_mrb();
    let mut cxt = Ccontext::new(&mrb).expect("allocating the compile context must succeed");
    cxt.filename(c"ccontext_test.rb");

    // The `end` on line 3 closes nothing.
    let err = cxt
        .load_nstring::<beni::Value>(b"a = 1\nb = 2\nend\n")
        .expect_err("source that does not parse must surface as Err");

    match err {
        Error::Syntax(parse) => {
            assert_eq!(parse.line(), 3, "the diagnostic points at the stray `end`");
            assert!(
                !parse.message().is_empty(),
                "the compiler's diagnostic text is carried, not discarded"
            );
        }
        other => panic!("a parse failure must surface as Error::Syntax, got {other}"),
    }
    assert!(
        pending_exception(&mrb).is_nil(),
        "a program that never compiled leaves no exception on the handle"
    );
}

#[test]
fn a_parse_failure_and_a_raise_are_distinguishable_without_reading_a_message() {
    let mrb = open_mrb();
    let mut cxt = Ccontext::new(&mrb).expect("allocating the compile context must succeed");
    cxt.filename(c"ccontext_test.rb");

    let unparsable = cxt
        .load_nstring::<beni::Value>(b"def")
        .expect_err("source that does not parse must surface as Err");
    let raised = cxt
        .load_nstring::<beni::Value>(b"raise 'kaboom'")
        .expect_err("a raise must surface as Err");

    assert!(matches!(unparsable, Error::Syntax(_)));
    assert!(matches!(raised, Error::Exception(_)));
}

#[test]
#[cfg_attr(
    mruby_gte_4_1,
    ignore = "mruby/mruby#7809: from 4.1 the compiler shares the preset symbol ids across threads, so a parse on another test thread misnames a method here; the fix (8dd036bd8) is on master behind MRC_USE_THREAD_LOCAL, and 4.1.0 ships without it"
)]
fn one_context_carries_top_level_locals_across_loads() {
    let mrb = open_mrb();
    let mut cxt = Ccontext::new(&mrb).expect("allocating the compile context must succeed");
    cxt.filename(c"ccontext_test.rb");

    cxt.load_nstring::<beni::Value>(b"carried = 7")
        .expect("the assignment must compile and run");
    let got = cxt
        .load_nstring(b"carried * 6")
        .expect("the second load sees the first load's local");

    assert_eq!(i32::try_convert(got, &mrb).ok(), Some(42));
}

#[test]
fn a_context_survives_a_parse_failure_and_keeps_loading() {
    let mrb = open_mrb();
    let mut cxt = Ccontext::new(&mrb).expect("allocating the compile context must succeed");
    cxt.filename(c"ccontext_test.rb");

    cxt.load_nstring::<beni::Value>(b"end")
        .expect_err("source that does not parse must surface as Err");
    let got = cxt
        .load_nstring(b"1 + 1")
        .expect("the context is still usable after a parse failure");

    assert_eq!(i32::try_convert(got, &mrb).ok(), Some(2));
}

/// Source both of mruby's compilers warn about and still run: a `-1`
/// after a method name reads as an argument or as a subtraction.
const AMBIGUOUS_ARGUMENT: &[u8] = b"def m(x)\n  x\nend\nm -1\n";

#[test]
fn warnings_carry_the_compiler_diagnostics_a_load_produced() {
    let mrb = open_mrb();
    let mut cxt = Ccontext::new(&mrb).expect("allocating the compile context must succeed");
    cxt.filename(c"ccontext_test.rb");

    let got = cxt
        .load_nstring(AMBIGUOUS_ARGUMENT)
        .expect("a warning must not change the load's outcome");

    assert_eq!(
        i32::try_convert(got, &mrb).ok(),
        Some(-1),
        "`-1` is read as the argument"
    );
    let warnings = cxt.warnings();
    assert_eq!(warnings.len(), 1, "got {warnings:?}");
    assert!(
        warnings[0].message().contains("ambiguous first argument"),
        "unexpected warning: {}",
        warnings[0].message()
    );
    assert_eq!(warnings[0].line(), 4);
}

#[test]
fn warnings_answer_empty_before_a_load_and_after_a_clean_one() {
    let mrb = open_mrb();
    let mut cxt = Ccontext::new(&mrb).expect("allocating the compile context must succeed");
    cxt.filename(c"ccontext_test.rb");

    assert!(cxt.warnings().is_empty(), "a context that has run no load");

    cxt.load_nstring::<beni::Value>(AMBIGUOUS_ARGUMENT)
        .expect("the warning source must still run");
    assert_eq!(cxt.warnings().len(), 1);

    cxt.load_nstring::<beni::Value>(b"Object.new")
        .expect("clean source must run");
    assert!(
        cxt.warnings().is_empty(),
        "warnings answer the most recent load, not every load"
    );
}

#[test]
fn compile_yields_a_program_that_has_not_run_yet() {
    let mrb = open_mrb();
    let mut cxt = Ccontext::new(&mrb).expect("allocating the compile context must succeed");
    cxt.filename(c"ccontext_test.rb");

    let program = cxt
        .generate_code(b"$ran = true; 7")
        .expect("plain source must compile");

    let ran = mrb.intern(b"$ran").expect("the name interns");
    assert!(
        mrb.gv_get::<_, Value>(ran)
            .expect("the global reads")
            .is_nil(),
        "compiling must not run what it compiled"
    );
    let got = program
        .call(&mrb, ())
        .unwrap_or_else(|_| panic!("the program must run when called"));
    assert_eq!(i32::try_convert(got, &mrb).ok(), Some(7));
    assert!(
        mrb.gv_get::<_, Value>(ran)
            .expect("the global reads")
            .is::<beni::Qtrue>(),
        "calling runs the program"
    );
}

fn compile_and_call_in_compiler(mrb: &Mrb, _self: Value) -> Value {
    Ccontext::new(mrb)
        .expect("allocating the compile context must succeed")
        .filename(c"top.rb")
        .generate_code(b"TOP_LEVEL_COMPILED = 42\ndef top_level_compiled; TOP_LEVEL_COMPILED; end")
        .expect("the source must compile")
        .call(mrb, ())
        .unwrap_or_else(|_| panic!("the program must run when called"))
}

#[test]
fn compile_inside_a_method_of_another_class_runs_at_the_top_level() {
    let mrb = open_mrb();
    let compiler = mrb
        .define_class(c"BeniSourceCompiler", mrb.class_object())
        .expect("defining the class must succeed");
    compiler
        .define_method(&mrb, c"run", beni::method!(compile_and_call_in_compiler, 0))
        .expect("defining the method must succeed");

    compiler
        .new_instance(&mrb, ())
        .expect("instantiating must succeed")
        .funcall::<_, _, beni::Value>(&mrb, c"run", ())
        .expect("the program must come back Ok");

    for name in ["TOP_LEVEL_COMPILED", "top_level_compiled"] {
        let answer = mrb
            .eval::<beni::Value>(name)
            .expect("the constant and the method must be defined at the top level");
        assert_eq!(i64::try_convert(answer, &mrb).ok(), Some(42));
    }
}

#[test]
fn compile_surfaces_a_parse_failure_the_way_a_load_does() {
    let mrb = open_mrb();
    let mut cxt = Ccontext::new(&mrb).expect("allocating the compile context must succeed");
    cxt.filename(c"ccontext_test.rb");

    let Err(err) = cxt.generate_code(b"def broken\n") else {
        panic!("source that does not parse must surface as Err");
    };

    match err {
        Error::Syntax(message) => assert!(
            message.line() > 0,
            "the diagnostic carries the line it points at"
        ),
        other => panic!("a parse failure must surface as Error::Syntax, got {other}"),
    }
}

#[test]
fn compile_leaves_the_context_running_its_next_load() {
    let mrb = open_mrb();
    let mut cxt = Ccontext::new(&mrb).expect("allocating the compile context must succeed");
    cxt.filename(c"ccontext_test.rb");

    cxt.generate_code(b"1").expect("plain source must compile");
    let got = cxt
        .load_nstring(b"$after = 3")
        .expect("the next load must run rather than compile");

    assert_eq!(i32::try_convert(got, &mrb).ok(), Some(3));
    assert_eq!(
        i32::try_convert(
            mrb.gv_get::<_, Value>(c"$after").expect("the global reads"),
            &mrb
        )
        .ok(),
        Some(3),
        "stopping before the run is settled per call, never kept on the context"
    );
}

#[test]
fn compile_records_the_warnings_it_produced() {
    let mrb = open_mrb();
    let mut cxt = Ccontext::new(&mrb).expect("allocating the compile context must succeed");
    cxt.filename(c"ccontext_test.rb");

    cxt.generate_code(b"a = 1\na = 2\n")
        .expect("source must compile");

    assert!(
        cxt.warnings().iter().all(|w| !w.message().is_empty()),
        "a warning the compiler recorded carries its text"
    );
}

#[test]
fn a_compiled_program_starts_without_the_contexts_top_level_locals() {
    let mrb = open_mrb();
    let mut cxt = Ccontext::new(&mrb).expect("allocating the compile context must succeed");
    cxt.filename(c"ccontext_test.rb");

    cxt.load_nstring::<beni::Value>(b"x = 5")
        .expect("the local must be set");
    let seen_by_a_load = cxt
        .load_nstring(b"x")
        .expect("a load through the same context sees the local");
    let program = cxt
        .generate_code(b"x")
        .expect("the same source must compile");
    let seen_by_the_program = program
        .call::<_, beni::Value>(&mrb, ())
        .unwrap_or_else(|_| panic!("the program must run when called"));

    assert_eq!(i32::try_convert(seen_by_a_load, &mrb).ok(), Some(5));
    assert!(
        seen_by_the_program.is_nil(),
        "the context's locals reach a program it runs, not one the caller runs"
    );
}

// Runs a load under a context of its own from inside a registered
// method, answering the exception it came back with, or nil when none.
fn load_nstring_inside(mrb: &Mrb, _self: Value) -> Value {
    let mut cxt = Ccontext::new(mrb).expect("allocating the context must succeed");
    cxt.filename(c"nested.rb");
    match cxt.load_nstring::<beni::Value>(b"raise 'from the nested context'") {
        Err(Error::Exception(exc)) => exc,
        _ => beni::value::qnil().as_value(),
    }
}

#[test]
fn load_nstring_inside_a_registered_method_hands_the_raise_back_as_err() {
    let mrb = open_mrb();
    mrb.class_object()
        .define_method(&mrb, c"load_inside", beni::method!(load_nstring_inside, 0))
        .expect("defining the method must succeed");

    let exc = beni::value::qnil()
        .as_value()
        .funcall::<_, _, beni::Value>(&mrb, c"load_inside", ())
        .expect("the raise must come back to the method that ran the load");

    assert_eq!(exc.classname(&mrb), "RuntimeError");
    assert!(Error::Exception(exc)
        .message(&mrb)
        .contains("from the nested context"));
}

fn filename_of(len: usize) -> std::ffi::CString {
    std::ffi::CString::new(vec![b'a'; len]).expect("the filename holds no NUL")
}

#[test]
fn a_filename_too_long_to_be_a_symbol_fails_each_load_with_argument_error() {
    let mrb = open_mrb();
    let argument_error = mrb
        .exc_get(c"ArgumentError")
        .expect("ArgumentError is built in");
    let name = filename_of(u16::MAX as usize);
    let mut cxt = Ccontext::new(&mrb).expect("allocating the compile context must succeed");
    cxt.filename(&name);

    let attempts: [(&str, Option<Error>); 3] = [
        ("a load", cxt.load_nstring::<beni::Value>(b"1 + 1").err()),
        (
            "a load of source that does not parse",
            cxt.load_nstring::<beni::Value>(b"1 +").err(),
        ),
        ("a compile", cxt.generate_code(b"1 + 1").err()),
    ];

    for (what, err) in attempts {
        let err = err.unwrap_or_else(|| panic!("{what} must fail"));
        assert!(
            err.is_kind_of(&mrb, argument_error),
            "{what} must carry the ArgumentError, got {err}"
        );
    }
    assert!(pending_exception(&mrb).is_nil());
}

#[test]
fn a_load_failing_on_a_raise_answers_no_warnings_of_the_load_before() {
    let mrb = open_mrb();
    let mut cxt = Ccontext::new(&mrb).expect("allocating the compile context must succeed");
    cxt.load_nstring::<beni::Value>(AMBIGUOUS_ARGUMENT)
        .expect("the warning source must still run");
    assert_eq!(cxt.warnings().len(), 1);

    cxt.filename(&filename_of(u16::MAX as usize));
    cxt.load_nstring::<beni::Value>(AMBIGUOUS_ARGUMENT)
        .expect_err("a filename too long to be a symbol fails the load");

    assert!(
        cxt.warnings().is_empty(),
        "warnings answer the most recent load, got {:?}",
        cxt.warnings()
    );
}

#[test]
fn a_filename_one_byte_short_of_the_limit_loads() {
    let mrb = open_mrb();
    let name = filename_of(u16::MAX as usize - 1);
    let mut cxt = Ccontext::new(&mrb).expect("allocating the compile context must succeed");
    cxt.filename(&name);

    let got = cxt
        .load_nstring(b"1 + 1")
        .expect("the longest filename a symbol holds must load");

    assert_eq!(i32::try_convert(got, &mrb).ok(), Some(2));
}

/// The backtrace of the exception a load under `cxt` raises.
fn raised_backtrace(mrb: &Mrb, cxt: &Ccontext<'_>) -> Vec<String> {
    match cxt
        .load_nstring::<beni::Value>(b"raise 'stop'")
        .expect_err("the raise surfaces")
    {
        Error::Exception(exc) => Error::Exception(exc).backtrace(mrb),
        other => panic!("a raise must surface as Error::Exception, got {other}"),
    }
}

#[test]
fn a_context_with_no_filename_stamps_the_releases_default_and_keeps_its_warnings() {
    let mrb = open_mrb();
    let cxt = Ccontext::new(&mrb).expect("allocating the compile context must succeed");

    cxt.load_nstring::<beni::Value>(AMBIGUOUS_ARGUMENT)
        .expect("a warning must not change the load's outcome");
    assert_eq!(cxt.warnings().len(), 1, "the context answers the warning");

    // Before mruby 4.1 code compiled with no filename carries no lines;
    // from 4.1 the compiler names it `-e`.
    let expected: &[&str] = if cfg!(mruby_lt_4_1) { &[] } else { &["-e:1"] };
    assert_eq!(raised_backtrace(&mrb, &cxt), expected);
}

#[test]
fn setting_a_filename_again_replaces_the_one_before() {
    let mrb = open_mrb();
    let mut cxt = Ccontext::new(&mrb).expect("allocating the compile context must succeed");
    cxt.filename(c"first.rb").filename(c"second.rb");

    let backtrace = raised_backtrace(&mrb, &cxt);

    assert_eq!(backtrace.first().map(String::as_str), Some("second.rb:1"));
}

/// mruby 4.1 interns a compiled program's method names while it generates
/// the program, past the parse that interns its locals; with every dynamic
/// symbol slot held, that intern raises.
#[cfg(mruby_gte_4_1)]
#[test]
fn compile_surfaces_a_raise_while_generating_as_err() {
    let _sweep = crate::support::sweep_lock();
    let mrb = open_mrb();
    let held = mrb.ary_new();
    mrb.gv_set(c"$beni_held_symbols", held)
        .expect("a global keeps the symbols reachable");
    let mut n = 0usize;
    while let Ok(sym) = beni::Symbol::new(&mrb, format!("beni_held_{n}")) {
        held.push(&mrb, sym)
            .expect("an unfrozen Array accepts a push");
        n += 1;
    }
    let cxt = Ccontext::new(&mrb).expect("allocating the compile context must succeed");

    let err = cxt
        .generate_code(b"beni_never_interned_before(1)")
        .err()
        .expect("generating the program interns a name no slot is left for");

    let runtime_error = mrb
        .exc_get(c"RuntimeError")
        .expect("a core exception class");
    assert!(
        err.is_kind_of(&mrb, runtime_error),
        "got {}",
        err.message(&mrb)
    );
}
