use crate::support::open_mrb;
use beni::prelude::*;
use beni::{Error, Id, IntoId, Module, Mrb, Symbol, TryConvert, Value};
use std::ffi::CString;

/// The shortest name mruby does not make a symbol: `UINT16_MAX` bytes.
const TOO_LONG: usize = u16::MAX as usize;

static TOO_LONG_STATIC: [u8; TOO_LONG + 1] = {
    let mut name = [b'a'; TOO_LONG + 1];
    name[TOO_LONG] = 0;
    name
};

fn too_long_cstr() -> CString {
    CString::new(vec![b'a'; TOO_LONG]).expect("the name holds no NUL")
}

#[test]
fn a_c_string_key_interns_the_bytes_before_its_nul() {
    let mrb = open_mrb();

    let sym = c"beni_sym".into_id(&mrb).expect("the name interns");

    assert_eq!(beni::Id::name(sym, &mrb).as_deref().ok(), Some("beni_sym"));
    assert_eq!(sym, mrb.intern(b"beni_sym").expect("the name interns"));
}

#[test]
fn intern_interns_a_byte_slice_by_length_creating_the_symbol() {
    let mrb = open_mrb();

    // A runtime byte slice interns to an id whose name round-trips,
    // and whose id equals interning the same name through a C-string
    // key — proving it's the same interned symbol.
    let sym = mrb.intern(b"beni_sym").expect("the name interns");
    assert_eq!(beni::Id::name(sym, &mrb).as_deref().ok(), Some("beni_sym"));
    assert_eq!(sym, c"beni_sym".into_id(&mrb).expect("the name interns"));

    // It's length-based, not NUL-terminated: a slice carrying trailing
    // bytes past where a C string would stop interns those bytes too,
    // yielding a distinct symbol from the truncated name.
    let exact = b"abc";
    let padded = b"abc\0xyz";
    assert_eq!(
        beni::Id::name_bytes(mrb.intern(&exact[..]).expect("the name interns"), &mrb)
            .as_deref()
            .ok(),
        Some(&b"abc"[..])
    );
    assert_eq!(
        beni::Id::name_bytes(mrb.intern(&padded[..]).expect("the name interns"), &mrb)
            .as_deref()
            .ok(),
        Some(&b"abc\0xyz"[..])
    );
    assert_ne!(
        mrb.intern(&exact[..]).expect("the name interns"),
        mrb.intern(&padded[..]).expect("the name interns")
    );
}

#[test]
fn intern_static_yields_the_same_id_as_the_copying_intern() {
    let mrb = open_mrb();

    // A `c"..."` literal is the `&'static CStr` the no-copy intern
    // borrows; the name must read back and resolve to the same id the
    // copying intern produces, proving it's the same interned symbol.
    let sym = mrb.intern_static(c"beni_sym").expect("the name interns");

    assert_eq!(beni::Id::name(sym, &mrb).as_deref().ok(), Some("beni_sym"));
    assert_eq!(sym, mrb.intern(b"beni_sym").expect("the name interns"));
}

#[test]
fn id_name_bytes_carries_the_full_bytes_past_an_embedded_nul() {
    let mrb = open_mrb();

    // Intern a name with an embedded NUL through the bytes path; the
    // C-string `Id::name` would stop at the NUL, the length-carrying
    // read keeps the full bytes.
    let sym = mrb.intern(b"a\0b").expect("the name interns");

    // `Id::name` escapes a NUL-containing name to its dump form; only
    // the length-carrying read returns the raw bytes.
    assert_eq!(
        beni::Id::name(sym, &mrb).as_deref().ok(),
        Some("\"a\\x00b\"")
    );
    assert_eq!(
        beni::Id::name_bytes(sym, &mrb).as_deref().ok(),
        Some(&b"a\0b"[..])
    );
}

