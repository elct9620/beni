use crate::support::open_mrb;
use crate::support::OwnedBytes;
use beni::prelude::*;
use beni::TryConvert;
use beni::{Error, FromValue, IntoValue, RArray};

#[test]
fn push_and_entry_roundtrip_through_a_live_array() {
    let mrb = open_mrb();
    let ary = mrb.ary_new();

    ary.push(&mrb, mrb.str_new(b"first").unwrap().as_value())
        .expect("push to a fresh array succeeds");
    ary.push(&mrb, mrb.str_new(b"second").unwrap().as_value())
        .expect("push to a fresh array succeeds");

    assert_eq!(
        ary.entry::<beni::Value>(&mrb, 0)
            .expect("the element reads")
            .to_string(&mrb),
        "first"
    );
    assert_eq!(
        ary.entry::<beni::Value>(&mrb, -1)
            .expect("the element reads")
            .to_string(&mrb),
        "second"
    );
}

#[test]
fn entry_reads_nil_past_the_configured_width() {
    let mrb = open_mrb();
    let ary = mrb.ary_new();
    ary.push(&mrb, 1i32.into_value(&mrb))
        .expect("push to a fresh array succeeds");

    let past = ary
        .entry::<beni::Value>(&mrb, isize::MAX)
        .expect("the element reads");

    assert!(past.is_nil());
}

#[test]
fn entry_is_nil_out_of_range_in_both_directions() {
    let mrb = open_mrb();
    let ary = mrb.ary_new();

    ary.push(&mrb, mrb.str_new(b"only").unwrap().as_value())
        .expect("push to a fresh array succeeds");

    assert!(ary
        .entry::<beni::Value>(&mrb, 1)
        .expect("the element reads")
        .is_nil());
    assert!(ary
        .entry::<beni::Value>(&mrb, -2)
        .expect("the element reads")
        .is_nil());
    // An index beyond the archive's `mrb_int` width is out of
    // range by definition — same nil contract, no truncation.
    assert!(ary
        .entry::<beni::Value>(&mrb, isize::MAX)
        .expect("the element reads")
        .is_nil());
    assert!(ary
        .entry::<beni::Value>(&mrb, isize::MIN)
        .expect("the element reads")
        .is_nil());
}

#[test]
fn store_writes_grows_and_counts_from_the_tail() {
    let mrb = open_mrb();
    let ary = mrb.ary_new();

    // Writing past the end grows the array, filling the gap with nil.
    ary.store(&mrb, 2, mrb.str_new(b"two").unwrap().as_value())
        .expect("an in-range store succeeds");
    assert_eq!(ary.len(), 3);
    assert!(ary
        .entry::<beni::Value>(&mrb, 0)
        .expect("the element reads")
        .is_nil());
    assert!(ary
        .entry::<beni::Value>(&mrb, 1)
        .expect("the element reads")
        .is_nil());
    assert_eq!(
        ary.entry::<beni::Value>(&mrb, 2)
            .expect("the element reads")
            .to_string(&mrb),
        "two"
    );

    // A negative index counts from the tail.
    ary.store(&mrb, -1, mrb.str_new(b"last").unwrap().as_value())
        .expect("a negative in-range store succeeds");
    assert_eq!(
        ary.entry::<beni::Value>(&mrb, 2)
            .expect("the element reads")
            .to_string(&mrb),
        "last"
    );
}

#[test]
fn store_out_of_range_index_surfaces_err() {
    let mrb = open_mrb();
    let ary = mrb.ary_new();
    ary.push(&mrb, mrb.str_new(b"only").unwrap().as_value())
        .expect("push to a fresh array succeeds");

    // A negative index reaching past the beginning raises IndexError.
    assert!(matches!(
        ary.store(&mrb, -5, mrb.str_new(b"x").unwrap().as_value()),
        Err(Error::Exception(_))
    ));
    // An index beyond the archive's `mrb_int` width saturates to the
    // nearer bound, so mruby's own range check rejects it on the side
    // it lies on, rather than a truncated index hitting the wrong slot.
    let Err(too_large) = ary.store(&mrb, isize::MAX, mrb.str_new(b"x").unwrap().as_value()) else {
        panic!("no array holds a slot at isize::MAX");
    };
    assert_eq!(too_large.message(&mrb), "index too big");
    let Err(too_small) = ary.store(&mrb, isize::MIN, mrb.str_new(b"x").unwrap().as_value()) else {
        panic!("no array holds a slot at isize::MIN");
    };
    assert!(too_small.message(&mrb).ends_with("out of array"));
}

