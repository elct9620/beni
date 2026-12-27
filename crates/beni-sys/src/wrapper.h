/*
 * wrapper.h — bindgen entry point for the beni-sys crate.
 *
 * Pulled in by `build.rs::run_bindgen` to expose the mruby C API
 * surface the `beni` wrapper builds on. The static inline wrappers
 * below are the crate's entire C surface, and bindgen's
 * `wrap_static_fns` emits a single static wrapper file from them.
 *
 * The `<stdbool.h>` and `<sys/select.h>` pre-includes are not used
 * by the mruby surface itself — they cover bindgen's `wrap_static_fns`
 * static wrapper file. bindgen emits a static wrapper for every `static inline`
 * function reached through the include tree, including wasi-libc
 * helpers like `FD_ISSET`; the generated file `#include`s
 * only this wrapper, so `bool` and `fd_set` must resolve here even
 * though the safe layer never calls those helpers. `<sys/select.h>`
 * is POSIX and has no Windows counterpart, and nothing on that
 * platform reaches a helper needing it.
 */

#include <stdbool.h>
#if !defined(_WIN32)
#include <sys/select.h>
#endif

#include <mruby.h>
#include <mruby/array.h>
#include <mruby/class.h>
#include <mruby/data.h>
#include <mruby/debug.h>
#include <mruby/dump.h>
#include <mruby/error.h>
#include <mruby/hash.h>
#include <mruby/irep.h>
#include <mruby/istruct.h>
#include <mruby/numeric.h>
#include <mruby/proc.h>
#include <mruby/range.h>
#include <mruby/string.h>
#include <mruby/value.h>
#include <mruby/variable.h>

/*
 * Static inline wrappers around mruby macros that lack a public
 * MRB_API / MRB_INLINE counterpart. bindgen's `wrap_static_fns`
 * picks these up and emits real extern symbols Rust can call, so
 * macro expansion stays inside the C compiler (which knows the
 * per-build word-box / string layout) rather than being mirrored
 * in Rust.
 */

/* Raw byte pointer into a String-tagged mrb_value. Counterpart to
 * the `RSTRING_PTR(s)` macro from <mruby/string.h>; the macro
 * branches between the embed buffer and the heap pointer based on
 * the RString header flags, which bindgen cannot read directly. */
static inline const char *
mrb_rstring_ptr_func(mrb_value s)
{
  return (const char *)RSTRING_PTR(s);
}

/* Byte length of a String-tagged mrb_value. Counterpart to
 * `RSTRING_LEN(s)`; same embed-vs-heap branch as `mrb_rstring_ptr_func`. */
static inline mrb_int
mrb_rstring_len_func(mrb_value s)
{
  return RSTRING_LEN(s);
}

/* Whether a String-tagged mrb_value is frozen. Counterpart to the
 * `mrb_frozen_p(o)` macro from <mruby/object.h>, a bitfield read
 * bindgen cannot expand. */
static inline mrb_bool
mrb_rstring_frozen_func(mrb_value s)
{
  return mrb_frozen_p(mrb_basic_ptr(s));
}

/* Whether the current call passed keywords: the field of the running
 * call info that `mrb_get_args` tests before folding a keyword hash
 * into the positionals (src/class.c) and `mrb_get_arg1` reads beside
 * them — the keyword count `nk` before mruby 4.1, the keyword flag `kw`
 * from it. A bitfield, so it is read in C. */
static inline mrb_bool
mrb_ci_keywords_given_func(mrb_state *mrb)
{
#if MRUBY_RELEASE_NO >= 40100
  return mrb->c->ci->kw;
#else
  return mrb->c->ci->nk > 0;
#endif
}

/* Element count of an Array-tagged mrb_value. Counterpart to the
 * `RARRAY_LEN(a)` macro from <mruby/array.h>, which branches between
 * the embedded-buffer length and the heap length on the RArray header
 * flags — the same embed-vs-heap branch as `mrb_rstring_len_func`, which
 * bindgen cannot read directly. */
