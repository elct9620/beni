use crate::support::open_mrb;
use beni::prelude::*;
use beni::scan_args::{get_kwargs, scan_args};
use beni::{Error, IntoValue, Mrb, Proc, RArray, RHash, TryConvert, Value};

/// Define `name` on `Object` as a `-1` method running `body`.
fn define(mrb: &Mrb, name: &core::ffi::CStr, def: beni::MethodDef) {
    mrb.class_object()
        .define_method(mrb, name, def)
        .expect("registering the reader must succeed");
}

/// Run `source` and read its result as `T`, failing on any raise.
fn eval<T: TryConvert>(mrb: &Mrb, source: &str) -> T {
    let value = mrb
        .eval::<beni::Value>(source)
        .unwrap_or_else(|err| panic!("{source} raised: {}", err.message(mrb)));
    T::try_convert(value, mrb)
        .unwrap_or_else(|_| panic!("{source} answered {}", value.inspect(mrb)))
}

/// Run `source`, which must raise, and answer the exception's class name
/// and message.
fn raise_of(mrb: &Mrb, source: &str) -> (String, String) {
    match mrb.eval::<beni::Value>(source) {
        Err(Error::Exception(exc)) => (exc.classname(mrb), Error::Exception(exc).message(mrb)),
        other => panic!("{source} must raise, got {other:?}"),
    }
}

fn ints(mrb: &Mrb, values: &[i32]) -> Value {
    let values: Vec<Value> = values.iter().map(|v| v.into_value(mrb)).collect();
    mrb.ary_new_from_values(&values).unwrap().as_value()
}

// def m(a, b = nil, *rest, c) — answered as [a, b || -1, *rest, c].
fn every_positional_part(mrb: &Mrb, _self: Value, _args: &[Value]) -> Result<Value, Error> {
    let args = scan_args::<(i32,), (Option<i32>,), Vec<i32>, (i32,), (), ()>(mrb)?;
    let (a,) = args.required;
    let (b,) = args.optional;
    let (c,) = args.trailing;
    let mut out = vec![a, b.unwrap_or(-1)];
    out.extend(args.splat);
    out.push(c);
    Ok(ints(mrb, &out))
}

#[test]
fn positionals_fill_required_and_trailing_before_optional_and_splat() {
    let mrb = open_mrb();
    define(&mrb, c"parts", beni::method!(every_positional_part, -1));

    let read = |src| eval::<RArray>(&mrb, src).as_value().inspect(&mrb);
    assert_eq!(read("parts(1, 2)"), "[1, -1, 2]");
    assert_eq!(read("parts(1, 2, 3)"), "[1, 2, 3]");
    assert_eq!(read("parts(1, 2, 3, 4, 5)"), "[1, 2, 3, 4, 5]");
}

// def m(a, b = nil)
fn bounded(mrb: &Mrb, _self: Value, _args: &[Value]) -> Result<(), Error> {
    scan_args::<(Value,), (Option<Value>,), (), (), (), ()>(mrb)?;
    Ok(())
}

#[test]
fn a_positional_count_outside_the_shape_is_mrubys_argument_error() {
    let mrb = open_mrb();
    define(&mrb, c"parts", beni::method!(every_positional_part, -1));
    define(&mrb, c"bounded", beni::method!(bounded, -1));

    assert_eq!(
        raise_of(&mrb, "parts(1)"),
        (
            "ArgumentError".into(),
            "wrong number of arguments (given 1, expected 2+)".into()
        )
    );
    assert_eq!(
        raise_of(&mrb, "bounded(1, 2, 3)"),
        (
            "ArgumentError".into(),
            "wrong number of arguments (given 3, expected 1..2)".into()
        )
    );
}

#[test]
fn a_positional_of_the_wrong_type_is_a_type_error() {
    let mrb = open_mrb();
    define(&mrb, c"parts", beni::method!(every_positional_part, -1));

    assert_eq!(raise_of(&mrb, "parts('x', 2)").0, "TypeError");
    assert_eq!(raise_of(&mrb, "parts(1, 2, 'x', 4)").0, "TypeError");
}

// def m(*rest, **kw) — answered as [rest.size, kw].
fn keyword_hash(mrb: &Mrb, _self: Value, _args: &[Value]) -> Result<Value, Error> {
    let args = scan_args::<(), (), RArray, (), RHash, ()>(mrb)?;
    Ok(mrb
        .ary_new_from_values(&[
            (args.splat.len() as i32).into_value(mrb),
            args.keywords.as_value(),
        ])
        .unwrap()
        .as_value())
}

#[test]
fn the_keyword_hash_holds_keywords_apart_from_the_positionals() {
    let mrb = open_mrb();
    define(&mrb, c"kw", beni::method!(keyword_hash, -1));

    let read = |src| eval::<RArray>(&mrb, src).as_value().inspect(&mrb);
    assert_eq!(read("kw(1, a: 2)"), "[1, {a: 2}]");
    assert_eq!(read("kw(1, {a: 2})"), "[2, {}]");
    assert_eq!(read("kw"), "[0, {}]");
}

