use crate::support::open_mrb;
use beni::prelude::*;
use beni::value::BoxValue;
use beni::{Mrb, RClass, ReprValue, TryConvert, TypedData};
use core::sync::atomic::{AtomicUsize, Ordering};

/// Payload whose `Drop` records that the collector reclaimed its
/// data object — the only way to observe a collection from Rust. Each
/// case carries its own probe and counter so one test's VM teardown
/// cannot perturb another's assertion.
static ROOTED_DROPS: AtomicUsize = AtomicUsize::new(0);

#[beni::wrap(class = "BeniRootedHolder", name = "BeniRootedProbe")]
struct RootedProbe;
impl Drop for RootedProbe {
    fn drop(&mut self) {
        ROOTED_DROPS.fetch_add(1, Ordering::SeqCst);
    }
}

static LOOSE_DROPS: AtomicUsize = AtomicUsize::new(0);

#[beni::wrap(class = "BeniLooseHolder", name = "BeniLooseProbe")]
struct LooseProbe;
impl Drop for LooseProbe {
    fn drop(&mut self) {
        LOOSE_DROPS.fetch_add(1, Ordering::SeqCst);
    }
}

static GUARDED_DROPS: AtomicUsize = AtomicUsize::new(0);

#[beni::wrap(class = "BeniGuardedHolder", name = "BeniGuardedProbe")]
struct GuardedProbe;
impl Drop for GuardedProbe {
    fn drop(&mut self) {
        GUARDED_DROPS.fetch_add(1, Ordering::SeqCst);
    }
}

static SHARED_DROPS: AtomicUsize = AtomicUsize::new(0);

#[beni::wrap(class = "BeniSharedHolder", name = "BeniSharedProbe")]
struct SharedProbe;
impl Drop for SharedProbe {
    fn drop(&mut self) {
        SHARED_DROPS.fetch_add(1, Ordering::SeqCst);
    }
}

/// A class whose instances carry a data payload, defined under a
/// name of its own so the probes cannot collide and registered as
/// the probe type's.
fn data_class<T: TypedData>(mrb: &Mrb, name: &'static core::ffi::CStr) -> RClass {
    mrb.define_class(name, mrb.class_object())
        .expect("defining the data class must succeed");
    T::register_classes(mrb).expect("registering an ordinary class must succeed");
    T::class(mrb)
}

#[test]
fn a_registered_value_survives_collection() {
    ROOTED_DROPS.store(0, Ordering::SeqCst);
    let mrb = open_mrb();
    let class = data_class::<RootedProbe>(&mrb, c"BeniRootedHolder");

    {
        // The wrap leaves the data object in the arena, so the scope's
        // end is what leaves the root as its only hold.
        let scope = mrb.arena_scope();
        let obj = mrb.wrap_as(RootedProbe, class).as_value();
        register(&mrb, obj);
        drop(scope);
    }
    for _ in 0..64 {
        let _ = mrb.str_new(b"garbage").unwrap();
    }

    mrb.gc_start();

    assert_eq!(
        ROOTED_DROPS.load(Ordering::SeqCst),
        0,
        "a registered value must survive a full collection"
    );
}

/// The counterpart that proves the assertion above is watching
/// something: the same data object without the root is reclaimed by the
/// same collection.
#[test]
fn an_unregistered_value_is_reclaimed_by_the_same_collection() {
    LOOSE_DROPS.store(0, Ordering::SeqCst);
    let mrb = open_mrb();
    let class = data_class::<LooseProbe>(&mrb, c"BeniLooseHolder");

    {
        let scope = mrb.arena_scope();
        let _obj = mrb.wrap_as(LooseProbe, class).as_value();
        drop(scope);
    }

    mrb.gc_start();

    assert_eq!(
        LOOSE_DROPS.load(Ordering::SeqCst),
        1,
        "an unrooted data object must be reclaimed, or the rooted case proves nothing"
    );
}

#[test]
fn a_guard_holds_its_value_until_it_is_dropped() {
    GUARDED_DROPS.store(0, Ordering::SeqCst);
    let mrb = open_mrb();
    let class = data_class::<GuardedProbe>(&mrb, c"BeniGuardedHolder");

    let root = {
        let scope = mrb.arena_scope();
        let obj = mrb.wrap_as(GuardedProbe, class).as_value();
        let root = BoxValue::new(&mrb, obj);
        drop(scope);
        root
    };

    mrb.gc_start();
    assert_eq!(
        GUARDED_DROPS.load(Ordering::SeqCst),
        0,
        "the guard must hold its value across a full collection"
    );
    assert!(
        beni::RTypedData::try_convert(*root, &mrb)
            .and_then(|obj| obj.get::<GuardedProbe>(&mrb).map(|_| ()))
            .is_ok(),
        "the guard must read back the value it rooted"
    );

    drop(root);
    mrb.gc_start();
    assert_eq!(
        GUARDED_DROPS.load(Ordering::SeqCst),
        1,
        "dropping the guard must let the next collection reclaim the value"
    );
}

