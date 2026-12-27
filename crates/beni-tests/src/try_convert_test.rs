//! `TryConvert`, the conversion a method's receiver and arguments go through:
//! what each target converts, and the exception — class and wording
//! mruby's own — every other value is rejected with.

use crate::support::{open_mrb, Is};
use beni::prelude::*;
use beni::{
    Error, ExceptionClass, Mrb, Proc, RArray, RClass, RHash, RModule, RString, Range, Symbol,
    TryConvert, TryConvertOwned, Value,
};
use core::num::{NonZeroI32, NonZeroU8};
use std::collections::{BTreeMap, HashMap};
use std::ffi::CString;
use std::path::PathBuf;

fn eval(mrb: &Mrb, source: &str) -> Value {
    mrb.eval::<beni::Value>(source)
        .unwrap_or_else(|err| panic!("{source} raised: {}", err.message(mrb)))
}

fn convert<T: TryConvert>(mrb: &Mrb, source: &str) -> T {
    T::try_convert(eval(mrb, source), mrb)
        .unwrap_or_else(|err| panic!("{source} failed to convert: {}", err.message(mrb)))
}

/// The class name and message of the exception converting `source`
/// into `T` returns.
fn rejection<T: TryConvert>(mrb: &Mrb, source: &str) -> (String, String) {
    match T::try_convert(eval(mrb, source), mrb) {
        Err(Error::Exception(exc)) => (exc.classname(mrb), Error::Exception(exc).message(mrb)),
        Err(other) => panic!("{source} returned a non-exception error: {other:?}"),
        Ok(_) => panic!("{source} must not convert"),
    }
}

fn pair(class: &str, message: &str) -> (String, String) {
    (class.to_owned(), message.to_owned())
}

#[test]
fn an_integer_target_takes_an_integer_and_truncates_a_float() {
    let mrb = open_mrb();
    assert_eq!(convert::<i32>(&mrb, "42"), 42);
    assert_eq!(convert::<i32>(&mrb, "1.9"), 1);
    assert_eq!(convert::<i64>(&mrb, "-2.5"), -2);
    assert_eq!(convert::<i128>(&mrb, "7"), 7);
    assert_eq!(convert::<usize>(&mrb, "3"), 3);
}

#[test]
fn an_integer_outside_the_target_is_a_range_error() {
    let mrb = open_mrb();
    assert_eq!(
        rejection::<u8>(&mrb, "300"),
        pair("RangeError", "300 out of range")
    );
    assert_eq!(
        rejection::<u128>(&mrb, "-1"),
        pair("RangeError", "-1 out of range")
    );
    assert_eq!(rejection::<i32>(&mrb, "(0.0/0.0)").0, "RangeError");
}

#[test]
fn a_non_numeric_integer_argument_is_a_type_error() {
    let mrb = open_mrb();
    assert_eq!(
        rejection::<i32>(&mrb, "'x'"),
        pair("TypeError", "String cannot be converted to Integer")
    );
    assert_eq!(
        rejection::<i32>(&mrb, "nil"),
        pair("TypeError", "nil cannot be converted to Integer")
    );
}

#[test]
fn a_non_zero_target_rejects_zero() {
    let mrb = open_mrb();
    assert_eq!(convert::<NonZeroI32>(&mrb, "5").get(), 5);
    assert_eq!(
        rejection::<NonZeroU8>(&mrb, "0"),
        pair("ArgumentError", "value must be non-zero")
    );
}

#[test]
fn a_float_target_takes_a_float_and_widens_an_integer() {
    let mrb = open_mrb();
    assert_eq!(convert::<f64>(&mrb, "1.5"), 1.5);
    assert_eq!(convert::<f64>(&mrb, "3"), 3.0);
    assert_eq!(convert::<f32>(&mrb, "0.25"), 0.25);
    assert_eq!(
        rejection::<f64>(&mrb, "nil"),
        pair("TypeError", "can't convert nil into Float")
    );
    assert_eq!(
        rejection::<f64>(&mrb, "'x'"),
        pair("TypeError", "String cannot be converted to Float")
    );
}

#[test]
fn value_bool_and_option_convert_as_their_downcasts_do() {
    let mrb = open_mrb();
    assert!(convert::<Value>(&mrb, "nil").is_nil());
    assert!(!convert::<bool>(&mrb, "false"));
    assert!(convert::<bool>(&mrb, "0"));
    assert_eq!(convert::<Option<i32>>(&mrb, "nil"), None);
    assert_eq!(convert::<Option<i32>>(&mrb, "4"), Some(4));
    assert_eq!(rejection::<Option<i32>>(&mrb, "'x'").0, "TypeError");
}

