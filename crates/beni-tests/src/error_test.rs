use crate::support::{open_mrb, Is};
use beni::prelude::*;
use beni::scan_args::scan_args;
use beni::{Ccontext, Error, IntoValue, Module, Mrb, Proc, RArray, Symbol, TryConvert, Value};

#[test]
fn new_builds_an_exception_error_carrying_the_message() {
    let mrb = open_mrb();
    let runtime_error = mrb
        .exc_get(c"RuntimeError")
        .expect("RuntimeError is a core class");

    let err = Error::new(&mrb, runtime_error, "boom");

    // The constructor produces the Exception variant, and the
    // exception renders the message it was built with.
    assert!(matches!(err, Error::Exception(_)));
    assert_eq!(err.message(&mrb), "boom");
}

#[test]
fn backtrace_reads_the_frames_a_raise_under_a_context_carries() {
    use beni::Ccontext;

    let mrb = open_mrb();
    let mut cxt = Ccontext::new(&mrb).expect("allocating the compiler context must succeed");
    cxt.filename(c"backtrace_test.rb");

    let err = cxt
        .load_nstring::<beni::Value>(
            b"def outer\n  inner\nend\ndef inner\n  raise 'deep'\nend\nouter\n",
        )
        .expect_err("the raise must surface as Err");

    let frames = err.backtrace(&mrb);
    assert!(!frames.is_empty(), "a recorded filename packs a backtrace");
    assert!(
        frames.iter().any(|f| f.contains("backtrace_test.rb")),
        "the frames name the recorded filename: {frames:?}"
    );
    assert!(
        frames.iter().any(|f| f.contains("inner")),
        "the frames name the raising method: {frames:?}"
    );
}

#[test]
fn backtrace_returns_empty_for_an_error_carrying_no_exception() {
    use beni::Ccontext;

    let mrb = open_mrb();
    let mut cxt = Ccontext::new(&mrb).expect("allocating the compiler context must succeed");
    cxt.filename(c"backtrace_test.rb");

    let syntax = cxt
        .load_nstring::<beni::Value>(b"end")
        .expect_err("source that does not parse must surface as Err");
    assert!(
        syntax.backtrace(&mrb).is_empty(),
        "a program that never compiled never ran"
    );

    assert!(Error::Panic("boom".to_owned()).backtrace(&mrb).is_empty());
}

#[test]
fn backtrace_returns_empty_for_an_exception_holding_none() {
    let mrb = open_mrb();

    // Built in Rust rather than raised, so nothing ever packed frames
    // onto it.
    let err = Error::new(&mrb, mrb.exc_get(c"RuntimeError").unwrap(), "unraised");

    assert!(err.backtrace(&mrb).is_empty());
}

/// Collect with nothing but `err` holding its exception, and require
/// that exception to still be one. A reclaimed object reads back as no
/// longer an exception, so this observes survival without dereferencing
/// what the collector may have freed.
fn assert_exception_survives_a_collection(mrb: &Mrb, err: &Error) {
    let Error::Exception(exc) = err else {
        panic!("the error must carry an exception, got {err:?}")
    };
    mrb.gc_start();
    assert!(
        exc.is::<beni::Exception>(),
        "the collection reclaimed the exception"
    );
}

#[test]
fn a_load_error_keeps_its_exception_through_a_collection() {
    let mrb = open_mrb();

    let err = mrb
        .eval::<beni::Value>("raise 'boom'")
        .expect_err("a raising script must come back Err");

    assert_exception_survives_a_collection(&mrb, &err);
    assert!(err.message(&mrb).contains("boom"));
}

#[test]
fn a_context_load_error_keeps_its_frames_through_a_collection() {
    use beni::Ccontext;

    let mrb = open_mrb();
    let mut cxt = Ccontext::new(&mrb).expect("allocating the context must succeed");
    cxt.filename(c"collected.rb");

    let err = cxt
        .load_nstring::<beni::Value>(b"raise 'boom'")
        .expect_err("a raising script must come back Err");

    assert_exception_survives_a_collection(&mrb, &err);
    // The frames are packed onto the exception and unpacked on demand,
    // so they are only readable while the exception itself is.
    assert!(
        err.backtrace(&mrb)
            .iter()
            .any(|frame| frame.contains("collected.rb")),
        "the recorded frames outlive the collection too"
    );
}

