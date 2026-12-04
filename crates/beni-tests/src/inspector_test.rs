use crate::support::{open_mrb, sweep_lock, SWEEPING_INTERNS};
use beni::prelude::*;
use beni::TryConvert;
use beni::{Ccontext, Error, FromValue, IntoValue, Mrb, Proc, RArray, RString, Value};

/// Run `source` under a file name, so its code carries line numbers.
fn run(mrb: &Mrb, source: &str) -> Result<Value, Error> {
    Ccontext::new(mrb)
        .expect("allocating the compile context must succeed")
        .filename(c"inspector_test.rb")
        .load_nstring(source.as_bytes())
}

fn current_depth(mrb: &Mrb, _self: Value) -> Result<i32, Error> {
    Ok(mrb.debug_inspector_current_depth() as i32)
}

#[test]
fn the_current_depth_counts_every_frame_of_the_running_fiber() {
    let mrb = open_mrb();
    mrb.class_object()
        .define_method(&mrb, c"depth", beni::method!(current_depth, 0))
        .expect("registering the method succeeds");

    let top = run(&mrb, "depth").expect("the source runs");
    let nested = run(
        &mrb,
        "def foo\n  bar\nend\ndef bar\n  baz\nend\ndef baz\n  depth\nend\nfoo\n",
    )
    .expect("the source runs");

    assert_eq!(
        i32::try_convert(top, &mrb).ok(),
        Some(2),
        "the top level and `depth`"
    );
    assert_eq!(i32::try_convert(nested, &mrb).ok(), Some(5));
}

/// The line and method of the frame that called this method, read once
/// before and once after a call deep enough to move the frame stack.
fn caller_twice(mrb: &Mrb, _self: Value) -> Result<RArray, Error> {
    let read = mrb.debug_inspector_open(|frames| {
        let place = |frames: beni::debug::DebugInspector<'_>| {
            (
                frames.frame_lineno(1).map_or(0, |line| line.get() as i32),
                frames.frame_method_id(1),
            )
        };
        let before = place(frames);
        mrb.eval::<beni::Value>("def deep(n)\n  n == 0 ? 0 : deep(n - 1)\nend\ndeep(300)\n")?;
        let after = place(frames);
        let ary = mrb.ary_new();
        for (line, method) in [before, after] {
            ary.push(mrb, line.into_value(mrb))?;
            ary.push(
                mrb,
                method.expect("the caller runs a method").into_value(mrb),
            )?;
        }
        Ok::<_, Error>(ary)
    })?;
    Ok(RArray::from_value(read).expect("the closure answers an Array"))
}

#[test]
fn an_inspector_opened_from_rust_reads_its_callers_across_a_moved_frame_stack() {
    let mrb = open_mrb();
    mrb.class_object()
        .define_method(&mrb, c"caller_twice", beni::method!(caller_twice, 0))
        .expect("registering the method succeeds");

    let read =
        run(&mrb, "def outer\n  caller_twice\nend\nouter.inspect\n").expect("the source runs");

    assert_eq!(
        RString::from_value(read)
            .expect("inspect answers a String")
            .to_string(&mrb)
            .expect("renders"),
        "[2, :outer, 2, :outer]"
    );
}

/// Read the caller's local `x`, let the block drop the caller's
/// reference to it, collect, and answer whether the read value is
/// still a String. A collected object reads back with the free tag.
fn local_survives_its_reassignment(
    mrb: &Mrb,
    _self: Value,
    block: Option<Proc>,
) -> Result<Value, Error> {
    let x = mrb.intern(b"x").expect("a short name interns");
    mrb.debug_inspector_open(|frames| {
        let (_, local) = frames
            .frame_local_variables(1)
            .expect("the caller runs Ruby")
            .into_iter()
            .find(|&(name, _)| name == x)
            .expect("the caller declares `x`");
        block
            .expect("the test passes a block")
            .call::<_, beni::Value>(mrb, ())?;
        mrb.gc_start();
        Ok::<_, Error>(RString::from_value(local).is_some())
    })
}

#[test]
fn a_local_read_from_rust_stays_reachable_after_its_frame_lets_it_go() {
    let mrb = open_mrb();
    mrb.class_object()
        .define_method(
            &mrb,
            c"local_survives_its_reassignment",
            beni::method!(local_survives_its_reassignment, 0, &),
        )
        .expect("registering the method succeeds");

    let survived = run(
        &mrb,
        "def outer\n  x = 'read' * 64\n  local_survives_its_reassignment { x = nil }\nend\nouter\n",
    )
    .expect("the source runs");

    assert_eq!(bool::try_convert(survived, &mrb).ok(), Some(true));
}

/// The file names of the two frames beneath this method's, the first
/// read held across the second.
fn caller_paths(mrb: &Mrb, _self: Value) -> Result<RArray, Error> {
    let read = mrb.debug_inspector_open(|frames| {
        let first = frames.frame_path(1);
        let second = frames.frame_path(2);
        let ary = mrb.ary_new();
        for path in [first, second] {
            ary.push(mrb, path.as_deref().unwrap_or(""))?;
        }
        Ok::<_, Error>(ary)
    })?;
    Ok(RArray::from_value(read).expect("the closure answers an Array"))
}