#[test]
fn a_handle_converts_its_own_tag_and_dispatches_no_conversion() {
    let mrb = open_mrb();
    convert::<RString>(&mrb, "'s'");
    convert::<RArray>(&mrb, "[]");
    convert::<RHash>(&mrb, "{}");
    convert::<Symbol>(&mrb, ":s");
    convert::<Range>(&mrb, "1..2");
    convert::<Proc>(&mrb, "proc {}");
    assert_eq!(
        rejection::<RString>(&mrb, "o = Object.new; def o.to_str; 's'; end; o"),
        pair("TypeError", "Object cannot be converted to String")
    );
    assert_eq!(
        rejection::<RArray>(&mrb, "1"),
        pair("TypeError", "Integer cannot be converted to Array")
    );
    assert_eq!(
        rejection::<RHash>(&mrb, "true"),
        pair("TypeError", "true cannot be converted to Hash")
    );
    assert_eq!(
        rejection::<Symbol>(&mrb, "'s'"),
        pair("TypeError", "String cannot be converted to Symbol")
    );
    assert_eq!(
        rejection::<Range>(&mrb, "[]"),
        pair("TypeError", "Array cannot be converted to Range")
    );
}

#[test]
fn a_proc_target_runs_no_to_proc() {
    let mrb = open_mrb();
    assert_eq!(
        rejection::<Proc>(&mrb, ":upcase"),
        pair("TypeError", "wrong argument type Symbol (expected Proc)")
    );
}

#[test]
fn a_class_or_module_target_words_the_mismatch_as_mruby_does() {
    let mrb = open_mrb();
    convert::<RClass>(&mrb, "String");
    convert::<RModule>(&mrb, "Kernel");
    convert::<ExceptionClass>(&mrb, "RuntimeError");
    assert_eq!(
        rejection::<RClass>(&mrb, "1"),
        pair("TypeError", "1 is not a class")
    );
    assert_eq!(
        rejection::<RModule>(&mrb, "String"),
        pair("TypeError", "String is not a module")
    );
    assert_eq!(
        rejection::<ExceptionClass>(&mrb, "String"),
        pair("TypeError", "String is not a class inheriting Exception")
    );
}

#[test]
fn a_text_target_reads_a_string_and_requires_utf8() {
    let mrb = open_mrb();
    assert_eq!(convert::<String>(&mrb, "'héllo'"), "héllo");
    assert_eq!(convert::<char>(&mrb, "'é'"), 'é');
    assert_eq!(convert::<PathBuf>(&mrb, "'a/b'"), PathBuf::from("a/b"));
    assert_eq!(
        rejection::<String>(&mrb, "\"\\xff\""),
        pair("ArgumentError", "invalid UTF-8 byte sequence")
    );
    assert_eq!(
        rejection::<char>(&mrb, "'ab'"),
        pair("TypeError", "String cannot be converted to char")
    );
    assert_eq!(
        rejection::<String>(&mrb, ":s"),
        pair("TypeError", "Symbol cannot be converted to String")
    );
    assert_eq!(
        rejection::<PathBuf>(&mrb, "1"),
        pair("TypeError", "Integer cannot be converted to String")
    );
}

#[test]
fn a_c_string_target_reads_any_bytes_but_an_embedded_nul() {
    let mrb = open_mrb();
    assert_eq!(
        convert::<CString>(&mrb, "\"caf\\xE9\"").as_bytes(),
        b"caf\xE9"
    );
    assert_eq!(
        rejection::<CString>(&mrb, "\"a\\0b\""),
        pair("ArgumentError", "string contains null byte")
    );
    assert_eq!(
        rejection::<CString>(&mrb, "1"),
        pair("TypeError", "Integer cannot be converted to String")
    );
}

#[test]
fn a_sequence_target_converts_each_element_of_an_array() {
    let mrb = open_mrb();
    assert_eq!(convert::<Vec<i32>>(&mrb, "[1, 2.5, 3]"), vec![1, 2, 3]);
    assert_eq!(convert::<[String; 2]>(&mrb, "['a', 'b']"), ["a", "b"]);
    assert_eq!(
        convert::<(i32, String)>(&mrb, "[1, 'x']"),
        (1, "x".to_owned())
    );
    let held = convert::<[Value; 2]>(&mrb, "[nil, :s]");
    assert!(held[0].is_nil());
    assert_eq!(
        rejection::<Vec<i32>>(&mrb, "[1, 'x']"),
        pair("TypeError", "String cannot be converted to Integer")
    );
    assert_eq!(
        rejection::<(i32, i32)>(&mrb, "[1]"),
        pair("TypeError", "expected Array of length 2")
    );
    assert_eq!(
        rejection::<[i32; 1]>(&mrb, "[1, 2]"),
        pair("TypeError", "expected Array of length 1")
    );
    assert_eq!(
        rejection::<Vec<i32>>(&mrb, "{}"),
        pair("TypeError", "Hash cannot be converted to Array")
    );
}

#[test]
fn a_sequence_target_holds_symbols_and_immediates_past_the_arena() {
    let mrb = open_mrb();
    let symbols = convert::<Vec<Symbol>>(&mrb, "Array.new(64) { |i| :\"dynamic_#{i}\" }");
    mrb.gc_start();
    assert_eq!(symbols[63].name(&mrb).as_deref().ok(), Some("dynamic_63"));
    assert_eq!(convert::<Vec<beni::Qnil>>(&mrb, "[nil, nil]").len(), 2);
    assert_eq!(convert::<Vec<beni::Qtrue>>(&mrb, "[true]").len(), 1);
    assert_eq!(convert::<Vec<beni::Qfalse>>(&mrb, "[false]").len(), 1);
}

