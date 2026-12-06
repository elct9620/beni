use crate::support::{open_mrb, same_object};
use crate::support::{pending_exception, OwnedBytes};
use beni::prelude::*;
use beni::TryConvert;
use beni::{Ccontext, Error, FromValue, IntoValue, RString, TryIntoValue};

#[test]
fn cat_appends_bytes_in_place() {
    let mrb = open_mrb();

    let s = mrb.str_new(b"foo").unwrap();
    s.cat(&mrb, b"bar")
        .expect("appending to a mutable string succeeds");
    // The same handle now names the grown string — append mutated it
    // in place rather than producing a new object.
    assert_eq!(s.owned_bytes(&mrb), b"foobar".to_vec());

    // Appending empty bytes leaves the receiver unchanged.
    s.cat(&mrb, b"").expect("appending nothing succeeds");
    assert_eq!(s.owned_bytes(&mrb), b"foobar".to_vec());
}

#[test]
fn cat_appends_a_static_literal_in_place() {
    let mrb = open_mrb();

    // A `b"..."` literal is a `&'static [u8]`, so `cat` reaches what
    // C's `mrb_str_cat_lit(mrb, str, lit)` does — the literal-append path.
    let s = mrb.str_new(b"foo").unwrap();
    s.cat(&mrb, b"bar").expect("appending a literal succeeds");
    assert_eq!(s.owned_bytes(&mrb), b"foobar".to_vec());
}

#[test]
fn buf_append_appends_another_string_in_place() {
    let mrb = open_mrb();

    let s = mrb.str_new(b"foo").unwrap();
    let tail = mrb.str_new(b"bar").unwrap();
    s.buf_append(&mrb, tail)
        .expect("appending a string to a mutable string succeeds");
    // The receiver grew in place; the source is untouched.
    assert_eq!(s.owned_bytes(&mrb), b"foobar".to_vec());
    assert_eq!(tail.owned_bytes(&mrb), b"bar".to_vec());

    // Self-append doubles the receiver — the source snapshot is taken
    // before the buffer grows.
    s.buf_append(&mrb, s).expect("self-append succeeds");
    assert_eq!(s.owned_bytes(&mrb), b"foobarfoobar".to_vec());
}

#[test]
fn buf_append_surfaces_frozen_receiver_as_err() {
    let mrb = open_mrb();
    let mut cxt = Ccontext::new(&mrb).expect("allocating the context must succeed");
    cxt.filename(c"frozen_test.rb");

    let frozen = RString::from_value(
        cxt.load_nstring(b"'fixed'.freeze")
            .expect("the test source must compile and run"),
    )
    .expect("a frozen String literal is String-tagged");
    assert!(
        pending_exception(&mrb).is_nil(),
        "freezing the string must not raise: {}",
        pending_exception(&mrb).to_string(&mrb)
    );

    let result = frozen.buf_append(&mrb, mrb.str_new(b"more").unwrap());
    assert!(matches!(result, Err(Error::Exception(_))));
}

#[test]
fn cat_surfaces_frozen_receiver_as_err() {
    let mrb = open_mrb();
    let mut cxt = Ccontext::new(&mrb).expect("allocating the context must succeed");
    cxt.filename(c"frozen_test.rb");

    // A frozen String still carries the String tag, so the downcast
    // holds, but appending to it raises FrozenError — which protect
    // catches into Err rather than long-jumping.
    let frozen = RString::from_value(
        cxt.load_nstring(b"'fixed'.freeze")
            .expect("the test source must compile and run"),
    )
    .expect("a frozen String literal is String-tagged");
    assert!(
        pending_exception(&mrb).is_nil(),
        "freezing the string must not raise: {}",
        pending_exception(&mrb).to_string(&mrb)
    );

    let result = frozen.cat(&mrb, b"more");
    assert!(matches!(result, Err(Error::Exception(_))));
}