#[test]
fn check_id_finds_an_interned_name_and_misses_an_uninterned_one() {
    let mrb = open_mrb();

    // A name no one has interned yet has no symbol, so the check misses.
    assert!(mrb.check_id(b"beni_unseen").is_none());

    // Once the name is interned, the check finds it and reports the
    // same symbol the creating intern produced.
    let seen = mrb.intern(b"beni_seen").expect("the name interns");
    assert_eq!(mrb.check_id(b"beni_seen"), Some(seen));
}

#[test]
fn check_symbol_returns_the_symbol_of_an_interned_name_and_misses_an_uninterned_one() {
    let mrb = open_mrb();

    // A name no one has interned yet has no symbol, and the check leaves
    // it uninterned.
    assert!(mrb.check_symbol(b"beni_unseen_symbol").is_none());
    assert!(mrb.check_id(b"beni_unseen_symbol").is_none());

    // Once the name is interned, the check returns the symbol value
    // boxing the id the creating intern produced.
    let seen = mrb.intern(b"beni_seen_symbol").expect("the name interns");
    assert_eq!(
        mrb.check_symbol(b"beni_seen_symbol"),
        Some(Symbol::from(seen))
    );
}

#[test]
fn id_dump_quotes_a_non_identifier_name() {
    let mrb = open_mrb();

    // A plain identifier dumps bare; a name needing escaping is quoted.
    assert_eq!(
        beni::Id::dump(mrb.intern(b"fred").expect("the name interns"), &mrb)
            .as_deref()
            .ok(),
        Some("fred")
    );
    assert_eq!(
        beni::Id::dump(mrb.intern(b"a b").expect("the name interns"), &mrb)
            .as_deref()
            .ok(),
        Some("\"a b\"")
    );
}

#[test]
fn id_name_copies_short_inline_names_out_of_the_shared_scratch_buffer() {
    let mrb = open_mrb();

    // Two short names pack inline (<=4 packable chars), so mruby unpacks
    // each into one shared per-VM scratch buffer that the next name read
    // overwrites. Read both, holding the first across the second read.
    // A borrowed return would alias the buffer and show the first name
    // mutated to the second; the owned copy must stay intact.
    let first =
        beni::Id::name(mrb.intern(b"aa").expect("the name interns"), &mrb).expect("aa has a name");
    let second =
        beni::Id::name(mrb.intern(b"bb").expect("the name interns"), &mrb).expect("bb has a name");

    assert_eq!(first, "aa");
    assert_eq!(second, "bb");
}

#[test]
fn id_name_bytes_copies_short_inline_names_out_of_the_shared_scratch_buffer() {
    let mrb = open_mrb();

    // Same aliasing net as `Id::name`: hold the first read's bytes
    // across a second inline-name read that overwrites the shared
    // scratch buffer; the owned copy must stay intact.
    let first = beni::Id::name_bytes(mrb.intern(b"aa").expect("the name interns"), &mrb)
        .expect("aa has a name");
    let second = beni::Id::name_bytes(mrb.intern(b"bb").expect("the name interns"), &mrb)
        .expect("bb has a name");

    assert_eq!(first, b"aa");
    assert_eq!(second, b"bb");
}

#[test]
fn id_dump_copies_short_inline_names_out_of_the_shared_scratch_buffer() {
    let mrb = open_mrb();

    // Same aliasing net as `Id::name`: hold the first dump across a
    // second inline-name dump that overwrites the shared scratch
    // buffer; the owned copy must stay intact.
    let first =
        beni::Id::dump(mrb.intern(b"aa").expect("the name interns"), &mrb).expect("aa dumps");
    let second =
        beni::Id::dump(mrb.intern(b"bb").expect("the name interns"), &mrb).expect("bb dumps");

    assert_eq!(first, "aa");
    assert_eq!(second, "bb");
}

#[test]
fn check_id_misses_a_name_too_long_to_intern_without_raising() {
    let mrb = open_mrb();
    let too_long = vec![b'a'; TOO_LONG];

    assert!(mrb.check_id(&too_long).is_none());
    assert!(mrb.check_symbol(&too_long).is_none());
}

