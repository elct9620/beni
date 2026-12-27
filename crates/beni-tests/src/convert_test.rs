use crate::support::{open_mrb, pending_exception, same_object, Is, OwnedBytes};
use beni::prelude::*;
use beni::{
    ExceptionClass, FromValue, IntoValue, RArray, RClass, RHash, RModule, RObject, RString,
    TryConvert, TryIntoValue, Value,
};

// Boxes through mruby's generic `mrb_int_value` / `mrb_float_value`
// constructors and unboxes through the macro-expanding C helpers —
// the full ABI-alignment path. A bindgen/archive layout mismatch
// (wrong defines fed to the static wrapper compile) corrupts these
// roundtrips before anything else.
#[test]
fn scalars_roundtrip_through_a_live_vm() {
    let mrb = open_mrb();

    let int_val = 42i32.into_value(&mrb);
    assert_eq!(i32::try_convert(int_val, &mrb).ok(), Some(42));

    let float_val = 1.5f32.into_value(&mrb);
    assert_eq!(f64::try_convert(float_val, &mrb).ok(), Some(1.5));

    // Each converts to the other's type by mruby's numeric conversion,
    // which reads the payload by its own tag.
    assert_eq!(i32::try_convert(float_val, &mrb).ok(), Some(1));
    assert_eq!(f64::try_convert(int_val, &mrb).ok(), Some(42.0));
}

#[test]
fn bool_round_trips_and_converts_totally() {
    let mrb = open_mrb();

    // The two canonical booleans round-trip through IntoValue.
    assert_eq!(
        bool::try_convert(true.into_value(&mrb), &mrb).ok(),
        Some(true)
    );
    assert_eq!(
        bool::try_convert(false.into_value(&mrb), &mrb).ok(),
        Some(false)
    );
    // The conversion is total — it never returns None — and reads a
    // non-boolean through Ruby truthiness (`nil` is falsy). The full
    // truthiness boundary lives with `Value::to_bool` in value.rs.
    assert_eq!(
        bool::try_convert(beni::value::qnil().as_value(), &mrb).ok(),
        Some(false)
    );
}

#[test]
fn unit_converts_into_nil() {
    let mrb = open_mrb();

    assert!(().into_value(&mrb).is_nil());
}

#[test]
fn string_converts_utf8_and_rejects_otherwise() {
    let mrb = open_mrb();

    // A UTF-8 string value converts to an owned Rust String,
    // multi-byte characters included.
    let s = mrb.str_new("héllo".as_bytes()).unwrap().as_value();
    assert_eq!(String::try_convert(s, &mrb).ok(), Some("héllo".to_string()));

    // A non-string tag rejects.
    assert_eq!(String::try_convert(42i32.into_value(&mrb), &mrb).ok(), None);

    // A String-tagged value whose bytes are not valid UTF-8 rejects
    // — it cannot become a Rust String, whose invariant is UTF-8.
    let invalid = mrb.str_new(&[0xff, 0xfe]).unwrap().as_value();
    assert_eq!(String::try_convert(invalid, &mrb).ok(), None);
}

#[test]
fn rstring_downcasts_by_tag() {
    let mrb = open_mrb();

    // A String-tagged value downcasts to the typed handle; a
    // non-string tag rejects instead of wrapping a value the
    // `mrb_str_*` calls would misread.
    let s = mrb.str_new(b"hi").unwrap().as_value();
    assert_eq!(
        RString::from_value(s).map(|r| r.owned_bytes(&mrb)),
        Some(b"hi".to_vec())
    );
    assert!(RString::from_value(42i32.into_value(&mrb)).is_none());
}

#[test]
fn container_downcasts_discriminate_by_tag() {
    let mrb = open_mrb();

    let ary = mrb.ary_new().as_value();
    let hash = mrb.hash_new().as_value();

    assert!(RArray::from_value(ary).is_some());
    assert!(RHash::from_value(hash).is_some());

    // The wrong container tag — and a non-container tag — both
    // reject instead of wrapping a value the `mrb_ary_*` /
    // `mrb_hash_*` calls would misread.
    assert!(RArray::from_value(hash).is_none());
    assert!(RHash::from_value(ary).is_none());
    assert!(RArray::from_value(42i32.into_value(&mrb)).is_none());
    assert!(RHash::from_value(42i32.into_value(&mrb)).is_none());
}