#[test]
fn a_file_name_read_stays_as_read_after_the_next() {
    let mrb = open_mrb();
    mrb.class_object()
        .define_method(&mrb, c"caller_paths", beni::method!(caller_paths, 0))
        .expect("registering the method succeeds");
    // Names of up to four letters or digits pack into the symbol itself,
    // the case a name read unpacks into a shared buffer.
    Ccontext::new(&mrb)
        .expect("allocating the compile context must succeed")
        .filename(c"ab")
        .load_nstring::<beni::Value>(b"def first_file\n  caller_paths\nend\n")
        .expect("the definition runs");
    let read = Ccontext::new(&mrb)
        .expect("allocating the compile context must succeed")
        .filename(c"cd")
        .load_nstring(b"first_file\n")
        .expect("the call runs");

    let paths = RArray::from_value(read).expect("the method answers an Array");
    let paths: Vec<String> = paths.to_vec(&mrb).expect("both paths are Strings");
    assert_eq!(paths, ["ab", "cd"]);
}

/// The file name of the frame beneath this method's, read again after
/// Ruby code interns enough fresh symbols to run the symbol sweep.
fn caller_path_across_a_sweep(mrb: &Mrb, _self: Value) -> Result<RArray, Error> {
    let read = mrb.debug_inspector_open(|frames| {
        let read = frames.frame_path(1);
        mrb.eval::<Value>(&format!(
            "{SWEEPING_INTERNS}.times {{ |i| \"swept_#{{i}}\".to_sym }}"
        ))?;
        let ary = mrb.ary_new();
        ary.push(mrb, read.as_deref().unwrap_or(""))?;
        Ok::<_, Error>(ary)
    })?;
    Ok(RArray::from_value(read).expect("the closure answers an Array"))
}

#[test]
fn a_file_name_read_outlasts_a_symbol_sweep() {
    let _sweep = sweep_lock();
    let mrb = open_mrb();
    mrb.class_object()
        .define_method(
            &mrb,
            c"caller_path_across_a_sweep",
            beni::method!(caller_path_across_a_sweep, 0),
        )
        .expect("registering the method succeeds");
    // A name built at run time is a dynamic symbol the sweep may free,
    // where a literal in read-only data never is.
    let filename =
        std::ffi::CString::new(String::from("swept_file.rb")).expect("the name holds no NUL");

    let read = Ccontext::new(&mrb)
        .expect("allocating the compile context must succeed")
        .filename(&filename)
        .load_nstring(b"caller_path_across_a_sweep\n")
        .expect("the source runs");

    let read = RArray::from_value(read).expect("the method answers an Array");
    assert_eq!(
        read.entry::<String>(&mrb, 0).ok().as_deref(),
        Some("swept_file.rb")
    );
}

std::thread_local! {
    static CODE_KEYS: std::cell::RefCell<Vec<Option<beni::debug::Irep>>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

/// Record the code identity of this method's frame and the three beneath.
fn record_code_keys(mrb: &Mrb, _self: Value) -> Result<Value, Error> {
    mrb.debug_inspector_open(|frames| {
        CODE_KEYS.with_borrow_mut(|keys| keys.extend((0..4).map(|i| frames.frame_iseq_get(i))));
    })
}

fn define_record_code_keys(mrb: &Mrb) {
    mrb.class_object()
        .define_method(mrb, c"record_code_keys", beni::method!(record_code_keys, 0))
        .expect("registering the method succeeds");
}

#[test]
fn frames_running_the_same_code_answer_the_same_code_identity() {
    let mrb = open_mrb();
    define_record_code_keys(&mrb);

    run(
        &mrb,
        "def rec(n)\n  n == 0 ? record_code_keys : rec(n - 1)\nend\nrec(1)\n",
    )
    .expect("the source runs");

    let keys = CODE_KEYS.with_borrow_mut(std::mem::take);
    assert_eq!(
        keys[0], None,
        "the Rust method's frame runs no compiled code"
    );
    assert!(keys[1].is_some());
    assert_eq!(keys[1], keys[2], "both `rec` frames run its body");
    assert_ne!(keys[2], keys[3], "the top level is other code");
}

#[test]
fn blocks_compiled_from_different_files_answer_different_code_identities() {
    let mrb = open_mrb();
    define_record_code_keys(&mrb);
    for (file, global) in [(c"first.rb", "$first"), (c"second.rb", "$second")] {
        Ccontext::new(&mrb)
            .expect("allocating the compile context must succeed")
            .filename(file)
            .load_nstring::<beni::Value>(
                format!("{global} = proc {{ record_code_keys }}\n").as_bytes(),
            )
            .expect("the block is made");
    }

    run(&mrb, "$first.call\n$second.call\n").expect("the source runs");

    let keys = CODE_KEYS.with_borrow_mut(std::mem::take);
    let (first, second) = (keys[1], keys[5]);
    assert!(first.is_some() && second.is_some());
    let differ = std::thread::spawn(move || first != second)
        .join()
        .expect("the keys cross to another thread");
    assert!(differ);
}

#[test]
fn no_frames_are_found_with_no_ruby_call_running() {
    let mrb = open_mrb();
    run(&mrb, "def finished\n  1\nend\nfinished\n").expect("the source runs");

    assert_eq!(mrb.debug_inspector_current_depth(), 0);
    let read = mrb
        .debug_inspector_open(|frames| {
            frames.is_root_fiber()
                && (0..2).all(|index| {
                    frames.frame_depth(index).is_none()
                        && frames.frame_path(index).is_none()
                        && frames.frame_lineno(index).is_none()
                        && frames.frame_self_get(index).is_none()
                        && frames.frame_local_variables(index).is_none()
                })
        })
        .expect("the closure answers");
    assert_eq!(bool::try_convert(read, &mrb).ok(), Some(true));
}