#[test]
fn len_and_is_empty_track_the_byte_count() {
    let mrb = open_mrb();

    let empty = mrb.str_new(b"").unwrap();
    assert_eq!(empty.len(), 0);
    assert!(empty.is_empty());

    // The count is bytes, not characters: a 2-byte UTF-8 codepoint
    // contributes its bytes, so "héllo" measures 6, not 5.
    let s = mrb.str_new("héllo".as_bytes()).unwrap();
    assert_eq!(s.len(), 6);
    assert!(!s.is_empty());
}

#[test]
fn dup_copies_into_an_independent_string() {
    let mrb = open_mrb();

    let s = mrb.str_new(b"orig").unwrap();
    let copy = s.dup(&mrb);

    // dup is an independent object: appending to the original leaves
    // the copy untouched.
    s.cat(&mrb, b"+more").expect("append succeeds");
    assert_eq!(copy.owned_bytes(&mrb), b"orig".to_vec());
    assert_eq!(s.owned_bytes(&mrb), b"orig+more".to_vec());
}

#[test]
fn plus_concatenates_into_a_new_string_leaving_operands_unchanged() {
    let mrb = open_mrb();

    let a = mrb.str_new(b"foo").unwrap();
    let b = mrb.str_new(b"bar").unwrap();
    // Capture both operands' bytes before the call to prove
    // non-mutation against the post-call reads.
    let a_before = a.owned_bytes(&mrb);
    let b_before = b.owned_bytes(&mrb);

    let joined = a.plus(&mrb, b).unwrap();

    // The result is the concatenation of both operands.
    assert_eq!(joined.owned_bytes(&mrb), b"foobar".to_vec());

    // Neither operand was mutated — plus builds a new string rather
    // than growing the receiver the way buf_append does.
    assert_eq!(a.owned_bytes(&mrb), a_before);
    assert_eq!(b.owned_bytes(&mrb), b_before);

    // The result is an independent object: growing it in place leaves
    // the receiver untouched.
    joined
        .cat(&mrb, b"!")
        .expect("appending to the result succeeds");
    assert_eq!(joined.owned_bytes(&mrb), b"foobar!".to_vec());
    assert_eq!(a.owned_bytes(&mrb), b"foo".to_vec());
}

#[test]
fn cmp_orders_by_byte_content() {
    use core::cmp::Ordering;

    let mrb = open_mrb();

    let abc = mrb.str_new(b"abc").unwrap();
    let abd = mrb.str_new(b"abd").unwrap();
    let abc2 = mrb.str_new(b"abc").unwrap();

    assert!(abc < abd);
    assert!(abd > abc);
    assert_eq!(Ord::cmp(&abc, &abc2), Ordering::Equal);

    // A prefix orders before the longer string it begins.
    let ab = mrb.str_new(b"ab").unwrap();
    assert!(ab < abc);
}

#[test]
fn eq_tests_byte_equality() {
    let mrb = open_mrb();

    let abc = mrb.str_new(b"abc").unwrap();
    let abc2 = mrb.str_new(b"abc").unwrap();
    let abd = mrb.str_new(b"abd").unwrap();

    // Same bytes in distinct objects are equal.
    assert!(abc == abc2);

    // Differing bytes of equal length are unequal.
    assert!(abc != abd);

    // A prefix is unequal to the longer string it begins — the length
    // check rejects it before the byte compare.
    let ab = mrb.str_new(b"ab").unwrap();
    assert!(ab != abc);
}

#[test]
fn intern_surfaces_bytes_too_long_to_be_a_symbol_as_argument_error() {
    let mrb = open_mrb();
    let argument_error = mrb
        .exc_get(c"ArgumentError")
        .expect("ArgumentError is built in");

    let Err(err) = mrb
        .str_new(&vec![b'a'; u16::MAX as usize])
        .unwrap()
        .intern(&mrb)
    else {
        panic!("interning the string must refuse it");
    };

    assert!(err.is_kind_of(&mrb, argument_error));
}