static inline mrb_int
mrb_rarray_len_func(mrb_value a)
{
  return RARRAY_LEN(a);
}

/* Entry count of a Hash-tagged mrb_value. `mrb_hash_size` and
 * `mrb_hash_empty_p` read only the hash's own `size` field
 * (src/hash.c), which <mruby/hash.h> declares, so the count is read
 * here without the state those calls take. */
static inline mrb_int
mrb_rhash_size_func(mrb_value h)
{
  return (mrb_int)mrb_hash_ptr(h)->size;
}

/* Element pointer of an Array-tagged mrb_value. Counterpart to the
 * `RARRAY_PTR(a)` macro, which branches between the embedded buffer
 * and the heap pointer on the same header flags as `mrb_rarray_len_func`. */
static inline const mrb_value *
mrb_rarray_ptr_func(mrb_value a)
{
  return RARRAY_PTR(a);
}

/* Object pointer extractor from an object-tagged mrb_value.
 * Counterpart to the `mrb_obj_ptr(v)` macro in <mruby/value.h>,
 * which expands via `mrb_val_union(v).p`. Folding the union read
 * into a single C function sidesteps the wasm32 union-return ABI
 * mismatch bindgen's wrapper would otherwise hit. */
static inline struct RObject *
mrb_obj_ptr_func(mrb_value v)
{
  return mrb_obj_ptr(v);
}

/* Class pointer extractor from a class-tagged mrb_value.
 * Counterpart to the `mrb_class_ptr(v)` macro in <mruby/value.h>.
 * The pointer read depends on the boxing mode, so it must expand in
 * the C compiler — which sees the same defines libmruby.a was built
 * with — rather than being mirrored as a Rust-side word read. */
static inline struct RClass *
mrb_class_ptr_func(mrb_value v)
{
  return mrb_class_ptr(v);
}

/* Float unbox. Counterpart to the `mrb_float(o)` macro, whose
 * expansion differs per boxing mode (inline-rotated word, RFloat
 * heap read, NaN payload). Routing through the C compiler keeps the
 * unbox correct for whatever config libmruby.a was built with. */
static inline mrb_float
mrb_float_func(mrb_value v)
{
  return mrb_float(v);
}

/* Symbol unbox. Counterpart to the `mrb_symbol(o)` macro, whose
 * expansion differs per boxing mode (word-shifted payload vs. union
 * field). Routing through the C compiler keeps the unbox correct for
 * whatever config libmruby.a was built with. Pair with the
 * `mrb_symbol_value` MRB_INLINE (box direction), which needs no shim. */
static inline mrb_sym
mrb_symbol_func(mrb_value v)
{
  return mrb_symbol(v);
}

/* Type tag read. Counterpart to `mrb_type(o)`, an MRB_INLINE function
 * under word boxing and a field-read macro under no boxing, so reaching
 * it from Rust must go through the C compiler. */
static inline enum mrb_vtype
mrb_type_func(mrb_value v)
{
  return mrb_type(v);
}

/* Integer unbox. Counterpart to the `mrb_integer(o)` macro. Word boxing
 * expands it to its own `mrb_integer_func` MRB_INLINE; every other
 * boxing reads a field, so the same name is declared here for them. */
#if !defined(MRB_WORD_BOXING)
static inline mrb_int
mrb_integer_func(mrb_value v)
{
  return mrb_integer(v);
}
#endif

/* GC arena bracketing helpers. mruby exposes these as macros that
 * read / write `mrb->gc.arena_idx`; bindgen treats `mrb_gc` as
 * opaque, its size taken from clang (see `build.rs::run_bindgen`), so
 * reaching the field from Rust requires routing through the C
 * compiler. */
static inline int
mrb_gc_arena_save_func(mrb_state *mrb)
{
  return mrb_gc_arena_save(mrb);
}

static inline void
mrb_gc_arena_restore_func(mrb_state *mrb, int idx)
{
  mrb_gc_arena_restore(mrb, idx);
}