#[test]
fn roots_over_one_value_release_independently() {
    SHARED_DROPS.store(0, Ordering::SeqCst);
    let mrb = open_mrb();
    let class = data_class::<SharedProbe>(&mrb, c"BeniSharedHolder");

    let survivor = {
        let scope = mrb.arena_scope();
        let obj = mrb.wrap_as(SharedProbe, class).as_value();
        let first = BoxValue::new(&mrb, obj);
        let second = BoxValue::new(&mrb, obj);
        drop(scope);
        // Before mruby 4.1 mruby's own registry removes by value, so a
        // release there is where one root could take the other with it.
        drop(first);
        second
    };

    mrb.gc_start();
    assert_eq!(
        SHARED_DROPS.load(Ordering::SeqCst),
        0,
        "releasing one root must leave the other one holding the value"
    );

    drop(survivor);
    mrb.gc_start();
    assert_eq!(
        SHARED_DROPS.load(Ordering::SeqCst),
        1,
        "the value is reclaimed once the last root is released"
    );
}

static PERMANENT_DROPS: AtomicUsize = AtomicUsize::new(0);

#[beni::wrap(class = "BeniPermanentHolder", name = "BeniPermanentProbe")]
struct PermanentProbe;
impl Drop for PermanentProbe {
    fn drop(&mut self) {
        PERMANENT_DROPS.fetch_add(1, Ordering::SeqCst);
    }
}

#[test]
fn releasing_a_root_leaves_a_permanent_root_over_the_value() {
    PERMANENT_DROPS.store(0, Ordering::SeqCst);
    let mrb = open_mrb();
    let class = data_class::<PermanentProbe>(&mrb, c"BeniPermanentHolder");

    {
        let scope = mrb.arena_scope();
        let obj = mrb.wrap_as(PermanentProbe, class).as_value();
        let root = BoxValue::new(&mrb, obj);
        register(&mrb, obj);
        drop(scope);
        drop(root);
    }

    mrb.gc_start();
    assert_eq!(
        PERMANENT_DROPS.load(Ordering::SeqCst),
        0,
        "releasing a root must leave the never-released root holding the value"
    );
}

static HIDDEN_DROPS: AtomicUsize = AtomicUsize::new(0);

#[beni::wrap(class = "BeniHiddenHolder", name = "BeniHiddenProbe")]
struct HiddenProbe;
impl Drop for HiddenProbe {
    fn drop(&mut self) {
        HIDDEN_DROPS.fetch_add(1, Ordering::SeqCst);
    }
}

#[test]
fn a_hidden_instance_variable_holds_its_value_until_overwritten() {
    HIDDEN_DROPS.store(0, Ordering::SeqCst);
    let mrb = open_mrb();
    let class = data_class::<HiddenProbe>(&mrb, c"BeniHiddenHolder");
    // The holder is itself a data object, the place a payload keeps a value.
    let holder = mrb.wrap_as(HiddenProbe, class);
    let _root = BoxValue::new(&mrb, holder.as_value());

    {
        let scope = mrb.arena_scope();
        let obj = mrb.wrap_as(HiddenProbe, class).as_value();
        holder
            .ivar_set(&mrb, "held", obj)
            .expect("a plain object takes a hidden instance variable");
        drop(scope);
    }

    mrb.gc_start();
    assert_eq!(
        HIDDEN_DROPS.load(Ordering::SeqCst),
        0,
        "a hidden instance variable must hold its value across a full collection"
    );

    holder
        .ivar_set(&mrb, "held", beni::value::qnil().as_value())
        .expect("overwriting the hidden instance variable must succeed");
    mrb.gc_start();
    assert_eq!(
        HIDDEN_DROPS.load(Ordering::SeqCst),
        1,
        "overwriting the variable must let the next collection reclaim the value"
    );
}

#[beni::wrap(class = "BeniHiddenLister", name = "BeniHiddenLister")]
struct HiddenLister;