#[test]
fn intern_names_the_symbol_for_the_receiver_bytes() {
    let mrb = open_mrb();

    // The interned symbol names the string's own bytes.
    let sym = mrb
        .str_new(b"flags")
        .unwrap()
        .intern(&mrb)
        .expect("the name interns");
    assert_eq!(sym.name(&mrb).as_deref().ok(), Some("flags"));

    // It equals interning the same name directly — a wrong tag or
    // boxing in the unchecked wrap would diverge here.
    assert_eq!(sym, mrb.intern(b"flags").expect("the name interns"));
}

#[test]
fn an_owned_byte_read_copies_arbitrary_bytes() {
    let mrb = open_mrb();

    // Binary bytes survive the owned copy — the `Vec<u8>` read does
    // not require valid UTF-8.
    let s = mrb.str_new(&[0xff, 0x00, 0xfe]).unwrap();
    assert_eq!(s.owned_bytes(&mrb), vec![0xff, 0x00, 0xfe]);
}

#[test]
fn concat_coerces_a_non_string_argument_in_place() {
    let mrb = open_mrb();

    // A plain String argument appends like buf_append.
    let s = mrb.str_new(b"foo").unwrap();
    s.concat(&mrb, mrb.str_new(b"bar").unwrap().as_value())
        .expect("appending a string succeeds");
    assert_eq!(s.owned_bytes(&mrb), b"foobar".to_vec());

    // A non-string argument is coerced before appending: an Integer
    // renders to its decimal text.
    s.concat(&mrb, 42i32.into_value(&mrb))
        .expect("appending a coerced integer succeeds");
    assert_eq!(s.owned_bytes(&mrb), b"foobar42".to_vec());
}

#[test]
fn concat_surfaces_frozen_receiver_as_err() {
    let mrb = open_mrb();
    let mut cxt = Ccontext::new(&mrb).expect("allocating the context must succeed");
    cxt.filename(c"frozen_test.rb");

    let frozen = RString::from_value(
        cxt.load_nstring(b"'fixed'.freeze")
            .expect("the test source must compile and run"),
    )
    .expect("a frozen String literal is String-tagged");
    let frozen_error = mrb.exc_get(c"FrozenError").unwrap();
    let Err(err) = frozen.concat(&mrb, mrb.str_new(b"more").unwrap().as_value()) else {
        panic!("a frozen receiver refuses an append");
    };
    assert!(err.is_kind_of(&mrb, frozen_error));
    assert_eq!(frozen.owned_bytes(&mrb), b"fixed".to_vec());
}

#[test]
fn resize_truncates_and_extends_in_place() {
    let mrb = open_mrb();

    // Shrinking drops the tail; the same handle names the result.
    let s = mrb.str_new(b"Hello, world!").unwrap();
    s.resize(&mrb, 5).expect("shrinking succeeds");
    assert_eq!(s.owned_bytes(&mrb), b"Hello".to_vec());

    // Growing keeps the prefix and extends it with zero bytes, past both
    // the embedded buffer and a heap one.
    s.resize(&mrb, 8).expect("growing succeeds");
    assert_eq!(s.owned_bytes(&mrb), b"Hello\0\0\0".to_vec());
    s.resize(&mrb, 4096).expect("growing succeeds");
    let bytes = s.owned_bytes(&mrb);
    assert_eq!(&bytes[..5], b"Hello");
    assert!(bytes[5..].iter().all(|&b| b == 0));
}

#[test]
fn resize_surfaces_frozen_receiver_as_err() {
    let mrb = open_mrb();
    let mut cxt = Ccontext::new(&mrb).expect("allocating the context must succeed");
    cxt.filename(c"frozen_test.rb");

    let frozen = RString::from_value(
        cxt.load_nstring(b"'fixed'.freeze")
            .expect("the test source must compile and run"),
    )
    .expect("a frozen String literal is String-tagged");
    assert!(matches!(frozen.resize(&mrb, 2), Err(Error::Exception(_))));
}

#[test]
fn resize_past_the_integer_range_surfaces_mrubys_argument_error() {
    let mrb = open_mrb();
    let s = mrb.str_new(b"abc").unwrap();

    let Err(err) = s.resize(&mrb, usize::MAX) else {
        panic!("no string holds usize::MAX bytes");
    };

    assert!(err.is_kind_of(
        &mrb,
        mrb.exception_arg_error().expect("ArgumentError is bound")
    ));
    assert_eq!(err.message(&mrb), "negative (or overflowed) string size");
}

