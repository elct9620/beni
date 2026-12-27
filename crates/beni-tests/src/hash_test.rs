use crate::support::{open_mrb, pending_exception};
use beni::prelude::*;
use beni::{IntoValue, Value};

#[test]
fn aset_and_aref_roundtrip_with_nil_for_an_absent_key() {
    let mrb = open_mrb();
    let hash = mrb.hash_new();

    hash.aset(
        &mrb,
        mrb.str_new(b"k").unwrap().as_value(),
        mrb.str_new(b"v").unwrap().as_value(),
    )
    .expect("assigning into a fresh hash succeeds");

    assert_eq!(
        hash.aref::<_, Value>(&mrb, mrb.str_new(b"k").unwrap().as_value())
            .expect("a present string key reads without raising")
            .to_string(&mrb),
        "v"
    );
    assert!(hash
        .aref::<_, Value>(&mrb, mrb.str_new(b"absent").unwrap().as_value())
        .expect("an absent string key reads without raising")
        .is_nil());
}

#[test]
fn keys_returns_the_typed_key_array() {
    let mrb = open_mrb();
    let hash = mrb.hash_new();

    hash.aset(
        &mrb,
        mrb.str_new(b"k").unwrap().as_value(),
        mrb.str_new(b"v").unwrap().as_value(),
    )
    .expect("assigning into a fresh hash succeeds");
    let keys = hash.keys(&mrb).unwrap();

    assert_eq!(
        keys.entry::<Value>(&mrb, 0)
            .expect("the element reads")
            .to_string(&mrb),
        "k"
    );
    assert!(keys
        .entry::<Value>(&mrb, 1)
        .expect("the element reads")
        .is_nil());
}

#[test]
fn set_returns_frozen_receiver_as_err() {
    use beni::{Ccontext, Error, FromValue, RHash};

    let mrb = open_mrb();
    let mut cxt = Ccontext::new(&mrb).expect("allocating the context must succeed");
    cxt.filename(c"frozen_hash.rb");

    // A frozen Hash still carries the Hash tag, so the downcast holds,
    // but assigning into it raises FrozenError — which protect catches
    // into Err rather than long-jumping.
    let frozen = RHash::from_value(
        cxt.load_nstring(b"{}.freeze")
            .expect("the test source must compile and run"),
    )
    .expect("a frozen Hash literal is Hash-tagged");
    assert!(matches!(
        frozen.aset(
            &mrb,
            mrb.str_new(b"k").unwrap().as_value(),
            mrb.str_new(b"v").unwrap().as_value()
        ),
        Err(Error::Exception(_))
    ));
}

#[test]
fn keyed_operations_return_a_raising_key_as_err() {
    use beni::{Ccontext, Error};

    let mrb = open_mrb();
    let mut cxt = Ccontext::new(&mrb).expect("allocating the context must succeed");
    cxt.filename(c"raising_key.rb");

    // mruby locates a key by dispatching its `hash` and `eql?`; a key
    // that raises in both drives every keyed operation through the
    // dispatch protect must catch rather than long-jump. A seeded
    // entry forces the comparison to run even on a small hash.
    let key = cxt.load_nstring::<beni::Value>(
        b"class BeniBoomKey; def hash; raise 'no'; end; def eql?(o); raise 'no'; end; end; BeniBoomKey.new",
    ).expect("the test source must compile and run");
    assert!(
        pending_exception(&mrb).is_nil(),
        "defining the key class must not raise"
    );

    let hash = mrb.hash_new();
    hash.aset(
        &mrb,
        mrb.str_new(b"seed").unwrap().as_value(),
        beni::value::qnil().as_value(),
    )
    .expect("seeding a plain key does not raise");

    let v = mrb.str_new(b"v").unwrap().as_value();
    assert!(matches!(hash.aset(&mrb, key, v), Err(Error::Exception(_))));
    assert!(matches!(
        hash.aref::<_, Value>(&mrb, key),
        Err(Error::Exception(_))
    ));
    assert!(matches!(hash.has_key(&mrb, key), Err(Error::Exception(_))));
    assert!(matches!(
        hash.lookup2::<_, _, Value>(&mrb, key, beni::value::qnil().as_value()),
        Err(Error::Exception(_))
    ));
    assert!(matches!(
        hash.delete::<_, Value>(&mrb, key),
        Err(Error::Exception(_))
    ));
}