/* Lower the arena index to `idx`, leaving an index already below it in
 * place: an arena scope that ends after one opened before it must not
 * raise the index back over released slots. One call, so the check
 * costs no FFI call of its own. */
static inline void
mrb_gc_arena_release_func(mrb_state *mrb, int idx)
{
  if (idx < mrb_gc_arena_save(mrb)) {
    mrb_gc_arena_restore(mrb, idx);
  }
}

/* Turn collection off or on. `mrb->gc` is opaque to bindgen, as for the
 * arena helpers above, and mruby offers only Ruby's `GC.disable` and
 * `GC.enable`. Disabling returns whether it was off already, as CRuby's
 * `rb_gc_disable` does, so a caller can put back what it found. */
static inline mrb_bool
mrb_gc_disable_func(mrb_state *mrb)
{
  mrb_bool was_disabled = mrb->gc.disabled;
  mrb->gc.disabled = TRUE;
  return was_disabled;
}

static inline void
mrb_gc_enable_func(mrb_state *mrb)
{
  mrb->gc.disabled = FALSE;
}

/* `mrb_proc_new` is declared in <mruby/proc.h> without `MRB_API`,
 * so the `-fvisibility=default` workaround in `build.rs` does not
 * make bindgen pick it up. The static archive still resolves the
 * symbol at link time; wrap it in a `static inline` here so
 * bindgen's `wrap_static_fns` emits a wrapper Rust can call. */
static inline struct RProc *
mrb_proc_new_func(mrb_state *mrb, const mrb_irep *irep)
{
  return mrb_proc_new(mrb, irep);
}

/* `MRB_PROC_SET_TARGET_CLASS` is a macro: it picks the field by the
 * Proc's env flag and runs the write barrier, both of which must
 * resolve in the C compiler against the layout libmruby.a was built
 * with. */
static inline void
mrb_proc_set_target_class_func(mrb_state *mrb, struct RProc *p, struct RClass *tc)
{
  MRB_PROC_SET_TARGET_CLASS(p, tc);
}

/* The IREP a Proc carries, or NULL when a C function backs it and
 * there is none. `MRB_PROC_CFUNC_P` reads the flags bitfield and
 * `body` is a union, so both must resolve in the C compiler against
 * the layout libmruby.a was built with. Folding the guard into the
 * NULL result is what lets the caller ask once. */
static inline const mrb_irep *
mrb_proc_irep_func(mrb_value proc)
{
  struct RProc *p = (struct RProc *)mrb_obj_ptr(proc);
  if (MRB_PROC_CFUNC_P(p)) return NULL;
  return p->body.irep;
}

/* The IREP a call frame runs, or NULL when the frame runs a C function
 * or carries no proc — the test mruby's own backtrace applies to each
 * frame it walks (src/backtrace.c). The flags are a bitfield and `body`
 * a union, so both resolve in the C compiler as `mrb_proc_irep_func`
 * does. */
static inline const mrb_irep *
mrb_ci_irep_func(const mrb_callinfo *ci)
{
  const struct RProc *p = ci->proc;
  if (!p || MRB_PROC_CFUNC_P(p)) return NULL;
  return p->body.irep;
}

/* One step out of the scope `p` runs, as mruby's local-variable walk
 * takes it (`mrb_proc_local_variables` in src/proc.c,
 * `binding_local_variable_search` in mruby-binding): the enclosing
 * scope's proc, with `*env` set to the environment `p` captured from
 * it, or NULL where `p` starts a scope of its own or a C function backs
 * it. The flags are a bitfield, resolved in the C compiler as
 * `mrb_proc_irep_func` resolves them. */
static inline const struct RProc *
mrb_proc_enclosing_func(const struct RProc *p, struct REnv **env)
{
  if (!p || MRB_PROC_CFUNC_P(p) || MRB_PROC_SCOPE_P(p)) return NULL;
  *env = MRB_PROC_ENV(p);
  return p->upper;
}

