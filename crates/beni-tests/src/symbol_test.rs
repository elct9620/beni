use crate::support::open_mrb;
use crate::support::OwnedBytes;
#[cfg(mruby_gte_4_1)]
use crate::support::{sweep_lock, SWEEPING_INTERNS};
use beni::prelude::*;
use beni::TryConvert;
use beni::{FromValue, Id, IntoValue, Symbol};

#[test]
fn name_sym_and_rebuild_roundtrip() {
    let mrb = open_mrb();
    let sym = Symbol::new(&mrb, "flags").expect("the name interns");

    assert_eq!(sym.name(&mrb).as_deref().ok(), Some("flags"));
    // It must equal interning the same name — a wrong boxing shift in
    // the unbox shim would diverge here.
    assert_eq!(sym, mrb.intern(b"flags").expect("the name interns"));
    // Unboxing to the id and boxing it again yields an equal symbol.
    let reboxed = Symbol::from(Id::from(sym));
    assert_eq!(reboxed, sym);
    assert_eq!(reboxed.name(&mrb).as_deref().ok(), Some("flags"));
}

#[test]
fn name_bytes_and_dump_read_the_symbol_name() {
    let mrb = open_mrb();

    // A plain identifier: bytes equal the name, dump is bare.
    let plain = Symbol::new(&mrb, "fred").expect("the name interns");
    assert_eq!(plain.name_bytes(&mrb).as_deref().ok(), Some(&b"fred"[..]));
    assert_eq!(plain.dump(&mrb).as_deref().ok(), Some("fred"));

    // An embedded NUL: `name` escapes it to the dump form, only
    // `name_bytes` returns the raw bytes.
    let nul = Symbol::from(mrb.intern(b"a\0b").expect("the name interns"));
    assert_eq!(nul.name(&mrb).as_deref().ok(), Some("\"a\\x00b\""));
    assert_eq!(nul.name_bytes(&mrb).as_deref().ok(), Some(&b"a\0b"[..]));

    // A name needing escaping dumps quoted.
    let spaced = Symbol::from(mrb.intern(b"a b").expect("the name interns"));
    assert_eq!(spaced.dump(&mrb).as_deref().ok(), Some("\"a b\""));
}

#[test]
fn a_name_that_is_not_utf8_reads_as_an_argument_error_and_its_bytes_read_raw() {
    let mrb = open_mrb();
    let sym = Symbol::from(mrb.intern(b"\xff").expect("the name interns"));

    let err = sym
        .name(&mrb)
        .expect_err("a name that is not UTF-8 has no String");
    assert_eq!(err.message(&mrb), "invalid UTF-8 byte sequence");
    let beni::Error::Exception(exc) = err else {
        panic!("the read must surface an exception, got {err}");
    };
    assert_eq!(exc.classname(&mrb), "ArgumentError");
    assert_eq!(sym.name_bytes(&mrb).as_deref().ok(), Some(&b"\xff"[..]));
    // mruby picks the hex digits' case per release: 4.0 writes `\xff`, 4.1
    // `\xFF`.
    let dump = sym.dump(&mrb).expect("the dump form reads");
    assert!(
        dump.eq_ignore_ascii_case("\"\\xff\""),
        "unexpected dump {dump}"
    );
}

#[test]
fn an_id_the_interpreter_holds_no_name_for_reads_as_a_range_error() {
    let mrb = open_mrb();
    // The largest id mruby looks up in its symbol table; every id above it
    // packs a short name into itself (`SYMBOL_INLINE_P`,
    // `vendor/mruby/src/symbol.c`).
    let past_the_table: beni::sys::mrb_sym = (1 << 20) - 1;
    // SAFETY: deliberately breaks the interpreter pairing with an id past
    // the symbol table; the name reads must answer an `Err` rather than
    // read through the NULL mruby answers.
    let unnamed = unsafe { <Id as beni::sys::FromRawId>::from_raw(past_the_table) };

    for err in [
        unnamed.name(&mrb).expect_err("no name to read"),
        unnamed.name_bytes(&mrb).expect_err("no bytes to read"),
        unnamed.dump(&mrb).expect_err("no name to dump"),
    ] {
        assert_eq!(err.message(&mrb), "symbol id out of range");
        let beni::Error::Exception(exc) = err else {
            panic!("the read must surface an exception, got {err}");
        };
        assert_eq!(exc.classname(&mrb), "RangeError");
    }
}