#[test]
fn a_data_objects_iteration_visits_its_hidden_instance_variables() {
    let mrb = open_mrb();
    let class = data_class::<HiddenLister>(&mrb, c"BeniHiddenLister");
    let holder = mrb.wrap_as(HiddenLister, class);
    holder
        .ivar_set(&mrb, "held", 1i32)
        .expect("a data object takes a hidden instance variable");

    let mut visited = Vec::new();
    holder.ivar_foreach(&mrb, |name, _| {
        visited.push(beni::Id::from(name));
        beni::ForEach::Continue
    });

    assert_eq!(
        visited,
        [mrb.intern(b"held").expect("a short name interns")]
    );
}

static CONVERTED_DROPS: AtomicUsize = AtomicUsize::new(0);

#[beni::wrap(class = "BeniConvertedHolder", name = "BeniConvertedProbe")]
struct ConvertedProbe;
impl Drop for ConvertedProbe {
    fn drop(&mut self) {
        CONVERTED_DROPS.fetch_add(1, Ordering::SeqCst);
    }
}

#[test]
fn a_guard_converted_into_a_value_leaves_it_held_by_the_arena() {
    use beni::IntoValue;
    let mrb = open_mrb();
    let class = data_class::<ConvertedProbe>(&mrb, c"BeniConvertedHolder");

    let root = {
        let scope = mrb.arena_scope();
        let obj = mrb.wrap_as(ConvertedProbe, class).as_value();
        let root = BoxValue::new(&mrb, obj);
        drop(scope);
        root
    };
    let scope = mrb.arena_scope();
    let value = root.into_value(&mrb);

    mrb.gc_start();
    assert_eq!(
        CONVERTED_DROPS.load(Ordering::SeqCst),
        0,
        "the converted value must stay held after the guard releases its root"
    );
    assert!(value.is_kind_of(&mrb, class));
    drop(scope);
    mrb.gc_start();
    assert_eq!(
        CONVERTED_DROPS.load(Ordering::SeqCst),
        1,
        "the arena is the converted value's only hold"
    );
}

/// Root `value` for good, through the shape each release gives
/// `gc_register_mark_object`.
fn register(mrb: &beni::Mrb, value: beni::Value) {
    #[cfg(mruby_lt_4_1)]
    mrb.gc_register_mark_object(value)
        .expect("the registry records the root");
    #[cfg(mruby_gte_4_1)]
    mrb.gc_register_mark_object(value);
}

#[cfg(mruby_lt_4_1)]
#[test]
fn a_root_past_the_registrys_array_limit_returns_err() {
    // mruby 4.0 records never-released roots in one Array, which holds
    // at most 131072 entries (`MRB_ARY_LENGTH_MAX`).
    let mrb = open_mrb();
    let argument_error = mrb
        .exc_get(c"ArgumentError")
        .expect("a core exception class");
    for _ in 0..131072 {
        let scope = mrb.arena_scope();
        register(&mrb, mrb.str_new(b"rooted").unwrap().as_value());
        drop(scope);
    }

    let err = mrb
        .gc_register_mark_object(mrb.str_new(b"one more").unwrap())
        .expect_err("the registry is full");

    assert!(
        err.is_kind_of(&mrb, argument_error),
        "got {}",
        err.message(&mrb)
    );
}

static CROWDED_DROPS: AtomicUsize = AtomicUsize::new(0);

#[beni::wrap(class = "BeniCrowdedHolder", name = "BeniCrowdedProbe")]
struct CrowdedProbe;
impl Drop for CrowdedProbe {
    fn drop(&mut self) {
        CROWDED_DROPS.fetch_add(1, Ordering::SeqCst);
    }
}

#[test]
fn a_guard_beside_more_than_one_arrays_worth_holds_and_releases_its_value() {
    CROWDED_DROPS.store(0, Ordering::SeqCst);
    let mrb = open_mrb();
    let class = data_class::<CrowdedProbe>(&mrb, c"BeniCrowdedHolder");
    // As many guards as one Array holds by default
    // (`MRB_ARY_LENGTH_MAX`), the record they share before mruby 4.1.
    let _held: Vec<_> = (0..131072)
        .map(|_| BoxValue::new(&mrb, class.as_value()))
        .collect();

    let root = {
        let _scope = mrb.arena_scope();
        BoxValue::new(&mrb, mrb.wrap_as(CrowdedProbe, class).as_value())
    };
    mrb.gc_start();
    assert_eq!(
        CROWDED_DROPS.load(Ordering::SeqCst),
        0,
        "the guard must hold its value however many others are held"
    );

    drop(root);
    mrb.gc_start();
    assert_eq!(
        CROWDED_DROPS.load(Ordering::SeqCst),
        1,
        "dropping the guard must release its value however many others are held"
    );
}