/* How many values an environment holds, `self` among them. Counterpart
 * to the `MRB_ENV_LEN(e)` macro, which reads the flags bitfield. */
static inline mrb_int
mrb_env_len_func(const struct REnv *e)
{
  return MRB_ENV_LEN(e);
}

/* `mrb_dump_irep` is declared in <mruby/internal.h>, a header mruby
 * marks internal to the library and this wrapper does not include:
 * taking that header in whole would admit every declaration in it.
 * Declaring this one function is what admits it alone, for the
 * `Proc::dump` the beni crate builds on it. Signature copied from
 * (`mrb_dump_irep`, `vendor/mruby/include/mruby/internal.h`). */
int mrb_dump_irep(mrb_state *mrb, const mrb_irep *irep, uint8_t flags, uint8_t **bin, size_t *bin_size);

/* The arbitrary-width Integer conversions between a Bignum and a 64-bit
 * Rust integer, admitted from <mruby/internal.h> one at a time as
 * `mrb_dump_irep` is, for the `beni` crate's Integer reads and
 * constructions. mruby compiles them only into a bigint archive, so
 * they are declared under the same flag; under `MRB_INT64` the signed
 * read is a macro over the `mrb_int` form, which the `beni` crate
 * reaches through the published API instead. Signatures copied from
 * (`mrb_bint_new_uint64`, `mrb_bint_as_int64`, `mrb_bint_as_uint64`,
 * `mrb_bint_sign`, `vendor/mruby/include/mruby/internal.h`). */
#ifdef MRB_USE_BIGINT
#ifndef MRB_INT64
int64_t mrb_bint_as_int64(mrb_state *mrb, mrb_value x);
#endif
mrb_value mrb_bint_new_uint64(mrb_state *mrb, uint64_t x);
uint64_t mrb_bint_as_uint64(mrb_state *mrb, mrb_value x);
mrb_int mrb_bint_sign(mrb_state *mrb, mrb_value bint);
#endif

/* `mrb_nil_p(v)` expands differently across boxing configs
 * (word-box / NaN-box / no-box); reaching it from Rust must go
 * through the C compiler so we always read the layout libmruby.a
 * was built with. */
static inline mrb_bool
mrb_nil_p_func(mrb_value v)
{
  return mrb_nil_p(v);
}

/* `mrb_immediate_p(v)` expands differently across boxing configs
 * (word-box / NaN-box / no-box), so whether a Float counts as
 * immediate depends on the build; reaching it from Rust must go
 * through the C compiler to match libmruby.a's layout. */
static inline mrb_bool
mrb_immediate_p_func(mrb_value v)
{
  return mrb_immediate_p(v);
}

/* `mrb_undef_p(v)` expands via `mrb_type(v) == MRB_TT_UNDEF`; the tag
 * read depends on the boxing config, so reaching it from Rust must go
 * through the C compiler to match libmruby.a's layout. Tells an
 * `mrb_undef_value()` sentinel — e.g. the absent-variable result of
 * `mrb_iv_remove` — apart from a real value. */
static inline mrb_bool
mrb_undef_p_func(mrb_value v)
{
  return mrb_undef_p(v);
}

/* `mrb_true_p(v)` / `mrb_false_p(v)` expand per boxing config: under
 * word-boxing they compare the immediate word against MRB_Qtrue /
 * MRB_Qfalse, while other boxings tag both `nil` and `false` as
 * MRB_TT_FALSE — so a Rust-side tag test would misread `nil` as
 * `false`. Route through the C compiler to match libmruby.a's layout. */
static inline mrb_bool
mrb_true_p_func(mrb_value v)
{
  return mrb_true_p(v);
}

static inline mrb_bool
mrb_false_p_func(mrb_value v)
{
  return mrb_false_p(v);
}

/* `mrb_test(v)` — Ruby truthiness: false only for `nil` and `false`.
 * Same boxing-config dependence as the predicates above. */
static inline mrb_bool
mrb_test_func(mrb_value v)
{
  return mrb_test(v);
}