#[test]
fn to_c_string_yields_a_nul_terminated_view() {
    let mrb = open_mrb();

    let s = mrb.str_new(b"hello").unwrap();
    let cstr = s
        .to_c_string(&mrb)
        .expect("a NUL-free string yields a CString");
    assert_eq!(cstr.to_bytes(), b"hello");
    // The view carries the terminating NUL the C boundary expects.
    assert_eq!(cstr.to_bytes_with_nul(), b"hello\0");

    // A string aliasing static bytes reads its own bytes alone.
    let aliased = mrb.str_new_static(b"static");
    assert_eq!(aliased.to_c_string(&mrb).unwrap().to_bytes(), b"static");
}

#[test]
fn a_c_string_converts_into_a_string_of_its_bytes_before_the_nul() {
    let mrb = open_mrb();

    let s = RString::from_value(c"from cstr".try_into_value(&mrb).unwrap())
        .expect("a C string boxes as a String");
    assert_eq!(s.owned_bytes(&mrb), b"from cstr".to_vec());
}

#[test]
fn to_c_string_surfaces_an_embedded_nul_as_err() {
    let mrb = open_mrb();

    // A C string cannot carry an embedded NUL, so the read yields the
    // ArgumentError mruby raises for it.
    let s = mrb.str_new(b"a\0b").unwrap();
    let Err(err) = s.to_c_string(&mrb) else {
        panic!("an embedded NUL yields no CString");
    };
    assert!(err.is_kind_of(&mrb, mrb.exception_arg_error().unwrap()));
    assert_eq!(err.message(&mrb), "string contains null byte");
    // The refused string keeps its bytes.
    assert_eq!(s.owned_bytes(&mrb), b"a\0b".to_vec());
}

#[test]
fn substr_reads_a_range_and_clamps_out_of_range() {
    let mrb = open_mrb();

    let s = mrb.str_new(b"Hello, world!").unwrap();

    // An in-range slice yields the substring.
    let he = s.substr(&mrb, 0, 2).expect("an in-range slice is Some");
    assert_eq!(he.owned_bytes(&mrb), b"He".to_vec());

    // A negative beg counts from the end.
    let bang = s.substr(&mrb, -1, 1).expect("a tail slice is Some");
    assert_eq!(bang.owned_bytes(&mrb), b"!".to_vec());

    // An over-long len clamps to the string's end.
    let tail = s.substr(&mrb, 7, 100).expect("an over-long len clamps");
    assert_eq!(tail.owned_bytes(&mrb), b"world!".to_vec());

    // A len beyond every configured width clamps the same way instead
    // of wrapping to a negative length mruby answers with nil.
    let rest = s
        .substr(&mrb, 7, usize::MAX)
        .expect("an out-of-width len clamps");
    assert_eq!(rest.owned_bytes(&mrb), b"world!".to_vec());

    // A beg past the end yields None, the way mruby returns nil.
    assert!(s.substr(&mrb, 100, 1).is_none());
}

#[test]
#[cfg(all(target_pointer_width = "64", not(mrb_int64)))]
fn cat_refuses_a_length_past_mrubys_integer() {
    // Only a 32-bit `mrb_int` on a 64-bit target leaves room for a slice
    // its integer cannot hold. The zeroed pages stay untouched, so the
    // allocation costs address space rather than memory.
    let mrb = open_mrb();
    let argument_error = mrb
        .exc_get(c"ArgumentError")
        .expect("a core exception class");
    let frozen_error = mrb.exc_get(c"FrozenError").expect("a core exception class");
    let huge = vec![0u8; i32::MAX as usize + 1];

    let s = mrb.str_new(b"x").unwrap();
    let err = s.cat(&mrb, &huge).expect_err("the length does not fit");
    assert!(
        err.is_kind_of(&mrb, argument_error),
        "got {}",
        err.message(&mrb)
    );
    assert_eq!(err.message(&mrb), "string size too big");
    assert_eq!(s.owned_bytes(&mrb), b"x".to_vec());

    // mruby 4.0 refuses a frozen receiver before it reads the length;
    // 4.1 refuses the length first.
    s.freeze(&mrb);
    let err = s.cat(&mrb, &huge).expect_err("the append is refused");
    let expected = if cfg!(mruby_lt_4_1) {
        frozen_error
    } else {
        argument_error
    };
    assert!(err.is_kind_of(&mrb, expected), "got {}", err.message(&mrb));
}