// def m(*rest) — answered as the splat itself.
fn splat_only(mrb: &Mrb, _self: Value, _args: &[Value]) -> Result<Value, Error> {
    Ok(scan_args::<(), (), RArray, (), (), Option<Proc>>(mrb)?
        .splat
        .as_value())
}

#[test]
fn without_a_keyword_part_the_keywords_read_as_the_last_positional() {
    let mrb = open_mrb();
    define(&mrb, c"splat", beni::method!(splat_only, -1));

    assert_eq!(
        eval::<RArray>(&mrb, "splat(1, a: 2)")
            .as_value()
            .inspect(&mrb),
        "[1, {a: 2}]"
    );
}

#[test]
fn an_array_splat_and_an_optional_block_fit_every_call() {
    let mrb = open_mrb();
    define(&mrb, c"splat", beni::method!(splat_only, -1));

    for src in [
        "splat",
        "splat(1, 2, 3)",
        "splat(a: 1) { }",
        "splat(*(1..20), k: 1)",
    ] {
        eval::<RArray>(&mrb, src);
    }
}

// Holds the splat across a full collection and a dispatch before reading it.
fn splat_across_reentry(mrb: &Mrb, _self: Value, _args: &[Value]) -> Result<Value, Error> {
    let splat = scan_args::<(), (), RArray, (), (), ()>(mrb)?.splat;
    mrb.gc_start();
    splat
        .as_value()
        .funcall::<_, _, Value>(mrb, "inspect", ())?;
    Ok(splat.as_value())
}

#[test]
fn an_array_splat_survives_a_collection_and_a_reentry() {
    let mrb = open_mrb();
    define(&mrb, c"held", beni::method!(splat_across_reentry, -1));

    assert_eq!(
        eval::<RArray>(&mrb, "held('a' * 3, 'b' * 3)")
            .as_value()
            .inspect(&mrb),
        r#"["aaa", "bbb"]"#
    );
}

fn required_block(mrb: &Mrb, _self: Value, _args: &[Value]) -> Result<Value, Error> {
    let block = scan_args::<(), (), (), (), (), Proc>(mrb)?.block;
    block.call(mrb, ())
}

fn optional_block(mrb: &Mrb, _self: Value, _args: &[Value]) -> Result<Value, Error> {
    Ok(scan_args::<(), (), (), (), (), Option<Proc>>(mrb)?
        .block
        .is_some()
        .into_value(mrb))
}

fn ignored_block(mrb: &Mrb, _self: Value, _args: &[Value]) -> Result<(), Error> {
    scan_args::<(), (), (), (), (), ()>(mrb)?;
    Ok(())
}

#[test]
fn the_block_part_requires_accepts_or_ignores_the_block() {
    let mrb = open_mrb();
    define(&mrb, c"required", beni::method!(required_block, -1));
    define(&mrb, c"optional", beni::method!(optional_block, -1));
    define(&mrb, c"ignored", beni::method!(ignored_block, -1));

    assert_eq!(eval::<i32>(&mrb, "required { 7 }"), 7);
    assert_eq!(
        raise_of(&mrb, "required"),
        ("ArgumentError".into(), "no block given".into())
    );
    assert!(eval::<bool>(&mrb, "optional { }"));
    assert!(!eval::<bool>(&mrb, "optional"));
    assert!(eval::<Value>(&mrb, "ignored { }").is_nil());
}

thread_local! {
    static GUARD_DROPS: core::cell::Cell<usize> = const { core::cell::Cell::new(0) };
}

struct ReadGuard;

impl Drop for ReadGuard {
    fn drop(&mut self) {
        GUARD_DROPS.with(|drops| drops.set(drops.get() + 1));
    }
}

fn guarded(mrb: &Mrb, _self: Value, _args: &[Value]) -> Result<(), Error> {
    let _guard = ReadGuard;
    scan_args::<(i32,), (), (), (), (), Proc>(mrb)?;
    Ok(())
}

#[test]
fn a_call_that_does_not_fit_leaves_the_body_through_its_own_return() {
    let mrb = open_mrb();
    define(&mrb, c"guarded", beni::method!(guarded, -1));

    for src in ["guarded", "guarded('x') { }", "guarded(1)"] {
        let before = GUARD_DROPS.with(core::cell::Cell::get);
        raise_of(&mrb, src);
        assert_eq!(GUARD_DROPS.with(core::cell::Cell::get), before + 1, "{src}");
    }
}

fn or_nil(mrb: &Mrb, value: Option<impl IntoValue>) -> Value {
    value.map_or(beni::value::qnil().as_value(), |value| {
        value.into_value(mrb)
    })
}

// def t(a:, b:, c: nil, **rest) — answered as [a, b, c, rest].
fn named_keywords(mrb: &Mrb, _self: Value, _args: &[Value]) -> Result<Value, Error> {
    let keywords = scan_args::<(), (), (), (), RHash, ()>(mrb)?.keywords;
    let kw =
        get_kwargs::<_, (String, i32), (Option<bool>,), RHash>(mrb, keywords, &["a", "b"], &["c"])?;
    let (a, b) = kw.required;
    let (c,) = kw.optional;
    Ok(mrb
        .ary_new_from_values(&[
            mrb.str_new(a.as_bytes()).unwrap().as_value(),
            b.into_value(mrb),
            or_nil(mrb, c),
            kw.splat.as_value(),
        ])
        .unwrap()
        .as_value())
}