/* RBreak predicate. Counterpart to `mrb_break_p(o)` in
 * <mruby/value.h>, which expands via `mrb_type(o) == MRB_TT_BREAK`.
 * Safe on any `mrb_value`; only reads the type tag, telling a
 * `break` or Proc `return` escaping a protected block call from any
 * other value. */
static inline mrb_bool
mrb_break_p_func(mrb_value v)
{
  return mrb_break_p(v);
}

/* Read the `val` field of an RBreak-tagged `mrb_value`.
 *
 * Counterpart to the `mrb_break_value_get(brk)` macro in
 * <mruby/error.h>, whose expansion depends on whether the build
 * carries `MRB_USE_RBREAK_VALUE_UNION`; routing through the C
 * compiler picks the one the archive was built with.
 *
 * Caller must ensure `v` is RBreak-tagged via `mrb_break_p_func`;
 * behaviour is undefined otherwise. */
static inline mrb_value
mrb_break_value_func(mrb_value v)
{
  struct RBreak *brk = (struct RBreak *)mrb_obj_ptr(v);
  return mrb_break_value_get(brk);
}

/* Read the `ci_break_index` field of an RBreak-tagged `mrb_value`.
 * The index points at the destination callinfo frame mruby will
 * unwind to: compared against `mrb_current_ci_index_func` taken
 * before the call, a destination at or above it is a `break` and one
 * below it a Proc `return` leaving an enclosing frame. */
static inline uintptr_t
mrb_break_ci_index_func(mrb_value v)
{
  struct RBreak *brk = (struct RBreak *)mrb_obj_ptr(v);
  return brk->ci_break_index;
}

/* Current callinfo index: `mrb->c->ci - mrb->c->cibase`, both public
 * fields of `struct mrb_context` in <mruby.h>. Taken before a
 * protected block call, it places an RBreak's destination relative
 * to the caller's frame. */
static inline uintptr_t
mrb_current_ci_index_func(mrb_state *mrb)
{
  return (uintptr_t)(mrb->c->ci - mrb->c->cibase);
}

/* Argument-spec encoders. mruby spells MRB_ARGS_NONE() / MRB_ARGS_ANY()
 * / MRB_ARGS_REQ(n) as function-like macros in <mruby.h>; bindgen does
 * not expand macros, so wrap them here and let the C compiler emit the
 * `mrb_aspec` bit packing from mruby's own header rather than mirroring
 * it in Rust. Pure value computation — no mrb_state touched. */
static inline mrb_aspec
mrb_args_none_func(void)
{
  return MRB_ARGS_NONE();
}

static inline mrb_aspec
mrb_args_any_func(void)
{
  return MRB_ARGS_ANY();
}

static inline mrb_aspec
mrb_args_req_func(uint32_t n)
{
  return MRB_ARGS_REQ(n);
}

static inline mrb_aspec
mrb_args_arg_func(uint32_t req, uint32_t opt)
{
  return MRB_ARGS_ARG(req, opt);
}

static inline mrb_aspec
mrb_args_block_func(void)
{
  return MRB_ARGS_BLOCK();
}

/* The `mrb_undef_value()` sentinel, used to seed an optional-argument
 * out-parameter before `mrb_get_args`: an omitted optional leaves its
 * slot untouched, so the trampoline reads back the undef tag to tell an
 * omitted argument from a supplied one. `mrb_undef_value` is a boxing-
 * dependent `MRB_INLINE` in <mruby/value.h>; bindgen does not expand
 * it, so the C compiler emits the sentinel for the layout libmruby.a
 * was built with. */
static inline mrb_value
mrb_undef_value_func(void)
{
  return mrb_undef_value();
}

/* Make a class's instances allocate as the given vtype.
 * Counterpart to the `MRB_SET_INSTANCE_TT(c, tt)` macro in
 * <mruby/class.h>, which rewrites the instance-type bits of the
 * class's `flags` word. bindgen cannot expand the macro, so the C
 * compiler packs the flags from mruby's own header rather than a
 * Rust-side mirror of the bit layout. A CDATA-backed class calls this
 * with `MRB_TT_CDATA` so instances allocate as data objects. */