#[test]
fn read_returns_a_raising_default_as_err() {
    use beni::{Ccontext, Error, FromValue, RHash};

    let mrb = open_mrb();
    let mut cxt = Ccontext::new(&mrb).expect("allocating the context must succeed");
    cxt.filename(c"raising_default.rb");

    // A hash whose default block raises turns an absent-key read into
    // a raise protect must catch — the default path a read takes and
    // fetch does not.
    let hash = RHash::from_value(
        cxt.load_nstring(b"Hash.new { raise 'no' }")
            .expect("the test source must compile and run"),
    )
    .expect("a Hash is Hash-tagged");
    assert!(
        pending_exception(&mrb).is_nil(),
        "building the hash must not raise"
    );

    assert!(matches!(
        hash.aref::<_, Value>(&mrb, mrb.str_new(b"absent").unwrap().as_value()),
        Err(Error::Exception(_))
    ));
}

#[test]
fn values_size_and_emptiness_read_the_structure() {
    let mrb = open_mrb();
    let hash = mrb.hash_new();
    assert!(hash.is_empty());
    assert_eq!(hash.len(), 0);

    hash.aset(
        &mrb,
        mrb.str_new(b"k").unwrap().as_value(),
        mrb.str_new(b"v").unwrap().as_value(),
    )
    .expect("set succeeds");

    assert_eq!(hash.len(), 1);
    assert!(!hash.is_empty());
    assert_eq!(
        hash.values(&mrb)
            .unwrap()
            .entry::<Value>(&mrb, 0)
            .expect("the element reads")
            .to_string(&mrb),
        "v"
    );
}

#[test]
fn has_key_and_lookup2_read_by_key() {
    let mrb = open_mrb();
    let hash = mrb.hash_new();
    let k = mrb.str_new(b"k").unwrap().as_value();
    hash.aset(&mrb, k, mrb.str_new(b"v").unwrap().as_value())
        .expect("set succeeds");

    assert!(hash.has_key(&mrb, k).expect("key test succeeds"));
    assert!(!hash
        .has_key(&mrb, mrb.str_new(b"absent").unwrap().as_value())
        .expect("key test succeeds"));

    assert_eq!(
        hash.lookup2::<_, _, Value>(&mrb, k, mrb.str_new(b"def").unwrap().as_value())
            .expect("fetch succeeds")
            .to_string(&mrb),
        "v"
    );
    // An absent key returns the supplied default, not an error.
    assert_eq!(
        hash.lookup2::<_, _, Value>(
            &mrb,
            mrb.str_new(b"absent").unwrap().as_value(),
            mrb.str_new(b"def").unwrap().as_value(),
        )
        .expect("fetch succeeds")
        .to_string(&mrb),
        "def"
    );
}

#[test]
fn delete_removes_and_update_merges() {
    let mrb = open_mrb();
    let hash = mrb.hash_new();
    let k = mrb.str_new(b"k").unwrap().as_value();
    hash.aset(&mrb, k, mrb.str_new(b"v").unwrap().as_value())
        .expect("set succeeds");

    assert_eq!(
        hash.delete::<_, Value>(&mrb, k)
            .expect("delete succeeds")
            .to_string(&mrb),
        "v"
    );
    assert!(hash.is_empty());

    let other = mrb.hash_new();
    other
        .aset(
            &mrb,
            mrb.str_new(b"a").unwrap().as_value(),
            mrb.str_new(b"1").unwrap().as_value(),
        )
        .expect("set succeeds");
    hash.update(&mrb, other).expect("update succeeds");
    assert_eq!(
        hash.aref::<_, Value>(&mrb, mrb.str_new(b"a").unwrap().as_value())
            .expect("a present string key reads without raising")
            .to_string(&mrb),
        "1"
    );
}

#[test]
fn clear_empties_the_hash() {
    let mrb = open_mrb();
    let hash = mrb.hash_new();
    hash.aset(
        &mrb,
        mrb.str_new(b"k").unwrap().as_value(),
        mrb.str_new(b"v").unwrap().as_value(),
    )
    .expect("set succeeds");
    assert!(!hash.is_empty());

    hash.clear(&mrb).expect("clear succeeds");
    assert!(hash.is_empty());
}