#[test]
fn len_and_is_empty_track_the_element_count() {
    let mrb = open_mrb();
    let ary = mrb.ary_new();

    assert_eq!(ary.len(), 0);
    assert!(ary.is_empty());

    ary.push(&mrb, mrb.str_new(b"a").unwrap().as_value())
        .expect("push to a fresh array succeeds");
    ary.push(&mrb, mrb.str_new(b"b").unwrap().as_value())
        .expect("push to a fresh array succeeds");

    assert_eq!(ary.len(), 2);
    assert!(!ary.is_empty());
}

#[test]
fn push_surfaces_frozen_receiver_as_err() {
    use beni::{Ccontext, FromValue, RArray};

    let mrb = open_mrb();
    let mut cxt = Ccontext::new(&mrb).expect("allocating the context must succeed");
    cxt.filename(c"frozen_ary.rb");

    // A frozen Array still carries the Array tag, so the downcast
    // holds, but pushing to it raises FrozenError — which protect
    // catches into Err rather than long-jumping.
    let frozen = RArray::from_value(
        cxt.load_nstring(b"[].freeze")
            .expect("the test source must compile and run"),
    )
    .expect("a frozen Array literal is Array-tagged");
    assert!(matches!(
        frozen.push(&mrb, mrb.str_new(b"x").unwrap().as_value()),
        Err(Error::Exception(_))
    ));
}

#[test]
fn pop_and_shift_remove_from_each_end() {
    let mrb = open_mrb();
    let ary = mrb.ary_new();
    ary.push(&mrb, mrb.str_new(b"a").unwrap().as_value())
        .expect("push succeeds");
    ary.push(&mrb, mrb.str_new(b"b").unwrap().as_value())
        .expect("push succeeds");

    assert_eq!(
        ary.pop::<beni::Value>(&mrb)
            .expect("pop succeeds")
            .to_string(&mrb),
        "b"
    );
    assert_eq!(
        ary.shift::<beni::Value>(&mrb)
            .expect("shift succeeds")
            .to_string(&mrb),
        "a"
    );
    // Draining past empty yields nil, not an error.
    assert!(ary
        .pop::<beni::Value>(&mrb)
        .expect("pop on empty succeeds")
        .is_nil());
    assert!(ary
        .shift::<beni::Value>(&mrb)
        .expect("shift on empty succeeds")
        .is_nil());
}

#[test]
fn unshift_prepends_and_concat_extends() {
    let mrb = open_mrb();
    let ary = mrb.ary_new();
    ary.push(&mrb, mrb.str_new(b"mid").unwrap().as_value())
        .expect("push succeeds");
    ary.unshift(&mrb, mrb.str_new(b"head").unwrap().as_value())
        .expect("unshift succeeds");

    let tail = mrb.ary_new();
    tail.push(&mrb, mrb.str_new(b"tail").unwrap().as_value())
        .expect("push succeeds");
    ary.concat(&mrb, tail).expect("concat succeeds");

    assert_eq!(
        ary.entry::<beni::Value>(&mrb, 0)
            .expect("the element reads")
            .to_string(&mrb),
        "head"
    );
    assert_eq!(
        ary.entry::<beni::Value>(&mrb, 1)
            .expect("the element reads")
            .to_string(&mrb),
        "mid"
    );
    assert_eq!(
        ary.entry::<beni::Value>(&mrb, 2)
            .expect("the element reads")
            .to_string(&mrb),
        "tail"
    );
}