#[test]
#[cfg(all(target_pointer_width = "64", not(mrb_int64)))]
fn plus_refuses_a_sum_past_mrubys_integer() {
    // Two strings just over half a 32-bit `mrb_int` sum past it. An
    // archive whose string length limit refuses the operands never
    // reaches the sum.
    let mrb = open_mrb();
    let half = vec![0u8; (i32::MAX as usize).div_ceil(2) + 1];
    let Ok(s) = mrb.str_new(&half) else {
        return;
    };
    let Err(err) = s.plus(&mrb, s) else {
        panic!("the sum does not fit");
    };
    assert!(
        err.is_kind_of(
            &mrb,
            mrb.exc_get(c"ArgumentError")
                .expect("a core exception class")
        ),
        "got {}",
        err.message(&mrb)
    );
    assert_eq!(err.message(&mrb), "negative (or overflowed) string size");
}

#[test]
#[cfg(all(target_pointer_width = "64", not(mrb_int64)))]
fn substr_saturates_an_out_of_width_beg_rather_than_wrapping() {
    // An out-of-width beg is only representable when `isize` is wider
    // than `mrb_int`, i.e. a 32-bit `mrb_int` on a 64-bit target. Under
    // a 64-bit `mrb_int` the saturation premise is vacuous and the case
    // is left out rather than asserted on a width it cannot reach.

    let mrb = open_mrb();

    let s = mrb.str_new(b"Hello").unwrap();

    // 0x1_0000_0002 is out of an MRB_INT32 archive's `mrb_int` range; a
    // truncating `as` cast would wrap it to the in-range beg 2 and slice
    // "llo". Saturating to the upper bound keeps it "past the end", so
    // the read is None — the same as any genuinely out-of-range beg.
    assert!(s.substr(&mrb, 0x1_0000_0002, 1).is_none());

    // The negative counterpart: a truncating cast would wrap
    // -0x1_0000_0002 to the in-range beg -2 and slice "lo" off the
    // tail. Saturating to the lower bound keeps it before the
    // beginning, so the read is None.
    assert!(s.substr(&mrb, -0x1_0000_0002, 2).is_none());
}

#[test]
fn index_finds_the_first_match_at_or_after_the_offset() {
    let mrb = open_mrb();

    let s = mrb.str_new(b"hello, hello").unwrap();

    // A present substring returns the byte index of its first match.
    assert_eq!(s.index(&mrb, b"llo", 0), Some(2));

    // An absent substring returns None.
    assert!(s.index(&mrb, b"xyz", 0).is_none());

    // The offset is respected: a match before it is skipped, and the
    // next match's index is reported.
    assert_eq!(s.index(&mrb, b"llo", 3), Some(9));

    // A negative offset counts from the end.
    assert_eq!(s.index(&mrb, b"hello", -5), Some(7));

    // An empty needle is found at the offset itself.
    assert_eq!(s.index(&mrb, b"", 4), Some(4));

    // An offset past the end finds nothing.
    assert!(s.index(&mrb, b"hello", 100).is_none());
}