#[test]
fn named_keywords_bind_required_optional_and_rest() {
    let mrb = open_mrb();
    define(&mrb, c"named", beni::method!(named_keywords, -1));

    let read = |src| eval::<RArray>(&mrb, src).as_value().inspect(&mrb);
    assert_eq!(
        read("named(a: 'x', b: 1, c: true, d: 2)"),
        r#"["x", 1, true, {d: 2}]"#
    );
    assert_eq!(read("named(b: 1, a: 'x')"), r#"["x", 1, nil, {}]"#);
    assert_eq!(
        raise_of(&mrb, "named(b: 1)"),
        ("ArgumentError".into(), "missing keyword: a".into())
    );
    assert_eq!(raise_of(&mrb, "named(a: 1, b: 1)").0, "TypeError");
}

// def t(c: nil, d: nil) — answered as [c, d, the keyword hash's size afterwards].
fn optional_keywords(mrb: &Mrb, _self: Value, _args: &[Value]) -> Result<Value, Error> {
    let keywords = scan_args::<(), (), (), (), RHash, ()>(mrb)?.keywords;
    let kw = get_kwargs::<_, (), (Option<i32>, Option<i32>), ()>(mrb, keywords, &[], &["c", "d"])?;
    let (c, d) = kw.optional;
    Ok(mrb
        .ary_new_from_values(&[
            or_nil(mrb, c),
            or_nil(mrb, d),
            (keywords.len() as i32).into_value(mrb),
        ])
        .unwrap()
        .as_value())
}

#[test]
fn an_optional_keyword_the_hash_lacks_binds_none_and_the_hash_stays_whole() {
    let mrb = open_mrb();
    define(&mrb, c"optional_kw", beni::method!(optional_keywords, -1));

    assert_eq!(
        eval::<RArray>(&mrb, "optional_kw(d: 4)")
            .as_value()
            .inspect(&mrb),
        "[nil, 4, 1]"
    );
}

#[test]
fn a_keyword_no_list_names_is_an_argument_error_without_a_rest() {
    let mrb = open_mrb();
    define(&mrb, c"optional_kw", beni::method!(optional_keywords, -1));

    assert_eq!(
        raise_of(&mrb, "optional_kw(c: 1, e: 5)"),
        ("ArgumentError".into(), "unknown keyword: e".into())
    );
}

fn mismatched_names(mrb: &Mrb, _self: Value, _args: &[Value]) -> Result<(), Error> {
    let keywords = mrb.hash_new();
    get_kwargs::<_, (i32, i32), (), ()>(mrb, keywords, &["a"], &[])?;
    Ok(())
}

#[test]
fn a_name_list_that_differs_from_its_part_panics() {
    let mrb = open_mrb();
    define(&mrb, c"mismatched", beni::method!(mismatched_names, -1));

    assert_eq!(raise_of(&mrb, "mismatched").0, "RuntimeError");
}

#[test]
fn check_arity_answers_mrubys_count_error_outside_its_bounds() {
    let mrb = open_mrb();
    assert!(mrb.check_arity(2, 2..=4).is_ok());
    assert!(mrb.check_arity(7, 1..).is_ok());
    let cases = [
        (
            1,
            mrb.check_arity(1, 2..=4),
            "wrong number of arguments (given 1, expected 2..4)",
        ),
        (
            5,
            mrb.check_arity(5, 2..5),
            "wrong number of arguments (given 5, expected 2..4)",
        ),
        (
            0,
            mrb.check_arity(0, 1..),
            "wrong number of arguments (given 0, expected 1+)",
        ),
        (
            3,
            mrb.check_arity(3, ..=2),
            "wrong number of arguments (given 3, expected 0..2)",
        ),
        (
            1,
            mrb.check_arity(1, 0..1),
            "wrong number of arguments (given 1, expected 0)",
        ),
    ];
    let argument_error = mrb.exc_get(c"ArgumentError").unwrap();
    for (given, result, message) in cases {
        let err = result.expect_err("a count outside the bounds");
        assert!(err.is_kind_of(&mrb, argument_error), "given {given}");
        assert_eq!(err.message(&mrb), message);
    }
}

#[test]
fn check_arity_saturates_counts_past_the_widths_mruby_takes() {
    let mrb = open_mrb();
    let given = mrb.check_arity(usize::MAX, 2..=2).unwrap_err();
    let bound = mrb.check_arity(0, (usize::MAX / 2 + 1)..).unwrap_err();

    assert_eq!(
        given.message(&mrb),
        format!(
            "wrong number of arguments (given {}, expected 2)",
            beni::sys::mrb_int::MAX
        )
    );
    assert_eq!(
        bound.message(&mrb),
        format!(
            "wrong number of arguments (given 0, expected {}+)",
            core::ffi::c_int::MAX
        )
    );
}
