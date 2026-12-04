use crate::support::open_mrb;
use beni::debug::TraceArg;
use beni::prelude::*;
use beni::{Ccontext, DumpOptions, Error, Id, Mrb, Proc, TryConvert, Value};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

/// Run `source` under the file name the tests read back.
fn run(mrb: &Mrb, source: &str) -> Result<Value, Error> {
    Ccontext::new(mrb)
        .expect("allocating the compile context must succeed")
        .filename(c"debug_test.rb")
        .load_nstring(source.as_bytes())
}

fn id(mrb: &Mrb, name: &str) -> Id {
    mrb.intern(name.as_bytes()).expect("a short name interns")
}

// Counts its own drops, so a test can see when the interpreter let go.
struct Tracked(Arc<AtomicUsize>);

impl Drop for Tracked {
    fn drop(&mut self) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
}

fn yield_to(mrb: &Mrb, _self: Value, block: Option<Proc>) -> Result<Value, Error> {
    block.expect("the test passes a block").call(mrb, ())
}

#[test]
fn the_hook_reads_each_line_and_the_file_running_it() {
    let mut mrb = open_mrb();
    let seen = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&seen);
    mrb.set_code_fetch_hook(move |arg: TraceArg<'_>| {
        let place = (
            arg.path().map(|path| path.into_owned()),
            arg.lineno().map(|line| line.get()),
        );
        sink.lock().unwrap().push(place);
    });

    run(&mrb, "a = 1\nb = 2\nc = a + b\n").expect("the source runs");

    let seen = seen.lock().unwrap();
    for line in 1..=3 {
        assert!(
            seen.contains(&(Some("debug_test.rb".to_owned()), Some(line))),
            "the hook runs before line {line}"
        );
    }
}

#[test]
fn bytecode_dumped_without_its_lines_has_no_place_and_no_locals() {
    let mut mrb = open_mrb();
    let bytes = Ccontext::new(&mrb)
        .expect("allocating the compile context must succeed")
        .filename(c"debug_test.rb")
        .compile(b"a = 1\nb = a + 1\n")
        .expect("the source compiles")
        .dump(&mrb, DumpOptions::default())
        .expect("a compiled proc dumps");
    let seen = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&seen);
    mrb.set_code_fetch_hook(move |arg: TraceArg<'_>| {
        let locals = arg
            .debug_inspector()
            .frame_local_variables(0)
            .map_or(0, |locals| locals.len());
        sink.lock()
            .unwrap()
            .push((arg.path().is_some(), arg.lineno().is_some(), locals));
    });

    // SAFETY: the bytes are the dump this interpreter just produced.
    unsafe { mrb.load_irep::<beni::Value>(&bytes) }.expect("the bytecode runs");

    let seen = seen.lock().unwrap();
    assert!(!seen.is_empty(), "the hook runs");
    assert!(
        seen.iter().all(|&place| place == (false, false, 0)),
        "{seen:?}"
    );
}

#[test]
fn a_removed_hook_is_called_no_more() {
    let mut mrb = open_mrb();
    let calls = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&calls);
    mrb.set_code_fetch_hook(move |_| {
        counter.fetch_add(1, Ordering::SeqCst);
    });
    run(&mrb, "1 + 1").expect("the source runs");
    let before = calls.load(Ordering::SeqCst);
    assert!(before > 0, "an installed hook is called");

    mrb.remove_code_fetch_hook();
    run(&mrb, "1 + 1").expect("the source runs");

    assert_eq!(calls.load(Ordering::SeqCst), before);
}

#[test]
fn installing_a_hook_drops_the_one_before_and_closing_drops_the_last() {
    let mut mrb = open_mrb();
    let drops = Arc::new(AtomicUsize::new(0));
    let first = Tracked(Arc::clone(&drops));
    mrb.set_code_fetch_hook(move |_| {
        let _ = &first;
    });
    let second = Tracked(Arc::clone(&drops));
    mrb.set_code_fetch_hook(move |_| {
        let _ = &second;
    });
    assert_eq!(
        drops.load(Ordering::SeqCst),
        1,
        "the replaced hook is dropped"
    );

    drop(mrb);

    assert_eq!(
        drops.load(Ordering::SeqCst),
        2,
        "closing drops the installed hook"
    );
}