#[test]
fn clear_returns_frozen_receiver_as_err() {
    use beni::{Ccontext, Error, FromValue, RHash};

    let mrb = open_mrb();
    let mut cxt = Ccontext::new(&mrb).expect("allocating the context must succeed");
    cxt.filename(c"frozen_clear.rb");

    // clear checks frozen state before touching entries, so even a
    // populated frozen hash returns FrozenError as Err.
    let frozen = RHash::from_value(
        cxt.load_nstring(b"{a: 1}.freeze")
            .expect("the test source must compile and run"),
    )
    .expect("a frozen Hash literal is Hash-tagged");
    assert!(matches!(frozen.clear(&mrb), Err(Error::Exception(_))));
}

#[test]
fn dup_copies_independently() {
    let mrb = open_mrb();
    let hash = mrb.hash_new();
    hash.aset(
        &mrb,
        mrb.str_new(b"k").unwrap().as_value(),
        mrb.str_new(b"v").unwrap().as_value(),
    )
    .expect("set succeeds");

    let copy = hash.dup(&mrb);
    hash.delete::<_, Value>(&mrb, mrb.str_new(b"k").unwrap().as_value())
        .expect("delete succeeds");

    // Mutating the original leaves the dup untouched.
    assert!(hash.is_empty());
    assert_eq!(
        copy.aref::<_, Value>(&mrb, mrb.str_new(b"k").unwrap().as_value())
            .expect("a present string key reads without raising")
            .to_string(&mrb),
        "v"
    );
}

#[test]
fn delete_returns_frozen_receiver_as_err() {
    use beni::{Ccontext, Error, FromValue, RHash};

    let mrb = open_mrb();
    let mut cxt = Ccontext::new(&mrb).expect("allocating the context must succeed");
    cxt.filename(c"frozen_del.rb");

    // delete checks frozen state before touching entries, so even a
    // populated frozen hash returns FrozenError as Err.
    let frozen = RHash::from_value(
        cxt.load_nstring(b"{a: 1}.freeze")
            .expect("the test source must compile and run"),
    )
    .expect("a frozen Hash literal is Hash-tagged");
    assert!(matches!(
        frozen.delete::<_, Value>(&mrb, mrb.str_new(b"a").unwrap().as_value()),
        Err(Error::Exception(_))
    ));
}

#[test]
fn update_returns_frozen_receiver_as_err() {
    use beni::{Ccontext, Error, FromValue, RHash};

    let mrb = open_mrb();
    let mut cxt = Ccontext::new(&mrb).expect("allocating the context must succeed");
    cxt.filename(c"frozen_update.rb");

    // merge checks frozen state before folding entries, so merging
    // into a frozen hash returns FrozenError as Err.
    let frozen = RHash::from_value(
        cxt.load_nstring(b"{a: 1}.freeze")
            .expect("the test source must compile and run"),
    )
    .expect("a frozen Hash literal is Hash-tagged");
    let other = mrb.hash_new();
    other
        .aset(
            &mrb,
            mrb.str_new(b"b").unwrap().as_value(),
            mrb.str_new(b"2").unwrap().as_value(),
        )
        .expect("set succeeds");
    assert!(matches!(
        frozen.update(&mrb, other),
        Err(Error::Exception(_))
    ));
}

fn abc_hash(mrb: &beni::Mrb) -> beni::RHash {
    let hash = mrb.hash_new();
    for (key, val) in [(b"a", 1i32), (b"b", 2), (b"c", 3)] {
        hash.aset(
            mrb,
            mrb.str_new(key).unwrap().as_value(),
            val.into_value(mrb),
        )
        .expect("set succeeds");
    }
    hash
}

#[test]
fn foreach_hands_each_pair_converted_in_insertion_order() {
    use beni::ForEach;

    let mrb = open_mrb();
    let hash = abc_hash(&mrb);

    let mut seen = Vec::new();
    hash.foreach(&mrb, |key: String, val: i32| {
        seen.push((key, val));
        Ok(ForEach::Continue)
    })
    .expect("a read-only iteration does not raise");

    assert_eq!(
        seen,
        vec![
            ("a".to_owned(), 1),
            ("b".to_owned(), 2),
            ("c".to_owned(), 3)
        ]
    );
}