static inline void
mrb_set_instance_tt_func(struct RClass *c, enum mrb_vtype tt)
{
  MRB_SET_INSTANCE_TT(c, tt);
}

/* The type a class allocates its instances as — the counterpart read of
 * `mrb_set_instance_tt_func`. A class takes its superclass's type when
 * defined (`mrb_class_new`, `vendor/mruby/src/class.c`), and
 * `mrb_obj_alloc` raises for any other type
 * (`mrb_obj_alloc`, `vendor/mruby/src/gc.c`). Reads the
 * `MRB_INSTANCE_TT(c)` flag bits, which bindgen cannot expand. */
static inline enum mrb_vtype
mrb_instance_tt_func(struct RClass *c)
{
  return MRB_INSTANCE_TT(c);
}

/* The class `Class#superclass` returns for `c`, or NULL for
 * `BasicObject`: the class after `c`'s origin, past the include classes
 * that modules included or prepended along the chain add. The same walk
 * as mruby's own `mrb_class_superclass` (src/class.c), which it keeps
 * static, over the `MRB_CLASS_ORIGIN` macro bindgen cannot expand. */
static inline struct RClass *
mrb_class_superclass_func(struct RClass *c)
{
  MRB_CLASS_ORIGIN(c);
  c = c->super;
  while (c && c->tt == MRB_TT_ICLASS) {
    MRB_CLASS_ORIGIN(c);
    c = c->super;
  }
  return c;
}

/* The C pointer a `MRB_TT_CPTR` value carries. Counterpart to the
 * `mrb_cptr(o)` macro, whose expansion differs per boxing mode. */
static inline void *
mrb_cptr_func(mrb_value o)
{
  return mrb_cptr(o);
}

/* Undefine a class's default allocator. Counterpart to the
 * `MRB_UNDEF_ALLOCATOR(c)` macro in <mruby/class.h>, which sets the
 * class's `MRB_FL_UNDEF_ALLOCATE` flag bit that bindgen cannot expand.
 * A class takes the flag from its superclass when defined
 * (`mrb_class_new`, `vendor/mruby/src/class.c`), and `new` / `allocate`
 * raise on it (`mrb_instance_alloc`, `vendor/mruby/src/class.c`) while
 * `mrb_data_object_alloc` does not look at it.
 * The macro asserts `c` is a plain class (`MRB_TT_CLASS`). */
static inline void
mrb_undef_allocator_func(struct RClass *c)
{
  MRB_UNDEF_ALLOCATOR(c);
}

/* Whether a class's default allocator is undefined — the counterpart read
 * of `mrb_undef_allocator_func`. Reads the `MRB_UNDEF_ALLOCATOR_P(c)`
 * flag bit that bindgen cannot expand. */
static inline mrb_bool
mrb_undef_allocator_p_func(struct RClass *c)
{
  return MRB_UNDEF_ALLOCATOR_P(c) != 0;
}

/* Integer conversion across the numeric types. Counterpart to the
 * `mrb_as_int(mrb, val)` macro in <mruby.h>, which expands to
 * `mrb_integer(mrb_ensure_int_type(mrb, val))`: an Integer reads directly
 * and a Float truncates. The conversion runs no user `to_int`; it raises
 * TypeError on a non-numeric value and RangeError on an infinite / NaN
 * float, long-jumping to the caller's protect frame. bindgen does not
 * expand the macro, so the C compiler folds the conversion and the
 * boxing-aware unbox using the layout libmruby.a was built with. */
static inline mrb_int
mrb_as_int_func(mrb_state *mrb, mrb_value val)
{
  return mrb_as_int(mrb, val);
}

/* Float conversion across the numeric types. Counterpart to the
 * `mrb_as_float(mrb, x)` macro in <mruby.h>, which expands to
 * `mrb_float(mrb_ensure_float_type(mrb, x))`: a Float reads directly and
 * an Integer widens. Runs no user `to_f`; raises TypeError on a
 * non-numeric value. Same boxing-aware unbox concern as
 * `mrb_as_int_func`. */