/// What a hook saw of the frames at one instruction.
#[derive(Debug, Default)]
struct Frames {
    running_method: Option<Id>,
    caller_method: Option<Id>,
    caller_path: Option<String>,
    caller_line: Option<usize>,
    running_depth: Option<usize>,
    caller_depth: Option<usize>,
    outermost_method: Option<Id>,
    past_outermost: Option<usize>,
    locals: Vec<(Id, Option<i32>)>,
}

/// Run `source` with a hook that records the frames once, at the first
/// instruction of `line`.
fn frames_at(mrb: &mut Mrb, source: &str, line: usize) -> Frames {
    let recorded = Arc::new(Mutex::new(None));
    let sink = Arc::clone(&recorded);
    mrb.set_code_fetch_hook(move |arg: TraceArg<'_>| {
        let mut sink = sink.lock().unwrap();
        if sink.is_some() || arg.lineno().map(|l| l.get()) != Some(line) {
            return;
        }
        let frames = arg.debug_inspector();
        let running_depth = frames.frame_depth(0);
        *sink = Some(Frames {
            running_method: arg.method_id(),
            caller_method: frames.frame_method_id(1),
            caller_path: frames.frame_path(1).map(|path| path.into_owned()),
            caller_line: frames.frame_lineno(1).map(|line| line.get()),
            running_depth,
            caller_depth: frames.frame_depth(1),
            outermost_method: running_depth.and_then(|depth| frames.frame_method_id(depth)),
            past_outermost: running_depth.and_then(|depth| frames.frame_depth(depth + 1)),
            locals: frames
                .frame_local_variables(0)
                .expect("the running frame exists")
                .into_iter()
                .map(|(name, value)| {
                    let small = beni::Fixnum::from_value(value).map(|n| n.to_i64());
                    (name, small.and_then(|n| i32::try_from(n).ok()))
                })
                .collect(),
        });
    });
    run(mrb, source).expect("the source runs");
    mrb.remove_code_fetch_hook();
    let frames = recorded.lock().unwrap().take();
    frames.expect("the hook reached the line")
}

#[test]
fn the_inspector_walks_from_the_running_frame_to_its_callers() {
    let mut mrb = open_mrb();
    let (inner, outer, x) = (id(&mrb, "inner"), id(&mrb, "outer"), id(&mrb, "x"));
    let source = "def inner\n  x = 5\n  x + 1\nend\ndef outer\n  inner\n  9\nend\nouter\n";

    let frames = frames_at(&mut mrb, source, 3);

    assert_eq!(frames.running_method, Some(inner));
    assert_eq!(frames.caller_method, Some(outer));
    assert_eq!(frames.caller_path.as_deref(), Some("debug_test.rb"));
    assert_eq!(
        frames.caller_line,
        Some(6),
        "a caller stands at its pending call"
    );
    assert_eq!(
        frames.running_depth,
        frames.caller_depth.map(|depth| depth + 1)
    );
    assert_eq!(
        frames.outermost_method, None,
        "the outermost frame is the top level"
    );
    assert_eq!(frames.past_outermost, None);
    assert_eq!(frames.locals, vec![(x, Some(5))]);
}

fn define_yield_to(mrb: &Mrb) {
    mrb.class_object()
        .define_method(mrb, c"yield_to", beni::method!(yield_to, 0, &))
        .expect("registering the method succeeds");
}

#[test]
fn a_frame_running_rust_has_no_place_and_no_locals() {
    let mut mrb = open_mrb();
    define_yield_to(&mrb);
    let (yield_to, y) = (id(&mrb, "yield_to"), id(&mrb, "y"));
    let source = "yield_to do\n  y = 7\n  y\nend\n";

    let frames = frames_at(&mut mrb, source, 3);

    assert_eq!(frames.caller_method, Some(yield_to));
    assert_eq!(frames.caller_path, None);
    assert_eq!(frames.caller_line, None);
    assert_eq!(
        frames.locals,
        vec![(y, Some(7))],
        "the block reads its own locals"
    );
}