#[test]
fn foreach_stops_early_on_stop() {
    use beni::ForEach;

    let mrb = open_mrb();
    let hash = abc_hash(&mrb);

    let mut count = 0;
    hash.foreach(&mrb, |_: Value, _: Value| {
        count += 1;
        Ok(ForEach::Stop)
    })
    .expect("an early-stopping iteration does not raise");

    assert_eq!(count, 1);
}

#[test]
fn foreach_ends_with_a_conversion_or_closure_err() {
    use beni::{Error, ForEach};

    let mrb = open_mrb();
    let hash = abc_hash(&mrb);

    let mut visited = 0;
    let err = hash
        .foreach(&mrb, |_: i32, _: i32| {
            visited += 1;
            Ok(ForEach::Continue)
        })
        .expect_err("a String key does not convert to i32");
    assert_eq!(
        visited, 0,
        "the iteration ends at the pair that fails to convert"
    );
    assert_eq!(err.message(&mrb), "String cannot be converted to Integer");

    let mut visited = 0;
    let err = hash
        .foreach(&mrb, |_: Value, _: Value| -> Result<ForEach, Error> {
            visited += 1;
            Err(Error::Panic("stop here".to_owned()))
        })
        .expect_err("the closure's Err is returned");
    assert_eq!(visited, 1);
    assert!(matches!(err, Error::Panic(msg) if msg == "stop here"));
}

fn assert_hash_modified(mrb: &beni::Mrb, err: &beni::Error) {
    let beni::Error::Exception(exc) = err else {
        panic!("a pair-count change returns mruby's exception, got {err:?}");
    };
    assert_eq!(exc.classname(mrb), "RuntimeError");
    assert_eq!(err.message(mrb), "hash modified");
}

/// Hold an iteration whose visit changed the pair count to the running
/// release's `mrb_hash_foreach`: mruby 4.1 ends it with "hash modified",
/// while 4.0 lets it go on over the pairs it held. Returns whether the
/// iteration ended.
fn assert_count_change_result(mrb: &beni::Mrb, result: Result<(), beni::Error>) -> bool {
    if cfg!(mruby_lt_4_1) {
        result.expect("mruby 4.0's iteration lets a visit change the pair count");
        false
    } else {
        assert_hash_modified(mrb, &result.expect_err("mruby 4.1's iteration rejects it"));
        true
    }
}

#[test]
fn foreach_handles_a_visit_deleting_a_pair_ahead_as_the_release_does() {
    use beni::ForEach;

    let mrb = open_mrb();
    let hash = abc_hash(&mrb);

    let mut visited = 0;
    let result = hash.foreach(&mrb, |_: Value, _: Value| {
        visited += 1;
        hash.delete::<_, Value>(&mrb, mrb.str_new(b"c").unwrap().as_value())
            .expect("the mid-iteration delete itself does not raise");
        Ok(ForEach::Continue)
    });

    let ended = assert_count_change_result(&mrb, result);
    assert_eq!(visited, if ended { 1 } else { 3 });
}

#[test]
fn foreach_handles_a_visit_adding_a_pair_as_the_release_does() {
    use beni::ForEach;

    let mrb = open_mrb();
    let hash = abc_hash(&mrb);

    let mut visited = 0;
    let result = hash.foreach(&mrb, |_: Value, _: Value| {
        visited += 1;
        hash.aset(
            &mrb,
            mrb.str_new(b"d").unwrap().as_value(),
            4i32.into_value(&mrb),
        )
        .expect("the mid-iteration set itself does not raise");
        Ok(ForEach::Continue)
    });

    let ended = assert_count_change_result(&mrb, result);
    assert_eq!(visited, if ended { 1 } else { 3 });
}

/// An owned target whose conversion re-enters the VM to delete the pair
/// keyed `"c"` from the hash `$beni_iterated` names.
struct DeletingOnConvert;

impl beni::TryConvert for DeletingOnConvert {
    fn try_convert(val: Value, mrb: &beni::Mrb) -> Result<Self, beni::Error> {
        let mut cxt =
            beni::Ccontext::new(mrb).expect("allocating the compiler context must succeed");
        cxt.filename(c"deleting_on_convert.rb");
        cxt.load_nstring::<beni::Value>(b"$beni_iterated.delete('c')")
            .expect("the delete runs");
        i32::try_convert(val, mrb)?;
        Ok(Self)
    }
}

