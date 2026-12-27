//! A value read out of a container stays reachable after the container
//! lets it go: each read hands the value to Rust, and a full collection
//! afterwards must not reclaim what the caller still holds.

use crate::support::{open_mrb, reuse_freed_slots};
use beni::prelude::*;
use beni::value::BoxValue;
use beni::value::Lazy;
use beni::{
    Error, ForEach, IntoValue, Mrb, RObject, RString, ReprValue, TryConvert, TryConvertOwned,
    TryIntoValue, TypedData, Value,
};
use core::sync::atomic::{AtomicUsize, Ordering};
use std::collections::HashMap;

/// Payload whose `Drop` counts into the case's own counter — the only
/// way to observe from Rust that the collector reclaimed its object.
#[beni::wrap(class = "BeniReachObject", name = "BeniReachProbe")]
struct Probe(&'static AtomicUsize);
impl Drop for Probe {
    fn drop(&mut self) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
}

/// A data object whose only hold, once this returns, is whatever `store`
/// put it in: the arena scope it was made in has already ended.
fn stored_object(mrb: &Mrb, drops: &'static AtomicUsize, store: impl FnOnce(Value)) {
    mrb.define_class(c"BeniReachObject", mrb.class_object())
        .expect("defining the data class must succeed");
    Probe::register_classes(mrb).expect("registering an ordinary class must succeed");
    let class = Probe::class(mrb);
    let scope = mrb.arena_scope();
    let obj = mrb.wrap_as(Probe(drops), class).as_value();
    store(obj);
    drop(scope);
}

fn assert_held(drops: &AtomicUsize, what: &str) {
    assert_eq!(
        drops.load(Ordering::SeqCst),
        0,
        "{what} must stay reachable after its container lets it go"
    );
}

#[test]
fn an_array_entry_outlives_the_array_clearing() {
    static DROPS: AtomicUsize = AtomicUsize::new(0);
    let mrb = open_mrb();
    let ary = mrb.ary_new();
    let _root = BoxValue::new(&mrb, ary.as_value());
    stored_object(&mrb, &DROPS, |obj| {
        ary.push(&mrb, obj).expect("push must succeed")
    });

    let read = ary.entry::<Value>(&mrb, 0).expect("the element reads");
    ary.clear(&mrb)
        .expect("clearing an unfrozen array must succeed");
    mrb.gc_start();

    assert_held(&DROPS, "an array entry");
    assert!(!read.is_nil());
}

#[test]
fn an_instance_variable_outlives_its_overwrite() {
    static DROPS: AtomicUsize = AtomicUsize::new(0);
    let mrb = open_mrb();
    let holder = mrb
        .class_object()
        .new_instance(&mrb, ())
        .expect("an Object constructs without raising");
    let _root = BoxValue::new(&mrb, holder);
    let holder = RObject::from_value(holder).expect("Object.new returns a plain object");
    stored_object(&mrb, &DROPS, |obj| {
        holder
            .ivar_set(&mrb, "@probe", obj)
            .expect("ivar_set must succeed")
    });

    let read: Value = holder
        .ivar_get(&mrb, "@probe")
        .expect("ivar_get must succeed");
    // Overwritten rather than removed: a removal returns the old value,
    // which would hold it on its own.
    holder
        .ivar_set(&mrb, "@probe", beni::value::qnil().as_value())
        .expect("ivar_set must succeed");
    mrb.gc_start();

    assert_held(&DROPS, "an instance variable's value");
    assert!(!read.is_nil());
}

#[test]
fn a_global_outlives_its_removal() {
    static DROPS: AtomicUsize = AtomicUsize::new(0);
    let mrb = open_mrb();
    stored_object(&mrb, &DROPS, |obj| {
        mrb.gv_set("$beni_reach", obj).expect("gv_set must succeed")
    });

    let read = mrb
        .gv_get::<_, Value>("$beni_reach")
        .expect("the global reads");
    mrb.gv_remove("$beni_reach");
    mrb.gc_start();

    assert_held(&DROPS, "a global's value");
    assert!(!read.is_nil());
}

#[test]
fn an_iterated_hash_value_outlives_the_hash_clearing() {
    static DROPS: AtomicUsize = AtomicUsize::new(0);
    let mrb = open_mrb();
    let hash = mrb.hash_new();
    let _root = BoxValue::new(&mrb, hash.as_value());
    stored_object(&mrb, &DROPS, |obj| {
        hash.aset(&mrb, true.into_value(&mrb), obj)
            .expect("set must succeed")
    });

    let mut read = beni::value::qnil().as_value();
    hash.foreach(&mrb, |_: Value, val: Value| {
        read = val;
        Ok(ForEach::Continue)
    })
    .expect("iterating over an unmodified hash must succeed");
    hash.clear(&mrb)
        .expect("clearing an unfrozen hash must succeed");
    mrb.gc_start();

    assert_held(&DROPS, "an iterated hash value");
    assert!(!read.is_nil());
}

#[test]
fn an_iteration_err_exception_outlives_the_iteration() {
    static DROPS: AtomicUsize = AtomicUsize::new(0);
    let mrb = open_mrb();
    let hash = mrb.hash_new();
    hash.aset(&mrb, true.into_value(&mrb), true.into_value(&mrb))
        .expect("set must succeed");
    mrb.define_class(c"BeniReachObject", mrb.class_object())
        .expect("defining the data class must succeed");
    Probe::register_classes(&mrb).expect("registering an ordinary class must succeed");

    let err = hash
        .foreach(&mrb, |_: Value, _: Value| -> Result<ForEach, beni::Error> {
            Err(beni::Error::Exception(mrb.wrap(Probe(&DROPS)).as_value()))
        })
        .expect_err("the closure's Err is returned");
    mrb.gc_start();

    assert_held(&DROPS, "an iteration's Err exception");
    assert!(matches!(err, beni::Error::Exception(_)));
}

/// One element past mruby's default `MRB_ARY_LENGTH_MAX`, so converting it
/// into an Array returns an `Err`.
fn unconvertible() -> Vec<i32> {
    vec![0; 131_073]
}

#[test]
fn an_element_conversion_error_outlives_its_sequence() {
    let mrb = open_mrb();

    let read = mrb
        .eval::<Vec<i32>>("[1, 'x']")
        .expect_err("the last element is no integer");
    let written = vec![vec![0], unconvertible()]
        .try_into_value(&mrb)
        .expect_err("the last element is past the limit");

    reuse_freed_slots(&mrb);
    assert_eq!(read.message(&mrb), "String cannot be converted to Integer");
    assert_eq!(written.message(&mrb), "array size too big");
}

#[test]
fn a_pair_conversion_error_outlives_its_map() {
    let mrb = open_mrb();

    let read = mrb
        .eval::<HashMap<i32, i32>>("{ 1 => 'x' }")
        .expect_err("the value is no integer");
    let key = HashMap::from([(unconvertible(), 0)])
        .try_into_value(&mrb)
        .expect_err("the key is past the limit");
    let value = HashMap::from([(0, unconvertible())])
        .try_into_value(&mrb)
        .expect_err("the value is past the limit");

    reuse_freed_slots(&mrb);
    assert_eq!(read.message(&mrb), "String cannot be converted to Integer");
    assert_eq!(key.message(&mrb), "array size too big");
    assert_eq!(value.message(&mrb), "array size too big");
}

/// Converts from nothing, adding pairs to the Hash it is read from first.
#[derive(Debug, PartialEq, Eq, Hash)]
struct AddsPairs;
impl TryConvert for AddsPairs {
    fn try_convert(_: Value, mrb: &Mrb) -> Result<Self, Error> {
        mrb.eval::<Value>("40.times { |i| $beni_iterated[[i]] = i }")?;
        Err(Error::new(mrb, mrb.exception_runtime_error()?, "kept"))
    }
}
// SAFETY: it holds no value.
unsafe impl TryConvertOwned for AddsPairs {}

/// The iteration raises "hash modified" after the conversion failed, and
/// building that exception collects when the heap has no slot left. Which
/// count of objects leaves none is mruby's own, so each one a heap page holds
/// runs.
#[test]
fn a_pair_conversion_error_outlives_the_iteration_noticing_a_change() {
    const HEAP_PAGE_OBJECTS: usize = 1024;
    for objects in 0..HEAP_PAGE_OBJECTS {
        let mrb = open_mrb();
        let hash: Value = mrb
            .eval("$beni_iterated = { 1 => 2 }")
            .expect("the hash is built");
        for _ in 0..objects {
            let _scope = mrb.arena_scope();
            mrb.ary_new();
        }

        let err = <HashMap<i32, AddsPairs>>::try_convert(hash, &mrb)
            .expect_err("the value never converts");

        assert_eq!(err.message(&mrb), "kept", "after {objects} objects");
    }
}

#[test]
fn a_raised_exception_outlives_its_clearing() {
    static DROPS: AtomicUsize = AtomicUsize::new(0);
    let mrb = open_mrb();
    let runtime_error = mrb
        .exc_get("RuntimeError")
        .expect("RuntimeError is a core class");
    stored_object(&mrb, &DROPS, |obj| {
        let exc = runtime_error.new_str(&mrb, mrb.str_new("staged".as_bytes()).unwrap());
        exc.ivar_set(&mrb, "@probe", obj)
            .expect("ivar_set must succeed");
        mrb.gv_set("$staged", exc).expect("gv_set must succeed");
    });

    // The raise happens in a method whose frame is gone by the time the
    // load returns, so the pending exception is the exception's only
    // root until the load clears it on the way out.
    let err = mrb
        .eval::<Value>("def raise_staged; e = $staged; $staged = nil; raise e; end; raise_staged")
        .expect_err("the program raises");
    mrb.gc_start();

    assert_held(&DROPS, "a raised exception");
    assert!(matches!(err, beni::Error::Exception(_)));
}

/// Run a program that empties every Array `ObjectSpace` reaches, then
/// collect: what the typed surface keeps in Arrays of its own must
/// survive both.
fn clear_every_reachable_array(mrb: &Mrb) {
    mrb.eval::<beni::Value>("ObjectSpace.each_object(Array) { |a| a.clear unless a.frozen? }")
        .expect("iterating over the heap's Arrays must succeed");
    mrb.gc_start();
}

#[test]
fn a_root_outlives_a_program_clearing_every_array() {
    static DROPS: AtomicUsize = AtomicUsize::new(0);
    let mrb = open_mrb();
    let mut root = None;
    stored_object(&mrb, &DROPS, |obj| {
        root = Some(BoxValue::new(&mrb, obj));
    });

    clear_every_reachable_array(&mrb);

    assert_held(&DROPS, "a rooted value");
    drop(root);
}

#[test]
fn a_lazy_value_outlives_a_program_clearing_every_array() {
    static HELD: Lazy<RString> = Lazy::new(|mrb| mrb.str_new(b"held").unwrap());
    let mrb = open_mrb();
    Lazy::force(&HELD, &mrb);

    clear_every_reachable_array(&mrb);

    let held = Lazy::try_get_inner(&HELD, &mrb).expect("the lazy value must still be held");
    assert_eq!(
        held.to_string(&mrb).expect("the held string renders"),
        "held"
    );
}

#[test]
fn an_iteration_visits_every_pair_after_a_visit_clears_every_array() {
    let mrb = open_mrb();
    let hash = mrb.hash_new();
    for (key, val) in [(1, "one"), (2, "two")] {
        hash.aset(
            &mrb,
            key.into_value(&mrb),
            mrb.str_new(val.as_bytes()).unwrap().as_value(),
        )
        .expect("set must succeed");
    }

    let mut visited = Vec::new();
    hash.foreach(&mrb, |_: Value, val: RString| {
        if visited.is_empty() {
            clear_every_reachable_array(&mrb);
        }
        visited.push(val.to_string(&mrb)?);
        Ok(ForEach::Continue)
    })
    .expect("an iteration whose pairs stay in place must succeed");

    assert_eq!(visited, ["one", "two"]);
}