static inline mrb_float
mrb_as_float_func(mrb_state *mrb, mrb_value val)
{
  return mrb_as_float(mrb, val);
}

/* Whether a Range-tagged mrb_value has been initialized: `Range.allocate`
 * hands out a Range before `initialize` sets its ends, and every
 * `mrb_range_ptr` read of one raises. mruby 4.1 publishes the flag test
 * in <mruby/range.h>; 4.0 keeps the same test on the same bit inside
 * src/range.c (`RANGE_INITIALIZED_P`). */
static inline mrb_bool
mrb_range_initialized_p_func(mrb_value range)
{
#if MRUBY_RELEASE_NO >= 40100
  return RANGE_INITIALIZED_P(mrb_range_raw_ptr(range)) != 0;
#else
  return (mrb_range_raw_ptr(range)->flags & 1) != 0;
#endif
}

/* Begin value of a Range-tagged mrb_value. Counterpart to the
 * `mrb_range_beg(mrb, r)` macro in <mruby/range.h>, which reads
 * `RANGE_BEG` off the `struct RRange` the macro resolves via
 * `mrb_range_ptr`. The begin/end fields live inline or behind an
 * `edges` pointer depending on the boxing config (`MRB_RANGE_EMBED`),
 * so the C compiler must do the read against the layout libmruby.a
 * was built with. */
static inline mrb_value
mrb_range_beg_func(mrb_state *mrb, mrb_value range)
{
  return mrb_range_beg(mrb, range);
}

/* End value of a Range-tagged mrb_value. Counterpart to the
 * `mrb_range_end(mrb, r)` macro; same embed-vs-edges layout branch as
 * `mrb_range_beg_func`. */
static inline mrb_value
mrb_range_end_func(mrb_state *mrb, mrb_value range)
{
  return mrb_range_end(mrb, range);
}

/* Exclude-end flag of an initialized Range-tagged mrb_value. Counterpart
 * to the `mrb_range_excl_p(mrb, r)` macro, reading `RANGE_EXCL` off the
 * raw `struct RRange` without the macro's `mrb_range_ptr`, which needs
 * the state only to raise on an uninitialized range; routed through the
 * C compiler for the same layout reason. */
static inline mrb_bool
mrb_range_excl_p_func(mrb_value range)
{
  return RANGE_EXCL(mrb_range_raw_ptr(range));
}

/* Whether `exit` raised an Exception-tagged mrb_value. Counterpart to
 * the `MRB_EXC_EXIT_P(e)` macro from <mruby/error.h>, a flag read on
 * the object header bindgen cannot expand. */
static inline mrb_bool
mrb_exc_exit_p_func(mrb_value exc)
{
  return MRB_EXC_EXIT_P(mrb_obj_ptr(exc)) != 0;
}

/* The status `exit` gave an Exception-tagged mrb_value, read as
 * (`MRB_EXC_EXIT_STATUS`, `vendor/mruby/include/mruby/error.h`) reads
 * it. The macro names the instance variable through `MRB_SYM`, which
 * compiles only against an archive whose symbol table holds the name;
 * a lookup returns the same on every archive, since a name never
 * interned is held by no object. The name is the hidden `status` before
 * mruby 4.1 and `@status` from it. Raises when the status held is no
 * integer. */
static inline int
mrb_exc_exit_status_func(mrb_state *mrb, mrb_value exc)
{
#if MRUBY_RELEASE_NO >= 40100
  static const char name[] = "@status";
#else
  static const char name[] = "status";
#endif
  mrb_sym id = mrb_intern_check(mrb, name, sizeof(name) - 1);
  mrb_value status = id ? mrb_obj_iv_get(mrb, mrb_obj_ptr(exc), id) : mrb_nil_value();
  return (int)mrb_as_int(mrb, status);
}