#[test]
fn name_copies_short_inline_names_out_of_the_shared_scratch_buffer() {
    let mrb = open_mrb();

    // Two short names pack inline (<=4 packable chars), so mruby unpacks
    // each into one shared per-VM scratch buffer that the next name read
    // overwrites. Read both, holding the first across the second read.
    // A borrowed return would alias the buffer and show the first name
    // mutated to the second; the owned copy must stay intact.
    let first = Symbol::new(&mrb, "aa")
        .expect("the name interns")
        .name(&mrb)
        .expect("aa has a name");
    let second = Symbol::new(&mrb, "bb")
        .expect("the name interns")
        .name(&mrb)
        .expect("bb has a name");

    assert_eq!(first, "aa");
    assert_eq!(second, "bb");
}

#[test]
fn string_coercion_reifies_the_name_as_a_mutable_string() {
    let mrb = open_mrb();
    let sym = Symbol::new(&mrb, "flags").expect("the name interns");

    // The reified String carries the symbol's name bytes verbatim.
    let str = sym
        .to_r_string(&mrb)
        .expect("a symbol coerces without raising");
    assert_eq!(str.owned_bytes(&mrb), b"flags");

    // It is `Symbol#to_s`, not `#name`: the value is unfrozen, so a
    // consumer may mutate it — `Symbol#name` would come back frozen.
    assert!(!str
        .as_value()
        .funcall::<_, _, beni::Value>(&mrb, c"frozen?", ())
        .expect("frozen? does not raise")
        .to_bool());
}

#[test]
fn to_sym_coerces_symbol_string_and_rejects_others() {
    let mrb = open_mrb();

    // A symbol value coerces to the same symbol.
    let sym = Symbol::new(&mrb, "key").expect("the name interns");
    let from_sym = sym.as_value().to_sym(&mrb).expect("a symbol value coerces");
    assert_eq!(from_sym, sym);

    // A string value interns to the symbol of its contents — the id
    // matches interning the same name directly.
    let from_str = mrb
        .str_new(b"key")
        .unwrap()
        .as_value()
        .to_sym(&mrb)
        .expect("a string value coerces");
    assert_eq!(from_str, mrb.intern(b"key").expect("the name interns"));

    // A value that is neither a symbol nor a string rejects.
    assert!(42i32.into_value(&mrb).to_sym(&mrb).is_err());
}

#[test]
fn from_value_discriminates_the_symbol_tag() {
    let mrb = open_mrb();
    let sym_val = Symbol::new(&mrb, "k")
        .expect("the name interns")
        .into_value(&mrb);

    assert!(Symbol::from_value(sym_val).is_some());
    // A non-symbol value — and an immediate — both reject.
    assert!(Symbol::from_value(mrb.str_new(b"k").unwrap().as_value()).is_none());
    assert!(Symbol::from_value(42i32.into_value(&mrb)).is_none());
}

#[test]
fn a_name_too_long_to_be_a_symbol_surfaces_as_argument_error() {
    let mrb = open_mrb();
    let argument_error = mrb
        .exc_get(c"ArgumentError")
        .expect("ArgumentError is built in");
    let bytes = vec![b'a'; u16::MAX as usize];
    let name = "a".repeat(bytes.len());

    let Err(via_new) = Symbol::new(&mrb, &name) else {
        panic!("interning the name must refuse it");
    };
    let Err(via_coercion) = mrb.str_new(&bytes).unwrap().as_value().to_sym(&mrb) else {
        panic!("coercing the string must refuse it");
    };

    for err in [via_new, via_coercion] {
        assert!(err.is_kind_of(&mrb, argument_error));
    }
}