#[test]
fn creating_interns_surface_a_name_too_long_to_be_a_symbol_as_argument_error() {
    let mrb = open_mrb();
    let argument_error = mrb
        .exc_get(c"ArgumentError")
        .expect("ArgumentError is built in");
    let bytes = vec![b'a'; TOO_LONG];

    let Err(via_cstr) = too_long_cstr().as_c_str().into_id(&mrb) else {
        panic!("the C-string intern must reject the name");
    };
    let Err(via_slice) = mrb.intern(&bytes) else {
        panic!("the byte-slice intern must reject the name");
    };
    let Err(via_str) = mrb.str_new(&bytes).unwrap().intern(&mrb) else {
        panic!("the String-value intern must reject the name");
    };
    let Err(via_static) = mrb.intern_static(
        core::ffi::CStr::from_bytes_with_nul(&TOO_LONG_STATIC).expect("one trailing NUL"),
    ) else {
        panic!("the static-buffer intern must reject the name");
    };

    for err in [via_cstr, via_slice, via_str, via_static] {
        assert!(err.is_kind_of(&mrb, argument_error));
    }
}

#[test]
fn creating_interns_intern_the_longest_name_a_symbol_holds() {
    let mrb = open_mrb();
    let longest = vec![b'a'; TOO_LONG - 1];

    let sym = mrb
        .intern(&longest)
        .expect("a name one byte short of the limit interns");

    assert_eq!(
        beni::Id::name_bytes(sym, &mrb).ok().map(|b| b.len()),
        Some(TOO_LONG - 1)
    );
}

/// A method body that interns a name too long to be a symbol and hands
/// the rejection back with `?`.
fn intern_a_name_too_long(mrb: &Mrb, _self: Value) -> Result<Value, Error> {
    Ok(Symbol::new(mrb, "a".repeat(TOO_LONG))?.as_value())
}

#[test]
fn a_method_body_hands_an_over_long_intern_to_ruby_as_a_rescuable_argument_error() {
    let mrb = open_mrb();
    let class = mrb
        .define_class(c"BeniLongInternProbe", mrb.class_object())
        .expect("defining the probe class must succeed");
    class
        .define_method(&mrb, c"run", beni::method!(intern_a_name_too_long, 0))
        .expect("registering the probe method must succeed");

    let rescued = mrb
        .eval::<beni::Value>(
            "begin
                BeniLongInternProbe.new.run
                0
              rescue ArgumentError
                1
              rescue Exception
                2
              end",
        )
        .expect("the rescue returns without raising");

    assert_eq!(i32::try_convert(rescued, &mrb).ok(), Some(1));
}

#[test]
fn ids_compare_and_hash_by_the_name_they_carry() {
    let mrb = open_mrb();

    // Interning is canonical, so the route an id arrives by never shows
    // in the comparison: the same bytes are the same id whichever intern
    // produced them, and different bytes are not.
    let via_cstr = c"beni_eq".into_id(&mrb).expect("the name interns");
    let via_bytes = mrb.intern(b"beni_eq").expect("the name interns");
    let other = mrb.intern(b"beni_eq_other").expect("the name interns");
    assert_eq!(via_cstr, via_bytes);
    assert_ne!(via_cstr, other);

    // Equal ids hash alike, which is what lets one key a map.
    let mut seen = std::collections::HashMap::new();
    seen.insert(via_cstr, 1);
    assert_eq!(seen.get(&via_bytes), Some(&1));
    assert_eq!(seen.get(&other), None);
}

#[test]
fn a_raw_id_converts_back_into_the_id_it_names() {
    let mrb = open_mrb();

    // The conversions an id leaves the typed surface through and returns by:
    // the read is safe, the conversion back is the caller's to establish.
    let interned = mrb.intern(b"beni_raw_id").expect("the name interns");
    let raw = beni::sys::AsRawId::as_raw(interned);
    // SAFETY: `raw` came from an id `mrb` interned.
    let converted = unsafe { <Id as beni::sys::FromRawId>::from_raw(raw) };

    assert_eq!(converted, interned);
    assert_eq!(
        beni::Id::name(converted, &mrb).as_deref().ok(),
        Some("beni_raw_id")
    );
}