#[test]
fn container_downcast_includes_subclass_instances() {
    let mrb = open_mrb();
    let mut cxt = beni::Ccontext::new(&mrb).expect("allocating the compiler context must succeed");
    cxt.filename(c"convert_test.rb");

    let sub = cxt
        .load_nstring::<beni::Value>(b"class MyAry < Array; end; MyAry.new")
        .expect("the test source must compile and run");
    assert!(
        pending_exception(&mrb).is_nil(),
        "defining the Array subclass must not raise: {}",
        pending_exception(&mrb).to_string(&mrb)
    );

    // The tag, not the classname, decides: the instance reports
    // its subclass name yet converts and operates as an Array.
    assert_eq!(sub.classname(&mrb), "MyAry");
    let ary = RArray::from_value(sub).expect("subclass instance carries MRB_TT_ARRAY");
    ary.push(&mrb, mrb.str_new(b"x").unwrap().as_value())
        .expect("push to a fresh array succeeds");
    assert_eq!(
        ary.entry::<Value>(&mrb, 0)
            .expect("the element reads")
            .to_string(&mrb),
        "x"
    );
}

#[test]
fn class_family_downcasts_accept_exactly_their_own_tags() {
    let mrb = open_mrb();
    let mut cxt = beni::Ccontext::new(&mrb).expect("allocating the compiler context must succeed");
    cxt.filename(c"convert_test.rb");

    // (source, converts into a class handle, converts into a module handle)
    for (source, class, module) in [
        (&b"String"[..], true, false),
        (b"'beni'.singleton_class", true, false),
        (b"Kernel", false, true),
        (b"'beni'", false, false),
        (b"42", false, false),
        (b"nil", false, false),
    ] {
        let value = cxt
            .load_nstring(source)
            .expect("the test source must compile and run");
        assert!(
            pending_exception(&mrb).is_nil(),
            "evaluating the source must not raise: {}",
            pending_exception(&mrb).to_string(&mrb)
        );

        let label = String::from_utf8_lossy(source);
        assert_eq!(RClass::from_value(value).is_some(), class, "{label}");
        assert_eq!(RModule::from_value(value).is_some(), module, "{label}");
    }
}

#[test]
fn every_class_family_handle_round_trips_through_its_value() {
    let mrb = open_mrb();

    let class = mrb.class_get(c"String").expect("String is a core class");
    let object = mrb
        .class_object()
        .new_instance(&mrb, ())
        .expect("Object.new constructs without raising");
    let singleton = RObject::from_value(object)
        .expect("Object.new returns a plain object")
        .singleton_class(&mrb)
        .expect("an ordinary object has a singleton class");
    let module = mrb.module_get(c"Kernel").expect("Kernel is a core module");

    for handle in [class, singleton] {
        let back = RClass::from_value(handle.into_value(&mrb))
            .expect("a class handle's value converts back");
        assert!(same_object(&mrb, back, handle));
    }
    let back = RModule::from_value(module.into_value(&mrb))
        .expect("a module handle's value converts back");
    assert!(same_object(&mrb, back, module));

    // A module is never a class, nor a class a module.
    assert!(RClass::from_value(module.into_value(&mrb)).is_none());
    assert!(RModule::from_value(class.into_value(&mrb)).is_none());
}

#[test]
fn exception_class_downcast_accepts_exactly_exception_classes() {
    let mrb = open_mrb();
    let mut cxt = beni::Ccontext::new(&mrb).expect("allocating the compiler context must succeed");
    cxt.filename(c"exception_class_test.rb");

    for (source, is_exception_class) in [
        (&b"Exception"[..], true),
        (b"RuntimeError", true),
        (
            b"class BeniOwnError < RuntimeError; end; BeniOwnError",
            true,
        ),
        (b"Object", false),
        (b"Kernel", false),
        (b"RuntimeError.new('x').singleton_class", false),
        (b"RuntimeError.new('x')", false),
        (b"42", false),
    ] {
        let value = cxt
            .load_nstring(source)
            .expect("the test source must compile and run");
        assert!(
            pending_exception(&mrb).is_nil(),
            "evaluating the source must not raise: {}",
            pending_exception(&mrb).to_string(&mrb)
        );
        assert_eq!(
            ExceptionClass::from_value(value).is_some(),
            is_exception_class,
            "{}",
            String::from_utf8_lossy(source)
        );
    }
}

#[test]
fn exception_class_round_trips_and_names_the_same_class() {
    let mrb = open_mrb();
    let runtime_error = mrb
        .exc_get(c"RuntimeError")
        .expect("RuntimeError is a core exception class");

    let back = ExceptionClass::from_value(runtime_error.into_value(&mrb))
        .expect("an exception class handle's value converts back");
    assert!(same_object(&mrb, back, runtime_error));
    assert!(same_object(&mrb, runtime_error.as_r_class(), runtime_error));
}

#[test]
fn value_converts_as_itself() {
    let mrb = open_mrb();

    for value in [
        beni::value::qnil().as_value(),
        7i32.into_value(&mrb),
        mrb.str_new(b"s").unwrap().as_value(),
    ] {
        let got = Value::from_value(value).expect("a value never rejects");
        assert!(got.is_equal(&mrb, value), "the same object comes back");
    }
}