#[test]
fn a_symbol_and_its_id_convert_and_compare_across_the_split() {
    let mrb = open_mrb();
    let id = mrb.intern(b"beni_split").expect("the name interns");
    let other = mrb.intern(b"beni_split_other").expect("the name interns");

    // A symbol value reached from Ruby compares with the id interned
    // from Rust, in either direction, and against another symbol.
    let sym = Symbol::from_value(
        mrb.eval::<beni::Value>(":beni_split")
            .expect("the literal evaluates"),
    )
    .expect("a symbol literal is a Symbol");
    assert_eq!(sym, id);
    assert_eq!(id, sym);
    assert_ne!(sym, other);
    assert_eq!(sym, Symbol::from(id));

    // The id boxes into that same symbol value.
    let boxed = Symbol::from_value(id.into_value(&mrb)).expect("an id boxes into a Symbol");
    assert_eq!(boxed, sym);
}

#[test]
fn an_id_keys_a_named_operation_like_its_name() {
    let mrb = open_mrb();
    let receiver = mrb.str_new(b"beni").unwrap().as_value();
    let id = mrb.intern(b"upcase").expect("the name interns");

    let by_id = receiver.funcall(&mrb, id, ()).expect("the call runs");
    let by_name = receiver.funcall(&mrb, "upcase", ()).expect("the call runs");

    assert_eq!(
        String::try_convert(by_id, &mrb).ok(),
        Some("BENI".to_owned())
    );
    assert_eq!(
        String::try_convert(by_id, &mrb).ok(),
        String::try_convert(by_name, &mrb).ok()
    );
}

/// Intern `SWEEPING_INTERNS` fresh dynamic names, enough to run the
/// symbol sweep.
#[cfg(mruby_gte_4_1)]
fn sweep_symbols(mrb: &beni::Mrb) {
    for i in 0..SWEEPING_INTERNS {
        mrb.intern(format!("swept_{i}").as_bytes())
            .expect("a short name interns");
    }
}

#[cfg(mruby_gte_4_1)]
#[test]
fn a_static_name_outlives_a_symbol_sweep() {
    let _sweep = sweep_lock();
    let mrb = open_mrb();
    // A heap buffer, so only the static intern keeps the name alive: a
    // literal in read-only data mruby keeps whichever intern took it.
    let name: &'static core::ffi::CStr = Box::leak(
        std::ffi::CString::new("kept_through_the_sweep")
            .expect("the name holds no NUL")
            .into_boxed_c_str(),
    );
    let kept = mrb.intern_static(name).expect("the name interns");

    sweep_symbols(&mrb);

    assert_eq!(
        kept.name(&mrb).ok().as_deref(),
        Some("kept_through_the_sweep")
    );
    assert_eq!(
        mrb.intern(b"kept_through_the_sweep").ok(),
        Some(kept),
        "interning the kept name again answers the same id"
    );
}

#[cfg(mruby_gte_4_1)]
#[test]
fn a_dynamic_name_only_rust_holds_is_swept() {
    let _sweep = sweep_lock();
    let mrb = open_mrb();
    // Built at run time, so not a literal mruby may take as read-only data.
    let name = String::from("held_only_by_rust");
    let held = mrb.intern(name.as_bytes()).expect("the name interns");

    sweep_symbols(&mrb);

    assert!(held.name(&mrb).is_err(), "a swept id names nothing");
    let again = mrb.intern(name.as_bytes()).expect("the name interns");
    assert_ne!(again, held, "a swept id is never reused for its name");
    assert_eq!(again.name(&mrb).ok().as_deref(), Some("held_only_by_rust"));
}