// SAFETY: a `DeletingOnConvert` holds nothing, so no `Value`.
unsafe impl beni::TryConvertOwned for DeletingOnConvert {}

#[test]
fn a_map_conversion_changing_the_pair_count_behaves_as_the_release_does() {
    let mrb = open_mrb();
    let hash = abc_hash(&mrb);
    mrb.gv_set(c"$beni_iterated", hash.as_value())
        .expect("binding the global succeeds");

    let result = hash
        .to_hash_map::<String, DeletingOnConvert>(&mrb)
        .map(|map| {
            assert_eq!(map.len(), 3, "the iteration converts every pair it held");
        });

    assert_count_change_result(&mrb, result);
}

#[test]
fn foreach_handles_a_visit_clearing_the_hash_as_the_release_does() {
    use beni::ForEach;

    let mrb = open_mrb();
    let hash = abc_hash(&mrb);

    let result = hash.foreach(&mrb, |_: Value, _: Value| {
        hash.clear(&mrb)
            .expect("the mid-iteration clear itself does not raise");
        Ok(ForEach::Continue)
    });

    assert_count_change_result(&mrb, result);
    let other = mrb.hash_new();
    other
        .aset(
            &mrb,
            mrb.str_new(b"x").unwrap().as_value(),
            9i32.into_value(&mrb),
        )
        .expect("the VM is usable after the iteration ends");
    assert_eq!(other.len(), 1);
}

#[test]
fn a_pair_count_change_on_a_stopping_visit_behaves_as_the_release_does() {
    use beni::ForEach;

    let mrb = open_mrb();
    let hash = abc_hash(&mrb);

    let result = hash.foreach(&mrb, |_: Value, _: Value| {
        hash.delete::<_, Value>(&mrb, mrb.str_new(b"c").unwrap().as_value())
            .expect("the mid-iteration delete itself does not raise");
        Ok(ForEach::Stop)
    });

    assert_count_change_result(&mrb, result);
}

#[test]
fn the_closures_own_err_or_panic_outranks_a_pair_count_change() {
    use beni::{Error, ForEach};

    let mrb = open_mrb();
    let hash = abc_hash(&mrb);
    let err = hash
        .foreach(&mrb, |_: Value, _: Value| -> Result<ForEach, Error> {
            hash.delete::<_, Value>(&mrb, mrb.str_new(b"c").unwrap().as_value())
                .expect("the mid-iteration delete itself does not raise");
            Err(Error::Panic("the closure's own".to_owned()))
        })
        .expect_err("the closure's Err is returned");
    assert!(matches!(err, Error::Panic(msg) if msg == "the closure's own"));

    let hash = abc_hash(&mrb);
    let err = hash
        .foreach(&mrb, |_: Value, _: Value| -> Result<ForEach, Error> {
            hash.delete::<_, Value>(&mrb, mrb.str_new(b"c").unwrap().as_value())
                .expect("the mid-iteration delete itself does not raise");
            panic!("boom after deleting");
        })
        .expect_err("the closure's panic is returned");
    assert!(matches!(err, Error::Panic(msg) if msg == "boom after deleting"));
}

#[test]
fn a_visit_swapping_pairs_hands_over_only_pairs_the_hash_held() {
    use beni::ForEach;

    let mrb = open_mrb();
    // Keys 0, 2, 3 behind the slot key 1 vacated: a visit that deletes
    // one pair and adds another keeps the count while the entries move
    // under the iteration.
    let hash = mrb.hash_new();
    for key in 0..4i32 {
        hash.aset(&mrb, key.into_value(&mrb), key.into_value(&mrb))
            .expect("set succeeds");
    }
    hash.delete::<_, Value>(&mrb, 1i32.into_value(&mrb))
        .expect("delete succeeds");

    let held = [0, 2, 3, 100];
    let mut seen = Vec::new();
    let result = hash.foreach(&mrb, |key: i32, _: Value| {
        seen.push(key);
        if seen.len() == 2 {
            hash.delete::<_, Value>(&mrb, 3i32.into_value(&mrb))
                .expect("the mid-iteration delete itself does not raise");
            hash.aset(&mrb, 100i32.into_value(&mrb), 0i32.into_value(&mrb))
                .expect("the mid-iteration set itself does not raise");
        }
        Ok(ForEach::Continue)
    });

    if let Err(err) = &result {
        assert_hash_modified(&mrb, err);
    }
    assert!(
        seen.iter().all(|key| held.contains(key)),
        "every pair handed over was held during the iteration: {seen:?}"
    );
}