#[test]
#[cfg(all(target_pointer_width = "64", not(mrb_int64)))]
fn index_saturates_an_out_of_width_offset_rather_than_wrapping() {
    // An out-of-width offset is only representable when `isize` is
    // wider than `mrb_int`, i.e. a 32-bit `mrb_int` on a 64-bit target.
    // Under a 64-bit `mrb_int` the saturation premise is vacuous and the
    // case is left out rather than asserted on a width it cannot reach.

    let mrb = open_mrb();

    let s = mrb.str_new(b"hello, hello").unwrap();

    // 0x1_0000_0003 is out of an MRB_INT32 archive's `mrb_int` range; a
    // truncating `as` cast would wrap it to the in-range offset 3 and
    // report the second "hello" at byte 7. Saturating to the upper bound
    // keeps it "past the end", so nothing is found — the same as any
    // genuinely out-of-range offset.
    assert!(s.index(&mrb, b"hello", 0x1_0000_0003).is_none());

    // The negative counterpart: a truncating cast would wrap
    // -0x1_0000_0003 to the in-range offset -3 and find the tail
    // "llo"'s match. Saturating to the lower bound keeps it before
    // the beginning, so nothing is found.
    assert!(s.index(&mrb, b"llo", -0x1_0000_0003).is_none());
}

#[test]
fn to_integer_parses_in_the_requested_base() {
    let mrb = open_mrb();

    // A clean decimal string parses to its value.
    assert_eq!(
        mrb.str_new(b"12345")
            .unwrap()
            .to_integer(&mrb, 10, true)
            .expect("a decimal string parses")
            .to_i64(&mrb)
            .ok(),
        Some(12345)
    );

    // The same digits read in base 16 take their hexadecimal value.
    assert_eq!(
        mrb.str_new(b"ff")
            .unwrap()
            .to_integer(&mrb, 16, true)
            .expect("a hex string parses")
            .to_i64(&mrb)
            .ok(),
        Some(255)
    );

    // Base 0 auto-detects a leading prefix.
    assert_eq!(
        mrb.str_new(b"0b101")
            .unwrap()
            .to_integer(&mrb, 0, true)
            .expect("a prefixed string auto-detects its base")
            .to_i64(&mrb)
            .ok(),
        Some(5)
    );
}

#[test]
fn to_integer_surfaces_invalid_input_as_err() {
    let mrb = open_mrb();

    // Trailing junk is rejected by the strict parse — unlike Ruby's
    // lenient String#to_i, which would stop at the first bad character.
    assert!(matches!(
        mrb.str_new(b"99 red balloons")
            .unwrap()
            .to_integer(&mrb, 10, true),
        Err(Error::Exception(_))
    ));

    // Bytes with no valid integer at all raise too.
    assert!(matches!(
        mrb.str_new(b"hello").unwrap().to_integer(&mrb, 10, true),
        Err(Error::Exception(_))
    ));
}

#[cfg(not(mrb_bigint))]
#[test]
fn an_integer_parse_past_the_configured_width_surfaces_a_range_error() {
    let mrb = open_mrb();
    let past = mrb.str_new(b"99999999999999999999").unwrap();

    for parsed in [
        past.to_integer(&mrb, 10, true),
        past.to_integer(&mrb, 10, false),
    ] {
        match parsed {
            Ok(_) => panic!("an integer past the configured width must not parse"),
            Err(Error::Exception(exc)) => assert_eq!(exc.classname(&mrb), "RangeError"),
            Err(other) => panic!("a parse must surface an exception, got {other:?}"),
        }
    }
}

#[cfg(mrb_bigint)]
#[test]
fn a_lenient_parse_past_the_configured_width_answers_an_arbitrary_width_integer() {
    let mrb = open_mrb();

    let parsed = mrb
        .str_new(b"99999999999999999999")
        .unwrap()
        .to_integer(&mrb, 10, false)
        .expect("a bigint archive parses past the configured width");

    assert!(beni::Fixnum::from_value(parsed.as_value()).is_none());
    assert_eq!(parsed.to_u128(&mrb).ok(), Some(99_999_999_999_999_999_999));
}

#[cfg(any(mrb_int64, mrb_bigint))]
#[test]
fn a_lenient_integer_parse_reads_every_i64() {
    let mrb = open_mrb();
    let parse = |bytes: &[u8]| {
        mrb.str_new(bytes)
            .unwrap()
            .to_integer(&mrb, 10, false)
            .and_then(|n| n.to_i64(&mrb))
            .unwrap_or_else(|err| panic!("must parse: {}", err.message(&mrb)))
    };

    assert_eq!(parse(b"-9223372036854775808"), i64::MIN);
    assert_eq!(parse(b"9223372036854775807"), i64::MAX);
    assert_eq!(parse(b"3000000000"), 3_000_000_000);
}