#[test]
fn clear_empties_and_dup_copies_independently() {
    let mrb = open_mrb();
    let ary = mrb.ary_new();
    ary.push(&mrb, mrb.str_new(b"x").unwrap().as_value())
        .expect("push succeeds");

    let copy = ary.dup(&mrb);
    ary.clear(&mrb).expect("clear succeeds");

    // clear emptied the original; dup is an independent array.
    assert!(ary.is_empty());
    assert_eq!(copy.len(), 1);
    assert_eq!(
        copy.entry::<beni::Value>(&mrb, 0)
            .expect("the element reads")
            .to_string(&mrb),
        "x"
    );
}

#[test]
fn replace_swaps_the_whole_contents_in_place() {
    let mrb = open_mrb();
    let ary = mrb.ary_new();
    ary.push(&mrb, 1i32.into_value(&mrb))
        .expect("push succeeds");
    ary.push(&mrb, 2i32.into_value(&mrb))
        .expect("push succeeds");

    let other = mrb.ary_new();
    for n in [3, 4, 5] {
        other
            .push(&mrb, i32::into_value(n, &mrb))
            .expect("push succeeds");
    }

    ary.replace(&mrb, other).expect("replace succeeds");

    // The receiver now holds a copy of other's elements, in place.
    assert_eq!(ary.len(), 3);
    assert_eq!(
        ary.entry::<beni::Value>(&mrb, 0)
            .expect("the element reads")
            .to_string(&mrb),
        "3"
    );
    assert_eq!(
        ary.entry::<beni::Value>(&mrb, 1)
            .expect("the element reads")
            .to_string(&mrb),
        "4"
    );
    assert_eq!(
        ary.entry::<beni::Value>(&mrb, 2)
            .expect("the element reads")
            .to_string(&mrb),
        "5"
    );
}

#[test]
fn resize_grows_with_nil_and_truncates() {
    let mrb = open_mrb();
    let ary = mrb.ary_new();
    ary.push(&mrb, mrb.str_new(b"a").unwrap().as_value())
        .expect("push succeeds");

    // Growing past the current length fills the new slots with nil.
    ary.resize(&mrb, 3).expect("grow succeeds");
    assert_eq!(ary.len(), 3);
    assert_eq!(
        ary.entry::<beni::Value>(&mrb, 0)
            .expect("the element reads")
            .to_string(&mrb),
        "a"
    );
    assert!(ary
        .entry::<beni::Value>(&mrb, 1)
        .expect("the element reads")
        .is_nil());
    assert!(ary
        .entry::<beni::Value>(&mrb, 2)
        .expect("the element reads")
        .is_nil());

    // Truncating drops the tail.
    ary.resize(&mrb, 1).expect("truncate succeeds");
    assert_eq!(ary.len(), 1);
    assert_eq!(
        ary.entry::<beni::Value>(&mrb, 0)
            .expect("the element reads")
            .to_string(&mrb),
        "a"
    );
}