#[test]
fn a_block_lists_its_own_variables_then_its_enclosing_scopes() {
    let mut mrb = open_mrb();
    define_yield_to(&mrb);
    let (a, b, c) = (id(&mrb, "a"), id(&mrb, "b"), id(&mrb, "c"));
    let source = "def m(a)\n  b = 2\n  yield_to do\n    c = 3\n    c\n  end\nend\nm(1)\n";

    let frames = frames_at(&mut mrb, source, 5);

    assert_eq!(
        frames.locals,
        vec![(c, Some(3)), (a, Some(1)), (b, Some(2))]
    );
}

#[test]
fn an_inner_variable_hides_an_outer_one_of_the_same_name() {
    let mut mrb = open_mrb();
    define_yield_to(&mrb);
    let x = id(&mrb, "x");
    let source = "def m\n  x = 1\n  yield_to do |x|\n    x\n  end\nend\nm\n";

    let frames = frames_at(&mut mrb, source, 4);

    assert_eq!(
        frames.locals,
        vec![(x, None)],
        "the block's own `x`, given no argument"
    );
}

#[test]
fn the_walk_stops_where_a_scope_starts() {
    let mut mrb = open_mrb();
    let q = id(&mrb, "q");
    let source =
        "class C\n  o = 1\n  define_method(:h) do\n    q = 6\n    q\n  end\nend\nC.new.h\n";

    let frames = frames_at(&mut mrb, source, 5);

    assert_eq!(
        frames.locals,
        vec![(q, Some(6))],
        "a block a method was defined from starts a scope"
    );
}

#[test]
fn an_anonymous_parameter_names_no_variable() {
    let mut mrb = open_mrb();
    let z = id(&mrb, "z");
    let source = "def f(*, **, &)\n  z = 3\n  z\nend\nf(1, k: 2)\n";

    let frames = frames_at(&mut mrb, source, 3);

    assert_eq!(frames.locals, vec![(z, Some(3))]);
}

#[test]
fn an_err_at_the_first_instruction_of_a_rescued_range_is_rescued() {
    let mut mrb = open_mrb();
    let raised = Arc::new(AtomicUsize::new(0));
    let once = Arc::clone(&raised);
    mrb.set_code_fetch_hook(move |arg: TraceArg<'_>| {
        if arg.lineno().map(|l| l.get()) == Some(2) && once.fetch_add(1, Ordering::SeqCst) == 0 {
            return Err(Error::Panic("stopped by the hook".to_owned()));
        }
        Ok(())
    });

    let rescued = run(&mrb, "r = begin\n  1\nrescue => e\n  e.message\nend\nr\n")
        .expect("the running code rescues the raise");

    assert_eq!(
        String::try_convert(rescued, &mrb).ok().as_deref(),
        Some("stopped by the hook")
    );
}

#[test]
fn a_panic_in_the_hook_is_raised_in_place_of_the_instruction() {
    let mut mrb = open_mrb();
    let raised = Arc::new(AtomicUsize::new(0));
    let once = Arc::clone(&raised);
    mrb.set_code_fetch_hook(move |arg: TraceArg<'_>| {
        if arg.lineno().map(|l| l.get()) == Some(2) && once.fetch_add(1, Ordering::SeqCst) == 0 {
            panic!("the hook panicked");
        }
    });

    let rescued = run(&mrb, "r = begin\n  1\nrescue => e\n  e.message\nend\nr\n")
        .expect("the running code rescues the raise");

    let message = String::try_convert(rescued, &mrb).expect("the rescue answers the message");
    assert!(message.contains("the hook panicked"), "{message}");
}

#[test]
fn a_raise_from_the_hook_is_backtraced_to_the_instruction_it_replaced() {
    let mut mrb = open_mrb();
    let raised = Arc::new(AtomicUsize::new(0));
    let once = Arc::clone(&raised);
    mrb.set_code_fetch_hook(move |arg: TraceArg<'_>| {
        if arg.lineno().map(|l| l.get()) == Some(3) && once.fetch_add(1, Ordering::SeqCst) == 0 {
            return Err(Error::Panic("stopped by the hook".to_owned()));
        }
        Ok(())
    });

    let escaped =
        run(&mrb, "a = 1\nb = a + 1\nc = b + 1\n").expect_err("nothing rescues the raise");

    let backtrace = escaped.backtrace(&mrb);
    assert!(backtrace[0].ends_with("debug_test.rb:3"), "{backtrace:?}");
}