#[test]
fn to_integer_aliases_a_negative_base_to_its_radix_without_raising() {
    let mrb = open_mrb();

    // A negative base is not an illegal radix: -16 aliases radix 16 with
    // prefix detection disabled, so the bytes parse in base 16 instead of
    // raising ArgumentError.
    assert_eq!(
        mrb.str_new(b"ff")
            .unwrap()
            .to_integer(&mrb, -16, true)
            .expect("a negative base aliases its radix")
            .to_i64(&mrb)
            .ok(),
        Some(255)
    );
}

#[test]
fn a_lenient_integer_parse_reads_malformed_content_without_raising() {
    let mrb = open_mrb();

    // A clean decimal string parses to its value.
    assert_eq!(
        mrb.str_new(b"12345")
            .unwrap()
            .to_integer(&mrb, 10, false)
            .expect("a decimal string parses")
            .to_i64(&mrb)
            .ok(),
        Some(12345)
    );

    // Trailing junk is ignored — unlike strict to_integer, the lenient parse
    // consumes the leading integer and stops, the way Ruby's String#to_i
    // does.
    assert_eq!(
        mrb.str_new(b"12abc")
            .unwrap()
            .to_integer(&mrb, 10, false)
            .expect("a malformed-prefix string reads its leading integer")
            .to_i64(&mrb)
            .ok(),
        Some(12)
    );

    // Bytes with no integer at the start yield 0 rather than an Err.
    assert_eq!(
        mrb.str_new(b"hello")
            .unwrap()
            .to_integer(&mrb, 10, false)
            .expect("non-numeric bytes read 0")
            .to_i64(&mrb)
            .ok(),
        Some(0)
    );

    // A non-decimal base parses in that radix.
    assert_eq!(
        mrb.str_new(b"ff")
            .unwrap()
            .to_integer(&mrb, 16, false)
            .expect("a hex string parses")
            .to_i64(&mrb)
            .ok(),
        Some(255)
    );
}

#[test]
fn a_lenient_integer_parse_surfaces_an_illegal_radix_as_err() {
    let mrb = open_mrb();

    // A radix outside the 2-through-36 / 0-prefix domain is the one input
    // the lenient parse cannot interpret, so it raises ArgumentError even
    // with strict checking off — protect catches it into Err.
    assert!(matches!(
        mrb.str_new(b"10").unwrap().to_integer(&mrb, 99, false),
        Err(Error::Exception(_))
    ));
}

#[test]
fn to_integer_surfaces_a_negative_base_past_any_radix_as_err() {
    let mrb = open_mrb();

    // A negative base names the radix it negates, so one past -36 is as
    // illegal as a positive one past 36, down to the most negative base.
    for base in [-37, i32::MIN] {
        let Err(err) = mrb.str_new(b"10").unwrap().to_integer(&mrb, base, false) else {
            panic!("base {base} names no radix");
        };
        assert!(
            err.is_kind_of(&mrb, mrb.exc_get(c"ArgumentError").unwrap()),
            "base {base} raises ArgumentError"
        );
    }
}

#[test]
fn to_dbl_parses_a_float_string() {
    let mrb = open_mrb();

    // A clean float string parses to its value.
    assert_eq!(
        mrb.str_new(b"2.5")
            .unwrap()
            .to_dbl(&mrb, true)
            .expect("a float string parses"),
        2.5
    );

    // Scientific notation parses too.
    assert_eq!(
        mrb.str_new(b"123.45e1")
            .unwrap()
            .to_dbl(&mrb, true)
            .expect("a scientific-notation string parses"),
        1234.5
    );
}