#[test]
fn splice_inserts_replaces_and_deletes_in_place() {
    let mrb = open_mrb();
    let ary = mrb.ary_new();
    for n in [1, 2, 3] {
        ary.push(&mrb, i32::into_value(n, &mrb))
            .expect("push succeeds");
    }

    // A zero-length splice inserts the replacement's elements without
    // removing any: [1,2,3] -> [1,10,11,2,3].
    let ins = mrb.ary_new();
    for n in [10, 11] {
        ins.push(&mrb, i32::into_value(n, &mrb))
            .expect("push succeeds");
    }
    ary.splice(&mrb, 1, 0, ins.as_value())
        .expect("a zero-length splice succeeds");
    assert_eq!(ary.len(), 5);
    assert_eq!(
        ary.entry::<beni::Value>(&mrb, 1)
            .expect("the element reads")
            .to_string(&mrb),
        "10"
    );
    assert_eq!(
        ary.entry::<beni::Value>(&mrb, 2)
            .expect("the element reads")
            .to_string(&mrb),
        "11"
    );

    // A non-array replacement is inserted as the single element it is,
    // replacing the run in place: [1,10,11,2,3] -> [1,10,99,2,3].
    ary.splice(&mrb, 2, 1, 99i32.into_value(&mrb))
        .expect("an in-place single-element replace succeeds");
    assert_eq!(ary.len(), 5);
    assert_eq!(
        ary.entry::<beni::Value>(&mrb, 2)
            .expect("the element reads")
            .to_string(&mrb),
        "99"
    );

    // Replacing with fewer elements than removed shrinks the array;
    // an empty replacement deletes outright: removing the two slots at
    // index 2 leaves [1,10,3].
    ary.splice(&mrb, 2, 2, mrb.ary_new().as_value())
        .expect("a shrinking delete-and-replace succeeds");
    assert_eq!(ary.len(), 3);
    assert_eq!(
        ary.entry::<beni::Value>(&mrb, 0)
            .expect("the element reads")
            .to_string(&mrb),
        "1"
    );
    assert_eq!(
        ary.entry::<beni::Value>(&mrb, 1)
            .expect("the element reads")
            .to_string(&mrb),
        "10"
    );
    assert_eq!(
        ary.entry::<beni::Value>(&mrb, 2)
            .expect("the element reads")
            .to_string(&mrb),
        "3"
    );

    // A len overshooting the tail removes only the run that exists.
    ary.splice(&mrb, 2, 100, mrb.ary_new().as_value())
        .expect("an over-long len truncates to the tail");
    assert_eq!(ary.len(), 2);
    assert_eq!(
        ary.entry::<beni::Value>(&mrb, 1)
            .expect("the element reads")
            .to_string(&mrb),
        "10"
    );

    // A Rust value converts as the replacement: a Vec splices in as an
    // Array does.
    ary.splice(&mrb, 1, 0, vec![7i32, 8])
        .expect("a converted replacement splices in");
    let got: Vec<i32> = Vec::try_convert(ary.as_value(), &mrb).expect("the array converts");
    assert_eq!(got, [1, 7, 8, 10]);
}

#[test]
fn splice_surfaces_raising_edges_as_err() {
    use beni::{Ccontext, FromValue, RArray};

    let mrb = open_mrb();
    let ary = mrb.ary_new();
    ary.push(&mrb, 1i32.into_value(&mrb))
        .expect("push succeeds");

    // A head reaching past the beginning raises IndexError.
    assert!(matches!(
        ary.splice(&mrb, -5, 0, mrb.ary_new().as_value()),
        Err(Error::Exception(_))
    ));
    // A head and len that together pass the maximum array size raise.
    assert!(matches!(
        ary.splice(&mrb, 0, usize::MAX, mrb.ary_new().as_value()),
        Err(Error::Exception(_))
    ));
    // A head beyond the archive's mrb_int width saturates so mruby's
    // own range check rejects it as out of array, rather than a
    // truncated index hitting the wrong slot.
    assert!(matches!(
        ary.splice(&mrb, isize::MAX, 0, mrb.ary_new().as_value()),
        Err(Error::Exception(_))
    ));

    // A frozen receiver raises FrozenError before any work — splice
    // routes through mrb_ary_modify like the other mutators.
    let mut cxt = Ccontext::new(&mrb).expect("allocating the context must succeed");
    cxt.filename(c"frozen_splice.rb");
    let frozen = RArray::from_value(
        cxt.load_nstring(b"[1].freeze")
            .expect("the test source must compile and run"),
    )
    .expect("a frozen Array literal is Array-tagged");
    assert!(matches!(
        frozen.splice(&mrb, 0, 1, mrb.ary_new().as_value()),
        Err(Error::Exception(_))
    ));
}

#[test]
#[cfg(all(target_pointer_width = "64", not(mrb_int64)))]
fn splice_saturates_an_out_of_width_len_rather_than_wrapping() {
    // An out-of-width len is only representable when `usize` is wider
    // than `mrb_int`, i.e. a 32-bit `mrb_int` on a 64-bit target. Under
    // a 64-bit `mrb_int` the saturation premise is vacuous and the case
    // is left out rather than asserted on a width it cannot reach.

    let mrb = open_mrb();
    let ary = mrb.ary_new();
    ary.push(&mrb, 1i32.into_value(&mrb))
        .expect("push succeeds");

    // A truncating cast would wrap 0x1_0000_0001 to the len 1 and delete
    // the element. Saturating to the upper bound keeps it past the
    // maximum array size, so mruby rejects the run and nothing moves.
    assert!(matches!(
        ary.splice(&mrb, 0, 0x1_0000_0001, mrb.ary_new().as_value()),
        Err(Error::Exception(_))
    ));
    assert_eq!(ary.len(), 1);
}