#[test]
fn i64_holds_every_integer_the_configured_width_carries() {
    let mrb = open_mrb();
    let widest = beni::sys::mrb_int::MAX.into_value(&mrb);

    assert_eq!(
        i64::try_convert(widest, &mrb).ok().map(|n| n.to_string()),
        Some(beni::sys::mrb_int::MAX.to_string())
    );
    assert_eq!(
        i64::try_convert((-3i32).into_value(&mrb), &mrb).ok(),
        Some(-3)
    );
    assert_eq!(
        i64::try_convert(beni::value::qnil().as_value(), &mrb).ok(),
        None
    );
}

#[test]
fn integers_every_width_holds_round_trip_at_their_bounds() {
    let mrb = open_mrb();

    assert_eq!(
        i8::try_convert(i8::MIN.into_value(&mrb), &mrb).ok(),
        Some(i8::MIN)
    );
    assert_eq!(
        i16::try_convert(i16::MIN.into_value(&mrb), &mrb).ok(),
        Some(i16::MIN)
    );
    assert_eq!(
        i32::try_convert(i32::MIN.into_value(&mrb), &mrb).ok(),
        Some(i32::MIN)
    );
    assert_eq!(
        u8::try_convert(u8::MAX.into_value(&mrb), &mrb).ok(),
        Some(u8::MAX)
    );
    assert_eq!(
        u16::try_convert(u16::MAX.into_value(&mrb), &mrb).ok(),
        Some(u16::MAX)
    );
}

#[test]
fn an_integer_target_takes_only_what_its_own_range_holds() {
    let mrb = open_mrb();
    let int = |n: i32| n.into_value(&mrb);

    assert_eq!(u8::try_convert(int(256), &mrb).ok(), None);
    assert_eq!(i8::try_convert(int(-129), &mrb).ok(), None);
    assert_eq!(u16::try_convert(int(65_536), &mrb).ok(), None);
    assert_eq!(i16::try_convert(int(-32_769), &mrb).ok(), None);
    assert_eq!(
        u32::try_convert(int(i32::MAX), &mrb).ok(),
        Some(i32::MAX as u32)
    );
    assert_eq!(isize::try_convert(int(-1), &mrb).ok(), Some(-1));
}

#[test]
fn an_unsigned_target_rejects_every_negative_integer() {
    let mrb = open_mrb();
    let negative = (-1i32).into_value(&mrb);

    assert_eq!(u8::try_convert(negative, &mrb).ok(), None);
    assert_eq!(u16::try_convert(negative, &mrb).ok(), None);
    assert_eq!(u32::try_convert(negative, &mrb).ok(), None);
    assert_eq!(u64::try_convert(negative, &mrb).ok(), None);
    assert_eq!(usize::try_convert(negative, &mrb).ok(), None);
}

#[test]
fn the_widest_integer_reaches_every_target_wide_enough_for_it() {
    let mrb = open_mrb();
    let widest = beni::sys::mrb_int::MAX.into_value(&mrb);
    let expected = Some(beni::sys::mrb_int::MAX.to_string());

    assert_eq!(
        u64::try_convert(widest, &mrb).ok().map(|n| n.to_string()),
        expected
    );
    assert_eq!(
        isize::try_convert(widest, &mrb).ok().map(|n| n.to_string()),
        expected
    );
    assert_eq!(
        usize::try_convert(widest, &mrb).ok().map(|n| n.to_string()),
        expected
    );
}

#[test]
fn an_integer_target_rejects_a_value_that_is_not_numeric() {
    let mrb = open_mrb();

    assert_eq!(
        isize::try_convert(beni::value::qnil().as_value(), &mrb).ok(),
        None
    );
    assert_eq!(
        usize::try_convert(mrb.str_new(b"1").unwrap().as_value(), &mrb).ok(),
        None
    );
}

#[test]
fn option_reads_nil_as_none_and_defers_the_rest_to_its_inner_type() {
    let mrb = open_mrb();

    assert!(matches!(
        Option::<RString>::try_convert(beni::value::qnil().as_value(), &mrb).ok(),
        Some(None)
    ));
    assert!(matches!(
        Option::<RString>::try_convert(mrb.str_new(b"s").unwrap().as_value(), &mrb).ok(),
        Some(Some(_))
    ));
    assert!(
        Option::<RString>::try_convert(1i32.into_value(&mrb), &mrb)
            .ok()
            .is_none(),
        "what the inner type rejects stays rejected"
    );
    assert_eq!(
        Option::<bool>::try_convert(false.into_value(&mrb), &mrb).ok(),
        Some(Some(false)),
        "only nil reads as absent, not every falsy value"
    );
}