#[test]
fn to_dbl_surfaces_invalid_input_as_err() {
    let mrb = open_mrb();

    // Trailing junk is rejected by the strict parse — unlike Ruby's
    // lenient String#to_f, which would ignore the trailing characters.
    assert!(matches!(
        mrb.str_new(b"45.67 degrees").unwrap().to_dbl(&mrb, true),
        Err(Error::Exception(_))
    ));

    // Bytes with no valid float at all raise too.
    assert!(matches!(
        mrb.str_new(b"thx1138").unwrap().to_dbl(&mrb, true),
        Err(Error::Exception(_))
    ));
}

#[test]
fn a_lenient_float_parse_reads_the_leading_float_without_raising() {
    let mrb = open_mrb();

    // Ruby's String#to_f reading: trailing characters are ignored, and
    // bytes no float begins read as zero.
    assert_eq!(
        mrb.str_new(b"45.5 degrees")
            .unwrap()
            .to_dbl(&mrb, false)
            .expect("a lenient parse never raises"),
        45.5
    );
    assert_eq!(
        mrb.str_new(b"thx1138")
            .unwrap()
            .to_dbl(&mrb, false)
            .expect("a lenient parse never raises"),
        0.0
    );
}

#[cfg(feature = "bytes")]
#[test]
fn to_bytes_reads_every_byte_as_bytes() {
    let mrb = open_mrb();
    let raw: &[u8] = b"a\0\xffz";
    let s = mrb.str_new(raw).unwrap();

    let bytes: bytes::Bytes = s.to_bytes();

    assert_eq!(&bytes[..], raw);
}

#[test]
fn a_frozen_copy_of_an_unfrozen_string_leaves_the_original_mutable() {
    let mrb = open_mrb();
    let original = mrb.str_new(b"example").unwrap();

    let frozen = RString::new_frozen(&mrb, original);
    original
        .cat(&mrb, b"!")
        .expect("the original stays unfrozen");

    assert!(frozen.check_frozen(&mrb).is_err(), "the copy is frozen");
    assert!(!same_object(&mrb, frozen, original));
    assert_eq!(frozen.owned_bytes(&mrb), b"example");
    assert_eq!(original.owned_bytes(&mrb), b"example!");
}

#[test]
fn a_frozen_copy_of_a_frozen_string_is_that_string() {
    let mrb = open_mrb();
    let original = mrb.str_new(b"example").unwrap();
    original.freeze(&mrb);

    let frozen = RString::new_frozen(&mrb, original);

    assert!(same_object(&mrb, frozen, original));
}

#[test]
fn a_string_allocated_without_content_reads_as_no_bytes() {
    let mrb = open_mrb();
    let bare = mrb
        .eval::<beni::Value>("String.allocate")
        .expect("allocating a String runs");

    let s = RString::from_value(bare).expect("an allocated String downcasts");
    assert_eq!(unsafe { s.as_slice(&mrb) }, b"");
    assert_eq!(String::try_convert(bare, &mrb).ok().as_deref(), Some(""));
}

#[test]
fn appending_nothing_to_a_frozen_string_answers_as_the_release_does() {
    let mrb = open_mrb();
    let frozen = mrb.str_new(b"fixed").expect("a short string builds");
    frozen.freeze(&mrb);
    let frozen_error = mrb.exc_get(c"FrozenError").expect("a core exception class");
    let empty = mrb.str_new(b"").expect("an empty string builds");

    // mruby 4.0's `mrb_str_cat` returns before its frozen check when there
    // is nothing to append; 4.1 checks first.
    for appended in [
        frozen.cat(&mrb, b""),
        frozen.buf_append(&mrb, empty),
        frozen.concat(&mrb, empty.as_value()),
        frozen.concat(&mrb, beni::value::qnil().as_value()),
    ] {
        if cfg!(mruby_lt_4_1) {
            appended.expect("mruby 4.0 lets an empty append through");
        } else {
            let err = appended.expect_err("mruby 4.1 refuses a frozen receiver");
            assert!(
                err.is_kind_of(&mrb, frozen_error),
                "got {}",
                err.message(&mrb)
            );
        }
    }
    assert_eq!(frozen.owned_bytes(&mrb), b"fixed".to_vec());
}