#[test]
fn join_renders_elements_with_a_separator() {
    let mrb = open_mrb();
    let ary = mrb.ary_new();
    ary.push(&mrb, 1i32.into_value(&mrb))
        .expect("push succeeds");
    ary.push(&mrb, 2i32.into_value(&mrb))
        .expect("push succeeds");
    ary.push(&mrb, 3i32.into_value(&mrb))
        .expect("push succeeds");

    // Each element's to_s runs and the separator sits between adjacent
    // renderings.
    let joined = ary
        .join(&mrb, mrb.str_new(b",").unwrap())
        .expect("join with a separator succeeds");
    assert_eq!(joined.owned_bytes(&mrb), b"1,2,3".to_vec());

    // A Rust string separator converts into a String; an empty one
    // concatenates the renderings with nothing between.
    let glued = ary
        .join(&mrb, "")
        .expect("join with an empty separator succeeds");
    assert_eq!(glued.owned_bytes(&mrb), b"123".to_vec());
}

#[test]
fn join_surfaces_a_raising_element_to_s_as_err() {
    use beni::{Ccontext, FromValue, RArray};

    let mrb = open_mrb();
    let mut cxt = Ccontext::new(&mrb).expect("allocating the context must succeed");
    cxt.filename(c"join_raise.rb");

    // An element whose to_s raises long-jumps out of mrb_ary_join;
    // protect catches it into Err rather than unwinding across FFI.
    let ary = RArray::from_value(
        cxt.load_nstring(b"o = Object.new; def o.to_s; raise 'boom'; end; [o]")
            .expect("the test source must compile and run"),
    )
    .expect("an Array literal is Array-tagged");
    assert!(matches!(ary.join(&mrb, ""), Err(Error::Exception(_))));
}

/// Run `source`, which leaves an Array, and join it with `","`.
fn join_from_ruby(source: &[u8]) -> (beni::Mrb, Result<Vec<u8>, String>) {
    use beni::Ccontext;

    let mrb = open_mrb();
    let mut cxt = Ccontext::new(&mrb).expect("allocating the context must succeed");
    cxt.filename(c"join_source.rb");
    let ary = RArray::from_value(cxt.load_nstring(source).expect("the source runs"))
        .expect("the source leaves an Array");
    let joined = ary
        .join(&mrb, ",")
        .map(|s| s.owned_bytes(&mrb))
        .map_err(|err| err.message(&mrb));
    drop(cxt);
    (mrb, joined)
}

#[test]
fn join_behaves_as_rubys_own_array_join() {
    use beni::Ccontext;

    let source: &[u8] = br#"
        s = Object.new; def s.to_str; "str"; end
        a = Object.new; def a.to_ary; [7, [8]]; end
        o = Object.new; def o.to_s; "obj"; end
        $beni_joined = [1, nil, :sym, 2.5, "x", [3, [4, []], s], a, o]
    "#;
    let (mrb, joined) = join_from_ruby(source);
    let cxt = Ccontext::new(&mrb).expect("allocating the context must succeed");
    let expected = beni::RString::from_value(
        cxt.load_nstring(b"$beni_joined.join(',')")
            .expect("Ruby's join runs"),
    )
    .expect("join returns a String");
    assert_eq!(
        joined.expect("the join succeeds"),
        expected.owned_bytes(&mrb)
    );
}

#[test]
fn join_rejects_a_recursive_array() {
    let (_mrb, joined) = join_from_ruby(b"a = [1]; a << [2, a]; a");
    assert_eq!(
        joined.expect_err("a recursive array is rejected"),
        "recursive array join"
    );
}