#[test]
fn an_owned_sequence_holds_the_arena_by_one_element_whatever_its_length() {
    let mrb = open_mrb();
    let strings = eval(&mrb, "Array.new(1000) { |i| i.to_s }");
    // SAFETY: `mrb` is alive; the read only loads the arena index.
    let before = unsafe { beni::sys::mrb_gc_arena_save_func(mrb.as_ptr()) };

    let converted = Vec::<String>::try_convert(strings, &mrb).expect("every element is a String");

    // SAFETY: as above.
    let after = unsafe { beni::sys::mrb_gc_arena_save_func(mrb.as_ptr()) };
    assert_eq!(converted.len(), 1000);
    assert_eq!(converted[999], "999");
    assert_eq!(
        after, before,
        "no element stays in the arena once converted"
    );
}

/// An owned target recording the arena index each of its conversions
/// sees, so a test reads how far a conversion has grown the arena while
/// it is still running.
struct ArenaProbe(core::ffi::c_int);

impl TryConvert for ArenaProbe {
    fn try_convert(_val: Value, mrb: &Mrb) -> Result<Self, Error> {
        // SAFETY: `mrb` is alive; the read only loads the arena index.
        Ok(Self(unsafe {
            beni::sys::mrb_gc_arena_save_func(mrb.as_ptr())
        }))
    }
}

// SAFETY: an `ArenaProbe` holds an integer and no `Value`.
unsafe impl TryConvertOwned for ArenaProbe {}

#[test]
fn an_owned_map_holds_the_arena_by_one_pair_whatever_its_size() {
    let mrb = open_mrb();
    let hash = eval(&mrb, "(0...1000).to_h { |i| [i.to_s, i.to_s] }");

    let converted =
        HashMap::<String, ArenaProbe>::try_convert(hash, &mrb).expect("every key is a String");

    let seen = || converted.values().map(|probe| probe.0);
    assert_eq!(converted.len(), 1000);
    assert_eq!(
        seen().min(),
        seen().max(),
        "every pair converts at the same arena index"
    );
}

#[test]
fn a_map_target_converts_each_pair_of_a_hash() {
    let mrb = open_mrb();
    let map = convert::<HashMap<String, i32>>(&mrb, "{'a' => 1, 'b' => 2.9}");
    assert_eq!(
        map,
        HashMap::from([("a".to_owned(), 1), ("b".to_owned(), 2)])
    );
    let ordered = convert::<BTreeMap<i32, bool>>(&mrb, "{2 => nil, 1 => 0}");
    assert_eq!(ordered, BTreeMap::from([(1, true), (2, false)]));
    assert_eq!(
        rejection::<HashMap<String, i32>>(&mrb, "{'a' => 'x'}"),
        pair("TypeError", "String cannot be converted to Integer")
    );
    assert_eq!(
        rejection::<BTreeMap<i32, i32>>(&mrb, "[]"),
        pair("TypeError", "Array cannot be converted to Hash")
    );
}

#[test]
fn the_handles_read_their_elements_into_rust_collections() {
    let mrb = open_mrb();
    let ary = convert::<RArray>(&mrb, "[1, 2]");
    assert_eq!(ary.to_vec::<u8>(&mrb).expect("both fit a u8"), vec![1, 2]);
    assert_eq!(
        ary.to_array::<i64, 2>(&mrb).expect("the length matches"),
        [1, 2]
    );
    assert!(ary.to_array::<i64, 3>(&mrb).is_err());
    let hash = convert::<RHash>(&mrb, "{a: 1}");
    assert_eq!(
        hash.to_btree_map::<String, i32>(&mrb)
            .map_err(|e| e.message(&mrb)),
        Err("Symbol cannot be converted to String".to_owned())
    );
    let hash = convert::<RHash>(&mrb, "{'a' => 1}");
    assert_eq!(
        hash.to_hash_map::<String, i32>(&mrb)
            .expect("the pairs convert"),
        HashMap::from([("a".to_owned(), 1)])
    );
}

#[cfg(feature = "bytes")]
#[test]
fn bytes_convert_to_and_from_a_string() {
    use beni::{IntoValue, TryConvert};

    let mrb = crate::support::open_mrb();
    let raw: &[u8] = b"a\0\xffz";

    let value = beni::TryIntoValue::try_into_value(bytes::Bytes::from_static(raw), &mrb).unwrap();
    assert!(value.is::<beni::RString>(), "Bytes box into a String");
    let back = bytes::Bytes::try_convert(value, &mrb).expect("a String converts to Bytes");
    assert_eq!(&back[..], raw, "every byte survives the round trip");

    let err = bytes::Bytes::try_convert(1i32.into_value(&mrb), &mrb)
        .expect_err("an Integer is no String");
    assert_eq!(err.message(&mrb), "Integer cannot be converted to String");
}