#[test]
fn a_bytecode_load_error_keeps_its_exception_through_a_collection() {
    use beni::{Ccontext, DumpOptions};

    let mrb = open_mrb();
    let mut cxt = Ccontext::new(&mrb).expect("allocating the context must succeed");
    cxt.filename(c"collected.rb");
    let bytes = cxt
        .generate_code(b"raise 'boom'")
        .expect("the source must compile")
        .dump(&mrb, DumpOptions::default())
        .expect("a Proc compiled from source must dump");

    // SAFETY: the blob is this interpreter's own dump.
    let err = unsafe { mrb.load_irep::<beni::Value>(&bytes) }
        .expect_err("a program that raises must not come back Ok");

    assert_exception_survives_a_collection(&mrb, &err);
    assert!(err.message(&mrb).contains("boom"));
}

#[test]
fn a_protected_raise_keeps_its_exception_through_a_collection() {
    let mrb = open_mrb();

    let err = beni::sys::protect(&mrb, |m| {
        // SAFETY: `m` is the live VM inside the protected frame;
        // `RuntimeError` is a core class so the lookup cannot fail;
        // `mrb_raise` long-jumps to the protect frame.
        unsafe {
            let runtime_error = beni::sys::mrb_class_get(m.as_ptr(), c"RuntimeError".as_ptr());
            beni::sys::mrb_raise(m.as_ptr(), runtime_error, c"boom".as_ptr());
        }
    })
    .expect_err("a raise inside the body must surface as Err");

    assert_exception_survives_a_collection(&mrb, &err);
    assert!(err.message(&mrb).contains("boom"));
}

#[test]
fn is_kind_of_walks_the_ancestry_of_the_carried_exception() {
    let mrb = open_mrb();
    let class = |name: &core::ffi::CStr| mrb.exc_get(name).expect("a core exception class");

    let err = mrb
        .eval::<beni::Value>("raise ArgumentError, 'bad'")
        .expect_err("the raise must surface as Err");

    assert!(err.is_kind_of(&mrb, class(c"ArgumentError")));
    assert!(err.is_kind_of(&mrb, class(c"StandardError")));
    assert!(err.is_kind_of(&mrb, mrb.class_object()));
    assert!(!err.is_kind_of(&mrb, class(c"TypeError")));
}

#[test]
fn is_kind_of_holds_for_a_module_the_exception_class_includes() {
    let mrb = open_mrb();

    let err = mrb
        .eval::<beni::Value>(
            "module BeniTag; end; module BeniUnrelated; end
              class BeniTaggedError < StandardError; include BeniTag; end
              raise BeniTaggedError",
        )
        .expect_err("the raise must surface as Err");

    let tag = mrb.module_get(c"BeniTag").expect("the module is defined");
    let unrelated = mrb
        .module_get(c"BeniUnrelated")
        .expect("the module is defined");
    assert!(err.is_kind_of(&mrb, tag));
    assert!(!err.is_kind_of(&mrb, unrelated));
}

#[test]
fn is_kind_of_returns_false_for_an_error_carrying_no_exception() {
    let mrb = open_mrb();
    let exception = mrb.exc_get(c"Exception").expect("a core exception class");
    let syntax_error = mrb.exc_get(c"SyntaxError").expect("a core exception class");

    let syntax = mrb
        .eval::<beni::Value>("end")
        .expect_err("source that does not parse must surface as Err");

    assert!(matches!(syntax, Error::Syntax(_)));
    assert!(!syntax.is_kind_of(&mrb, syntax_error));
    assert!(!syntax.is_kind_of(&mrb, exception));
    assert!(!Error::Panic("boom".to_owned()).is_kind_of(&mrb, exception));
}