#[test]
fn join_holds_an_array_an_element_drops() {
    // The element's to_s takes the inner array out of the outer one and
    // collects, while the iteration is still inside the inner array.
    let source: &[u8] = br#"
        class DropsInner
          def initialize(outer); @outer = outer; end
          def to_s
            @outer[0] = nil
            GC.start
            $junk = Array.new(2000) { |i| [i, "j#{i}"] }
            "E"
          end
        end
        outer = []
        inner = Array.new(20) { |i| "e#{i}" }
        inner[0] = DropsInner.new(outer)
        outer << inner << "tail"
        inner = nil
        outer
    "#;
    let (_mrb, joined) = join_from_ruby(source);
    let expected: String = std::iter::once("E".to_owned())
        .chain((1..20).map(|i| format!("e{i}")))
        .chain(std::iter::once("tail".to_owned()))
        .collect::<Vec<_>>()
        .join(",");
    assert_eq!(joined.expect("the join succeeds"), expected.into_bytes());
}

#[test]
fn join_holds_an_array_an_element_adds_and_then_drops() {
    // One element's to_s puts a new array in a slot the iteration has yet to
    // reach; an element of that array takes it back out and collects.
    let source: &[u8] = br#"
        class DropsSlot
          def initialize(outer); @outer = outer; end
          def to_s
            @outer[1] = nil
            GC.start
            $junk = Array.new(2000) { |i| [i, "j#{i}"] }
            "D"
          end
        end
        class AddsSlot
          def initialize(outer); @outer = outer; end
          def to_s
            @outer[1] = [DropsSlot.new(@outer)] + Array.new(20) { |i| "n#{i}" }
            "A"
          end
        end
        outer = []
        outer << AddsSlot.new(outer) << nil
        outer
    "#;
    let (_mrb, joined) = join_from_ruby(source);
    let expected: String = ["A".to_owned(), "D".to_owned()]
        .into_iter()
        .chain((0..20).map(|i| format!("n{i}")))
        .collect::<Vec<_>>()
        .join(",");
    assert_eq!(joined.expect("the join succeeds"), expected.into_bytes());
}

#[test]
fn pop_surfaces_frozen_receiver_as_err() {
    use beni::{Ccontext, FromValue, RArray};

    let mrb = open_mrb();
    let mut cxt = Ccontext::new(&mrb).expect("allocating the context must succeed");
    cxt.filename(c"frozen_pop.rb");

    // pop checks frozen state before touching the elements, so even a
    // populated frozen array surfaces FrozenError as Err.
    let frozen = RArray::from_value(
        cxt.load_nstring(b"[1].freeze")
            .expect("the test source must compile and run"),
    )
    .expect("a frozen Array literal is Array-tagged");
    assert!(matches!(
        frozen.pop::<beni::Value>(&mrb),
        Err(Error::Exception(_))
    ));
}

#[test]
fn remaining_mutators_surface_frozen_receiver_as_err() {
    use beni::{Ccontext, FromValue, RArray};

    let mrb = open_mrb();
    let mut cxt = Ccontext::new(&mrb).expect("allocating the context must succeed");
    cxt.filename(c"frozen_ary_mut.rb");

    // Every mutator routes through mrb_ary_modify, which raises
    // FrozenError on a frozen receiver — protect catches each into Err.
    // push and pop are pinned separately; this covers the rest.
    let frozen = RArray::from_value(
        cxt.load_nstring(b"[1].freeze")
            .expect("the test source must compile and run"),
    )
    .expect("a frozen Array literal is Array-tagged");
    let other = mrb.ary_new();

    assert!(matches!(
        frozen.unshift(&mrb, mrb.str_new(b"x").unwrap().as_value()),
        Err(Error::Exception(_))
    ));
    assert!(matches!(
        frozen.concat(&mrb, other),
        Err(Error::Exception(_))
    ));
    assert!(matches!(
        frozen.replace(&mrb, other),
        Err(Error::Exception(_))
    ));
    assert!(matches!(
        frozen.shift::<beni::Value>(&mrb),
        Err(Error::Exception(_))
    ));
    assert!(matches!(frozen.clear(&mrb), Err(Error::Exception(_))));
    assert!(matches!(frozen.resize(&mrb, 5), Err(Error::Exception(_))));
    // An in-range indexed write reaches the frozen check too, not just
    // the out-of-range path pinned above.
    assert!(matches!(
        frozen.store(&mrb, 0, mrb.str_new(b"x").unwrap().as_value()),
        Err(Error::Exception(_))
    ));
}