#[test]
fn an_f32_converts_under_every_configured_float_width() {
    let mrb = open_mrb();

    // `f32` is the float every configured width holds, so it boxes
    // under both; the value reads back through `f64`, which holds
    // every width in the other direction.
    let boxed = 1.5f32.into_value(&mrb);
    assert!(boxed.is::<beni::Float>());
    assert_eq!(f64::try_convert(boxed, &mrb).ok(), Some(1.5));
}

#[test]
fn a_class_handle_reads_out_as_its_value_and_converts_back_through_the_downcast() {
    let mrb = open_mrb();
    let object = mrb.class_object();

    // The raw form of a class handle is its class value, and that value
    // is the way back in: read out as a value, downcast to the handle.
    let raw = beni::sys::AsRawValue::as_raw(object);
    // SAFETY: `raw` came from a class `mrb` holds.
    let value = unsafe { <Value as beni::sys::FromRawValue>::from_raw(raw) };
    let back = RClass::from_value(value).expect("a class value downcasts to its class");

    assert!(same_object(&mrb, back, object));
    assert!(value.is_equal(&mrb, object.as_value()));
}

#[test]
fn text_paths_and_options_convert_into_their_ruby_values() {
    let mrb = open_mrb();

    let text = |v: Value| String::try_convert(v, &mrb).expect("a String");
    assert_eq!(text("héllo".try_into_value(&mrb).unwrap()), "héllo");
    assert_eq!(
        text(String::from("owned").try_into_value(&mrb).unwrap()),
        "owned"
    );
    assert_eq!(text('é'.try_into_value(&mrb).unwrap()), "é");
    assert_eq!(
        text(std::ffi::CString::from(c"c").try_into_value(&mrb).unwrap()),
        "c"
    );
    assert_eq!(
        text(
            std::path::PathBuf::from("a/b")
                .try_into_value(&mrb)
                .unwrap()
        ),
        "a/b"
    );
    assert!(None::<i32>.try_into_value(&mrb).unwrap().is_nil());
    assert_eq!(
        i32::try_convert(Some(3).try_into_value(&mrb).unwrap(), &mrb).ok(),
        Some(3)
    );
    assert_eq!(
        (1, "a", ()).try_into_value(&mrb).unwrap().inspect(&mrb),
        "[1, \"a\", nil]"
    );
}

#[test]
fn collections_of_native_elements_convert_into_arrays_and_hashes() {
    let mrb = open_mrb();

    let nested = vec![vec!["a".to_owned()], vec![]]
        .try_into_value(&mrb)
        .unwrap();
    assert_eq!(nested.inspect(&mrb), "[[\"a\"], []]");
    let map = std::collections::BTreeMap::from([("a", 1), ("b", 2)]);
    let back = std::collections::BTreeMap::<String, i32>::try_convert(
        map.try_into_value(&mrb).unwrap(),
        &mrb,
    )
    .expect("a Hash of String keys");
    assert_eq!(
        back,
        std::collections::BTreeMap::from([("a".to_owned(), 1), ("b".to_owned(), 2)])
    );
    let hash = std::collections::HashMap::from([(1, Some("x"))])
        .try_into_value(&mrb)
        .unwrap();
    assert_eq!(hash.inspect(&mrb), "{1 => \"x\"}");
}

#[test]
fn a_collection_grows_the_arena_by_itself_alone() {
    let mrb = open_mrb();
    let strings: Vec<String> = (0..1000).map(|i| i.to_string()).collect();

    // SAFETY: `mrb` is alive; the read only loads the arena index.
    let before = unsafe { beni::sys::mrb_gc_arena_save_func(mrb.as_ptr()) };
    let ary = strings.try_into_value(&mrb).unwrap();
    // SAFETY: as above.
    let after = unsafe { beni::sys::mrb_gc_arena_save_func(mrb.as_ptr()) };

    assert_eq!(after - before, 1);
    mrb.gc_start();
    assert_eq!(RArray::from_value(ary).expect("an Array").len(), 1000);
}

#[test]
fn a_pair_whose_key_raises_while_the_hash_stores_it_is_left_out() {
    let mrb = open_mrb();
    mrb.eval::<beni::Value>(
        "class Array; def hash = raise('no hash'); def eql?(o) = raise('no eql'); end",
    )
    .expect("redefining Array#hash and #eql? succeeds");

    // The first key stores against an empty hash; the second compares
    // against it and raises.
    let map = std::collections::BTreeMap::from([(vec![1], 1), (vec![2], 2)]);
    let hash = RHash::from_value(map.try_into_value(&mrb).unwrap()).expect("a Hash");

    assert_eq!(hash.len(), 1);
    assert!(pending_exception(&mrb).is_nil());
}