/// Yield the captured block, which breaks out, and return whether the
/// escaped break error counts as an `Exception`.
fn break_is_an_exception(mrb: &Mrb, _self: Value, _args: &[Value]) -> Result<Value, Error> {
    let block = scan_args::<(Symbol,), (), RArray, (), (), Proc>(mrb)?.block;
    let exception = mrb.exc_get(c"Exception")?;
    let err = block
        .call::<_, beni::Value>(mrb, ())
        .expect_err("the block breaks out");
    let Error::Exception(escaped) = &err else {
        panic!("a break is returned as Error::Exception, got {err}");
    };
    assert!(
        escaped.as_break().is_some(),
        "the escaped value is a break object"
    );
    Ok(err.is_kind_of(mrb, exception).into_value(mrb))
}

#[test]
fn is_kind_of_returns_false_for_a_break_object() {
    let mrb = open_mrb();
    let class = mrb
        .define_class(c"BeniBreakKindProbe", mrb.class_object())
        .expect("defining the probe class must succeed");
    class
        .define_method(&mrb, c"run", beni::method!(break_is_an_exception, -1))
        .expect("registering the probe method must succeed");
    let recv = class
        .new_instance(&mrb, ())
        .expect("the receiver constructs");
    mrb.gv_set(c"$beni_break_kind_recv", recv)
        .expect("the name interns");

    let mut cxt = Ccontext::new(&mrb).expect("allocating the compiler context");
    cxt.filename(c"break_kind_test.rb");
    let got = cxt
        .load_nstring(b"$beni_break_kind_recv.run(:tag) { break 1 }")
        .expect("the probe returns without raising");

    assert!(!bool::try_convert(got, &mrb).expect("the probe returns a boolean"));
}

/// The environment variable naming which report the child run makes.
const REPORT: &str = "BENI_ERROR_TEST_REPORT";

/// Re-run this test binary on `report_in_child` alone, which makes the
/// report `case` names, so the stream it writes and the way the process
/// ends can be read from outside it. The C runtime writes the platform's
/// newline, `\r\n` on Windows's text-mode stderr, so the stream comes
/// back with each one read as `\n`.
fn report_in_a_child(case: &str) -> std::process::Output {
    let mut output =
        std::process::Command::new(std::env::current_exe().expect("the test binary has a path"))
            .args(["--exact", "error_test::report_in_child", "--nocapture"])
            .env(REPORT, case)
            .output()
            .expect("the test binary re-runs");
    output.stderr = output
        .stderr
        .split(|&byte| byte == b'\n')
        .map(|line| line.strip_suffix(b"\r").unwrap_or(line))
        .collect::<Vec<_>>()
        .join(&b'\n');
    output
}

#[test]
fn report_in_child() {
    let Ok(case) = std::env::var(REPORT) else {
        return;
    };
    let mrb = open_mrb();
    match case.as_str() {
        "warn" => mrb
            .warn("careful\0with bytes")
            .expect("a short warning is written"),
        "bug" => beni::error::bug(&mrb, "broken"),
        "bug-nul" => beni::error::bug(&mrb, "bro\0ken"),
        other => panic!("no report named {other}"),
    }
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack
        .windows(needle.len())
        .any(|window| window == needle)
}

#[test]
fn warn_writes_the_whole_message_as_a_warning_line() {
    let output = report_in_a_child("warn");

    assert!(output.status.success());
    assert!(contains(&output.stderr, b"warning: careful\0with bytes\n"));
}

#[test]
fn bug_writes_the_message_and_ends_the_process_with_a_failure() {
    let output = report_in_a_child("bug");

    assert!(!output.status.success());
    assert!(contains(&output.stderr, b"bug: broken\n"));
}

#[test]
fn bug_writes_a_message_holding_a_nul_as_panic() {
    let output = report_in_a_child("bug-nul");

    assert!(!output.status.success());
    assert!(contains(&output.stderr, b"bug: panic\n"));
}

#[cfg(windows)]
#[test]
fn warn_returns_argument_error_for_a_message_longer_than_an_mruby_string() {
    let mrb = open_mrb();
    let message = "x".repeat(2 * 1024 * 1024);

    let err = mrb.warn(&message).expect_err("mruby caps its strings here");

    assert!(err.is_kind_of(&mrb, mrb.exc_get(c"ArgumentError").unwrap()));
}