#[test]
fn iter_visits_nothing_for_an_empty_array() {
    let mrb = open_mrb();
    let ary = mrb.ary_new();

    // A length-0 iteration yields no elements at all.
    assert_eq!(ary.iter(&mrb).count(), 0);
}

#[test]
fn iter_visits_elements_first_to_last() {
    let mrb = open_mrb();
    let ary = mrb.ary_new();
    for n in [1, 2, 3] {
        ary.push(&mrb, i32::into_value(n, &mrb))
            .expect("push succeeds");
    }

    // The count is exact up front (ExactSizeIterator), and the iteration
    // reads the slots from the first to the last in order.
    assert_eq!(ary.iter(&mrb).len(), 3);
    let rendered: Vec<String> = ary.iter(&mrb).map(|v| v.to_string(&mrb)).collect();
    assert_eq!(rendered, ["1", "2", "3"]);
}

#[test]
fn iter_fixes_the_length_so_a_shrink_reads_nil_past_the_new_end() {
    let mrb = open_mrb();
    let ary = mrb.ary_new();
    for n in [1, 2, 3] {
        ary.push(&mrb, i32::into_value(n, &mrb))
            .expect("push succeeds");
    }

    // The iteration fixes its length at 3 when it begins. Shrinking the array
    // to one element mid-iteration does not shorten the iteration: the first
    // slot reads its live value, and the two positions the array no longer
    // reaches read nil. Re-reading the length each step would instead have
    // stopped after the single live element.
    let mut iter = ary.iter(&mrb);
    assert_eq!(
        iter.next()
            .expect("the first slot is visited")
            .to_string(&mrb),
        "1"
    );

    ary.pop::<beni::Value>(&mrb).expect("pop succeeds");
    ary.pop::<beni::Value>(&mrb).expect("pop succeeds");
    assert_eq!(ary.len(), 1);

    assert!(iter
        .next()
        .expect("the second slot is still visited")
        .is_nil());
    assert!(iter
        .next()
        .expect("the third slot is still visited")
        .is_nil());
    assert!(iter.next().is_none());
}

#[test]
fn iter_does_not_visit_elements_appended_after_it_begins() {
    let mrb = open_mrb();
    let ary = mrb.ary_new();
    ary.push(&mrb, 1i32.into_value(&mrb))
        .expect("push succeeds");

    // The iteration fixes its length at 1 when it begins. Growing the array
    // mid-iteration does not lengthen the iteration: it ends after the one
    // element present at the start, never reaching the appended tail.
    let mut iter = ary.iter(&mrb);
    assert_eq!(
        iter.next()
            .expect("the first slot is visited")
            .to_string(&mrb),
        "1"
    );

    for n in [2, 3] {
        ary.push(&mrb, i32::into_value(n, &mrb))
            .expect("push succeeds");
    }
    assert_eq!(ary.len(), 3);

    assert!(iter.next().is_none());
}

#[test]
fn iter_reads_a_slot_changed_mid_iteration_as_its_current_value() {
    let mrb = open_mrb();
    let ary = mrb.ary_new();
    for n in [1, 2, 3] {
        ary.push(&mrb, i32::into_value(n, &mrb))
            .expect("push succeeds");
    }

    // The iteration reads each slot live, not from a snapshot taken at the
    // start. Overwriting a not-yet-visited slot mid-iteration therefore
    // surfaces its current value when the iteration reaches it — a content
    // snapshot would instead yield the value the slot held at the start.
    let mut iter = ary.iter(&mrb);
    assert_eq!(
        iter.next()
            .expect("the first slot is visited")
            .to_string(&mrb),
        "1"
    );

    ary.store(&mrb, 2, mrb.str_new(b"changed").unwrap().as_value())
        .expect("an in-range store succeeds");

    assert_eq!(
        iter.next()
            .expect("the second slot is visited")
            .to_string(&mrb),
        "2"
    );
    assert_eq!(
        iter.next()
            .expect("the third slot is visited")
            .to_string(&mrb),
        "changed"
    );
    assert!(iter.next().is_none());
}