/// How far an iteration over a three-pair hash grows the arena when its
/// closure creates `per_visit` strings on each visit and, when `fails`,
/// ends the iteration on the first visit with an exception.
fn arena_growth_of_iteration(per_visit: usize, fails: bool) -> core::ffi::c_int {
    use beni::ForEach;

    let mrb = open_mrb();
    let hash = abc_hash(&mrb);
    // SAFETY: `mrb` is alive; the read only loads the arena index.
    let before = unsafe { beni::sys::mrb_gc_arena_save_func(mrb.as_ptr()) };
    let result = hash.foreach(&mrb, |_: Value, _: Value| {
        for _ in 0..per_visit {
            mrb.str_new(b"made in the visit").unwrap();
        }
        if fails {
            let class = mrb
                .exc_get(c"RuntimeError")
                .expect("RuntimeError is defined");
            return Err(beni::Error::new(&mrb, class, "from the visit"));
        }
        Ok(ForEach::Continue)
    });
    assert_eq!(result.is_err(), fails);
    // SAFETY: as above.
    let after = unsafe { beni::sys::mrb_gc_arena_save_func(mrb.as_ptr()) };
    after - before
}

#[test]
fn a_visits_own_values_do_not_outlast_the_iteration() {
    assert_eq!(
        arena_growth_of_iteration(8, false),
        arena_growth_of_iteration(0, false)
    );
    assert_eq!(
        arena_growth_of_iteration(8, true),
        arena_growth_of_iteration(0, true)
    );
}

#[test]
fn an_exception_a_visit_returns_stays_held_past_the_iteration() {
    assert_eq!(
        arena_growth_of_iteration(8, true),
        arena_growth_of_iteration(0, false) + 1,
        "the iteration keeps exactly the exception it returns"
    );
}

#[test]
fn foreach_returns_a_closure_panic_as_err() {
    use beni::Error;

    let mrb = open_mrb();
    let hash = abc_hash(&mrb);

    let visited = std::cell::Cell::new(0u32);
    let err = hash
        .foreach(&mrb, |_: Value, _: Value| -> Result<beni::ForEach, Error> {
            visited.set(visited.get() + 1);
            panic!("boom in foreach closure");
        })
        .expect_err("the closure panic returns an Err");

    assert!(matches!(err, Error::Panic(msg) if msg == "boom in foreach closure"));
    assert_eq!(visited.get(), 1, "the iteration stopped at the first pair");
    assert_eq!(hash.len(), 3, "the VM survives the caught panic");
}

#[test]
fn aref_runs_the_default_where_lookup2_returns_the_one_given() {
    let mrb = open_mrb();
    let hash = beni::RHash::from_value(
        mrb.eval::<beni::Value>("Hash.new('fallback')")
            .expect("the hash builds"),
    )
    .expect("a Hash");
    hash.aset(&mrb, "k", 1)
        .expect("assigning a Rust key succeeds");

    assert_eq!(hash.aref::<_, i32>(&mrb, "k").expect("present"), 1);
    assert_eq!(
        hash.aref::<_, String>(&mrb, "absent").expect("the default"),
        "fallback"
    );
    assert_eq!(
        hash.lookup2::<_, _, i32>(&mrb, "absent", 0).expect("given"),
        0
    );
    assert!(hash.aref::<_, i32>(&mrb, "absent").is_err());
}

#[test]
fn delete_and_key_test_take_rust_keys_and_return_the_type_named() {
    let mrb = open_mrb();
    let hash = mrb.hash_new();
    hash.aset(&mrb, "k", 42i32).expect("assign succeeds");

    assert!(hash.has_key(&mrb, "k").expect("the key test runs"));
    assert_eq!(
        hash.delete::<_, i64>(&mrb, "k").expect("the value reads"),
        42
    );
    assert!(!hash.has_key(&mrb, "k").expect("the key test runs"));
    assert_eq!(
        hash.delete::<_, Option<i64>>(&mrb, "k").expect("nil reads"),
        None
    );
}