#[test]
fn an_err_at_a_methods_first_instruction_lands_there() {
    let mut mrb = open_mrb();
    let entered = id(&mrb, "entered");
    let read = Arc::new(Mutex::new(None));
    let sink = Arc::clone(&read);
    mrb.set_code_fetch_hook(move |arg: TraceArg<'_>| {
        let mut sink = sink.lock().unwrap();
        if sink.is_some() || arg.method_id() != Some(entered) {
            return Ok(());
        }
        let frames = arg.debug_inspector();
        *sink = Some((
            arg.lineno().map(|line| line.get()),
            frames.frame_lineno(0).map(|line| line.get()),
            frames.frame_path(0).map(|path| path.into_owned()),
        ));
        Err(Error::Panic("stopped on entry".to_owned()))
    });

    let escaped = run(&mrb, "a = 1\ndef entered\n  2\nend\nentered\n")
        .expect_err("nothing rescues the raise");

    let (line, running_line, running_path) = read.lock().unwrap().take().expect("the hook ran");
    let line = line.expect("the method carries lines");
    assert_eq!(
        running_line,
        Some(line),
        "frame 0 reads the instruction about to run"
    );
    assert_eq!(running_path.as_deref(), Some("debug_test.rb"));
    let backtrace = escaped.backtrace(&mrb);
    assert_eq!(backtrace[0], format!("debug_test.rb:{line}:in entered"));
}

#[test]
fn the_hook_views_copy_as_magnuss_do() {
    fn copied<T: Copy>() {}
    copied::<beni::debug::TraceArg<'static>>();
    copied::<beni::debug::DebugInspector<'static>>();
}

/// Run `source` with a hook that answers `read` once, at the first
/// instruction of `line`.
fn read_at<T: Send + 'static>(
    mrb: &mut Mrb,
    source: &str,
    line: usize,
    read: impl Fn(TraceArg<'_>) -> T + Send + 'static,
) -> T {
    let recorded = Arc::new(Mutex::new(None));
    let sink = Arc::clone(&recorded);
    mrb.set_code_fetch_hook(move |arg: TraceArg<'_>| {
        let mut sink = sink.lock().unwrap();
        if sink.is_none() && arg.lineno().map(|l| l.get()) == Some(line) {
            *sink = Some(read(arg));
        }
    });
    run(mrb, source).expect("the source runs");
    mrb.remove_code_fetch_hook();
    let read = recorded.lock().unwrap().take();
    read.expect("the hook reached the line")
}

/// A class or module read as whether it is a module and its identity.
fn kind_and_id(class: Option<beni::ClassOrModule>) -> Option<(bool, i64)> {
    class.map(|class| {
        (
            matches!(class, beni::ClassOrModule::Module(_)),
            class.as_value().object_id(),
        )
    })
}

fn object_id(mrb: &Mrb, source: &str) -> i64 {
    run(mrb, source).expect("the source runs").object_id()
}

#[test]
fn the_hook_reads_self_and_the_class_defining_the_method() {
    let mut mrb = open_mrb();
    let source = "class Greeter\n  def hello\n    1\n  end\nend\n$g = Greeter.new\n$g.hello\n";

    let (running, caller, defined, caller_defined) = read_at(&mut mrb, source, 3, |arg| {
        let frames = arg.debug_inspector();
        (
            arg.tracearg_self().object_id(),
            frames.frame_self_get(1).map(|v| v.object_id()),
            kind_and_id(arg.defined_class()),
            kind_and_id(frames.frame_class_get(1)),
        )
    });

    assert_eq!(running, object_id(&mrb, "$g"));
    assert_eq!(caller, Some(object_id(&mrb, "self")));
    assert_eq!(defined, Some((false, object_id(&mrb, "Greeter"))));
    assert_eq!(caller_defined, None, "the top level has no defining class");
}

#[test]
fn a_module_method_answers_its_module_and_a_prepended_class_itself() {
    let source = "module Helper\n  def help\n    2\n  end\nend\nmodule Loud\nend\n\
                  class Shout\n  prepend Loud\n  include Helper\n  def say\n    3\n  end\nend\n\
                  s = Shout.new\ns.help\ns.say\n";
    let mut mrb = open_mrb();

    let help = read_at(&mut mrb, source, 3, |arg| kind_and_id(arg.defined_class()));
    let say = read_at(&mut mrb, source, 12, |arg| kind_and_id(arg.defined_class()));

    assert_eq!(help, Some((true, object_id(&mrb, "Helper"))));
    assert_eq!(say, Some((false, object_id(&mrb, "Shout"))));
}