#[test]
fn a_borrowed_slice_views_the_elements_in_place() {
    let mrb = open_mrb();
    let small = mrb.eval::<beni::Value>("[1, :two, 'three']").unwrap();
    let large = mrb.eval::<beni::Value>("(1..20).to_a").unwrap();
    let empty = mrb.ary_new();
    let small = RArray::from_value(small).unwrap();
    let large = RArray::from_value(large).unwrap();

    // SAFETY: no mruby call runs while each slice is read.
    let (small_view, large_view, empty_view) = unsafe {
        (
            small.as_slice(&mrb).to_vec(),
            large.as_slice(&mrb).to_vec(),
            empty.as_slice(&mrb).len(),
        )
    };

    let rendered: Vec<String> = small_view.iter().map(|v| v.inspect(&mrb)).collect();
    assert_eq!(rendered, ["1", ":two", "\"three\""]);
    assert_eq!(
        large_view
            .iter()
            .filter_map(|v| i32::try_convert(*v, &mrb).ok())
            .sum::<i32>(),
        210
    );
    assert_eq!(empty_view, 0);
}

#[test]
fn elements_go_in_from_rust_values_and_come_out_as_the_type_named() {
    let mrb = open_mrb();
    let ary = mrb.ary_new();

    ary.push(&mrb, 1i32).expect("push succeeds");
    ary.push(&mrb, "two").expect("push succeeds");
    ary.unshift(&mrb, 0i32).expect("unshift succeeds");
    ary.store(&mrb, 3, true).expect("store succeeds");

    assert_eq!(ary.entry::<i64>(&mrb, 1).expect("an Integer reads"), 1);
    assert_eq!(ary.entry::<String>(&mrb, 2).expect("a String reads"), "two");
    let mismatch = ary
        .entry::<i64>(&mrb, 2)
        .expect_err("a String is no Integer");
    let Error::Exception(exc) = mismatch else {
        panic!("the mismatch must surface an exception, got {mismatch}");
    };
    assert_eq!(exc.classname(&mrb), "TypeError");
    assert!(ary.pop::<bool>(&mrb).expect("a boolean pops"));
    assert_eq!(ary.shift::<i64>(&mrb).expect("an Integer shifts"), 0);
    assert_eq!(ary.len(), 2);
}

#[test]
fn join_takes_any_string_separator() {
    let mrb = open_mrb();
    let ary = RArray::from_value(mrb.eval::<beni::Value>("[1, 2]").expect("the literal runs"))
        .expect("an Array literal is Array-tagged");
    for joined in [
        ary.join(&mrb, String::from("-")),
        ary.join(&mrb, c"-"),
        ary.join(&mrb, std::ffi::CString::new("-").expect("no NUL")),
        ary.join(&mrb, std::path::Path::new("-")),
    ] {
        assert_eq!(
            joined.expect("join succeeds").owned_bytes(&mrb),
            b"1-2".to_vec()
        );
    }
}

#[test]
fn replace_with_itself_on_a_frozen_receiver_behaves_as_the_release_does() {
    let mrb = open_mrb();
    let ary = mrb.ary_new();
    ary.freeze(&mrb);

    // mruby 4.0's `mrb_ary_replace` returns before its frozen check when
    // the two arrays are one; 4.1 checks first.
    let replaced = ary.replace(&mrb, ary);

    if cfg!(mruby_lt_4_1) {
        replaced.expect("mruby 4.0 lets a self-replace through");
    } else {
        let err = replaced.expect_err("mruby 4.1 rejects a frozen receiver");
        let frozen_error = mrb.exc_get(c"FrozenError").expect("a core exception class");
        assert!(
            err.is_kind_of(&mrb, frozen_error),
            "got {}",
            err.message(&mrb)
        );
    }
}