#[test]
fn a_rust_frame_answers_the_module_its_method_was_found_in() {
    let mut mrb = open_mrb();
    let helper = mrb
        .define_module(c"BeniDebugHelper")
        .expect("defining the module succeeds");
    helper
        .define_method(&mrb, c"yield_to", beni::method!(yield_to, 0, &))
        .expect("registering the method succeeds");
    let source = "class Holder\n  include BeniDebugHelper\nend\nHolder.new.yield_to do\n  1\nend\n";

    let caller = read_at(&mut mrb, source, 5, |arg| {
        kind_and_id(arg.debug_inspector().frame_class_get(1))
    });

    assert_eq!(caller, Some((true, object_id(&mrb, "BeniDebugHelper"))));
}

#[test]
fn a_hook_in_a_fiber_reads_only_that_fibers_frames() {
    let mut mrb = open_mrb();
    let source = "def wrap\n  Fiber.new do\n    y = 3\n    y\n  end.resume\nend\nwrap\n";

    let (depth, past) = read_at(&mut mrb, source, 4, |arg| {
        let frames = arg.debug_inspector();
        (frames.frame_depth(0), frames.frame_depth(1))
    });

    assert_eq!(depth, Some(0), "the fiber's block is its outermost frame");
    assert_eq!(past, None, "the frames that resumed it are another fiber's");
}

#[test]
fn a_hook_tells_the_root_fiber_from_a_resumed_one() {
    let mut mrb = open_mrb();
    let source = "a = 1\nFiber.new do\n  y = 3\n  y\nend.resume\n";

    let at_top = read_at(&mut mrb, source, 1, |arg| {
        arg.debug_inspector().is_root_fiber()
    });
    let in_fiber = read_at(&mut mrb, source, 4, |arg| {
        arg.debug_inspector().is_root_fiber()
    });

    assert!(at_top, "the top level runs in the root fiber");
    assert!(!in_fiber, "the block runs in the fiber that resumed it");
}

#[test]
fn the_running_frames_line_is_the_instructions() {
    let mut mrb = open_mrb();
    let agree = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&agree);
    mrb.set_code_fetch_hook(move |arg: TraceArg<'_>| {
        let running = arg.debug_inspector().frame_lineno(0);
        sink.lock().unwrap().push(running == arg.lineno());
    });

    // A loop opens with a one-byte instruction on the loop's own line,
    // which the next line's instruction follows directly.
    let source = "a = 1\nb = [a, 2].map { |n| n * 2 }\nc = b.sum\n\
                  while a < 3\n  a += 1\nend\nwhile true\n  break\nend\n";
    run(&mrb, source).expect("the source runs");
    mrb.remove_code_fetch_hook();

    let agree = agree.lock().unwrap();
    assert!(!agree.is_empty());
    assert!(agree.iter().all(|&same| same));
}

/// Runs Ruby as the interpreter closes, as an embedder's exit handler may.
unsafe extern "C" fn run_ruby_on_close(mrb: *mut beni::sys::mrb_state) {
    // SAFETY: mruby calls an exit handler with its live state.
    unsafe { beni::sys::mrb_load_string(mrb, c"[1, 2].map { |n| n + 1 }".as_ptr()) };
}

#[test]
fn closing_calls_the_hook_for_nothing_the_close_runs() {
    let mut mrb = open_mrb();
    let calls = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&calls);
    mrb.set_code_fetch_hook(move |_: TraceArg<'_>| {
        counter.fetch_add(1, Ordering::SeqCst);
    });
    // SAFETY: `mrb` is live, and the handler runs only Ruby.
    unsafe { beni::sys::mrb_state_atexit(mrb.as_ptr(), Some(run_ruby_on_close)) };
    run(&mrb, "1 + 1").expect("the source runs");
    let before = calls.load(Ordering::SeqCst);

    drop(mrb);

    assert!(before > 0);
    assert_eq!(calls.load(Ordering::SeqCst), before);
}
