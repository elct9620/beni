//! Public-surface test, held from consumer position.
//!
//! Every inherent `pub fn` the `beni` crate declares is named here
//! once, through the paths a consumer reaches it by, and every macro
//! it re-exports is applied once. An item that stops being public — or
//! a root re-export its path runs through that stops being exported —
//! breaks this file's compilation, which no in-crate test can see.
//! `rake api:surface` keeps the list and the crate's own surface from
//! drifting apart in either direction.

use beni::*;

#[test]
fn full_api_surface_is_reachable_from_outside() {
    let _ = Mrb::open;
    let _ = Mrb::as_ptr;
    let _ = Mrb::borrow_raw;
    let _ = Mrb::class_object;
    let _ = beni::NumericValue::from_value_unchecked;
    let _ = beni::Time::from_value_unchecked;
    let _ = beni::RFile::from_value_unchecked;
    let _ = beni::Enumerator::from_value_unchecked;
    let _ = Mrb::class_class;
    let _ = Mrb::class_module;
    let _ = Mrb::class_proc;
    let _ = Mrb::class_string;
    let _ = Mrb::class_symbol;
    let _ = Mrb::class_array;
    let _ = Mrb::class_hash;
    let _ = Mrb::class_range;
    let _ = Mrb::class_integer;
    let _ = Mrb::class_float;
    let _ = Mrb::class_true_class;
    let _ = Mrb::class_false_class;
    let _ = Mrb::class_nil_class;
    let _ = Mrb::module_kernel;
    let _ = Mrb::define_global_function::<&core::ffi::CStr>;
    let _ = Mrb::warn;
    let _ = beni::error::bug;
    let _ = Mrb::define_module::<&core::ffi::CStr>;
    let _ = Mrb::define_class::<&core::ffi::CStr>;
    let _ = Mrb::define_error::<&core::ffi::CStr>;
    let _ = Mrb::class_get::<&core::ffi::CStr>;
    let _ = Mrb::module_get::<&core::ffi::CStr>;
    let _ = Mrb::define_global_const::<&core::ffi::CStr, Value>;
    let _ = Mrb::gv_set::<&core::ffi::CStr, Value>;
    let _ = Mrb::gv_get::<&core::ffi::CStr, Value>;
    let _ = Mrb::arena_scope;
    let _ = ArenaScope::escape::<Value>;
    let _ = Mrb::str_new;
    let _ = Mrb::str_from_c_str;
    let _ = Mrb::str_buf_new;
    let _ = Mrb::ary_new;
    let _ = Mrb::hash_new;
    let _ = Mrb::range_new::<Value, Value>;
    let _ = beni::Id::name;
    let _ = Mrb::read_irep;
    let _ = Mrb::load_irep::<Value>;
    let _ = scan_args::scan_args::<(), (), (), (), (), ()>;
    let _ = scan_args::get_kwargs::<&str, (), (), ()>;
    let _ = beni::value::qnil;
    let _ = beni::value::qtrue;
    let _ = beni::value::qfalse;
    let _ = beni::value::qundef;
    let _ = Qundef::as_value;
    let _ = <Value as ReprValue>::to_r_string;
    let _ = <Value as ReprValue>::any_to_s;
    let _ = <Value as ReprValue>::dup;
    let _ = <Value as ReprValue>::classname;
    let _ = <Value as ReprValue>::to_string;
    let _ = <Value as ReprValue>::funcall::<&core::ffi::CStr, (), Value>;
    let _ = <Value as ReprValue>::is_nil;
    let _ = <RObject as Object>::ivar_set::<&core::ffi::CStr, Value>;
    let _ = <RObject as Object>::ivar_get::<&core::ffi::CStr, Value>;
    let _ = <RObject as Object>::ivar_defined::<&core::ffi::CStr>;
    let _ = <RClass as Module>::const_defined::<&core::ffi::CStr>;
    let _ = <RClass as Module>::const_get::<&core::ffi::CStr, Value>;
    let _ = <RClass as Module>::cvar_get::<&core::ffi::CStr, Value>;
    let _ = <Value as ReprValue>::respond_to::<&core::ffi::CStr>;
    let _ = <Value as ReprValue>::is_func_basic::<&core::ffi::CStr>;
    let _ = <Value as ReprValue>::as_break;
    let _ = Break::value;
    let _ = RClass::is_singleton;
    let _ = RClass::real;
    let _ = RClass::set_instance_data_tt;
    let _ = <RClass as Class>::new;
    let _ = <RClass as Class>::new_instance::<()>;
    let _ = <RClass as Class>::obj_alloc;
    let _ = <RClass as Class>::superclass;
    let _ = <RClass as Class>::name;
    let _ = <RClass as Class>::as_r_class;
    let _ = <RClass as Class>::undef_default_alloc_func;
    let _ = <ExceptionClass as Class>::new;
    let _ = <ExceptionClass as Class>::new_instance::<()>;
    let _ = <ExceptionClass as Class>::obj_alloc;
    let _ = <ExceptionClass as Class>::as_r_class;
    {
        struct Probe;
        static PROBE: DataType<Probe> = DataType::new(c"Probe");
        // SAFETY: never wrapped; named only for its paths.
        unsafe impl TypedData for Probe {
            fn class(mrb: &Mrb) -> RClass {
                mrb.class_object()
            }
            fn data_type() -> &'static DataType<Self> {
                &PROBE
            }
        }
        let _ = Mrb::wrap::<Probe>;
        let _ = Mrb::wrap_as::<Probe>;
        let _ = Mrb::obj_wrap::<Probe>;
        let _ = Mrb::obj_wrap_as::<Probe>;
        let _ = RTypedData::from_value_unchecked;
        let _ = RTypedData::get::<Probe>;
        let _ = RTypedData::as_ptr::<Probe>;
        let _ = beni::typed_data::Obj::<Probe>::as_ptr;
        let _ = RTypedData::init::<Probe>;
    }
    {
        #[beni::wrap(class = "Wrapped")]
        struct Wrapped;
        #[derive(beni::TypedData)]
        #[beni(class = "Derived")]
        struct Derived;
        let _ = Mrb::wrap::<Wrapped>;
        let _ = Mrb::wrap::<Derived>;
        #[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable, beni::InlineStruct)]
        #[beni(class = "Inlined")]
        #[repr(C)]
        struct Inlined(u32);
        let _ = Inline::<Inlined>::new;
        let _ = Mrb::register_inline_class::<Inlined>;
    }
    let _ = DataType::<i32>::new;
    let _ = beni::value::Lazy::<RClass>::new;
    let _ = beni::value::Lazy::<RClass>::force;
    let _ = beni::value::Lazy::<RClass>::try_get_inner;
    let _ = beni::value::BoxValue::<Value>::new;
    {
        #[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
        #[repr(C)]
        struct Packed(u32);
        static PACKED: InlineType<Packed> = InlineType::new(c"Packed");
        // SAFETY: never wrapped; named only for its paths.
        unsafe impl InlineStruct for Packed {
            fn class(mrb: &Mrb) -> RClass {
                mrb.class_object()
            }
            fn inline_type() -> &'static InlineType<Self> {
                &PACKED
            }
        }
        let _ = Inline::<Packed>::new;
        let _ = Inline::<Packed>::get;
        let _ = Inline::<Packed>::set;
        let _ = RClass::set_instance_inline_tt::<Packed>;
    }
    let _ = InlineType::<i32>::new;
    let _ = ExceptionClass::new_str;
    let _ = Exception::is_exit;
    let _ = Exception::exit_status;
    let _ = <RClass as Module>::define_class::<&core::ffi::CStr>;
    let _ = <RClass as Module>::define_module::<&core::ffi::CStr>;
    let _ = <RClass as Module>::define_error::<&core::ffi::CStr>;
    let _ = <RClass as Module>::class_get::<&core::ffi::CStr>;
    let _ = <RClass as Module>::module_get::<&core::ffi::CStr>;
    let _ = <RClass as Module>::define_method::<&core::ffi::CStr>;
    let _ = <RClass as Module>::define_private_method::<&core::ffi::CStr>;
    let _ = <RModule as Module>::define_class::<&core::ffi::CStr>;
    let _ = <RModule as Module>::define_error::<&core::ffi::CStr>;
    let _ = <RModule as Module>::define_method::<&core::ffi::CStr>;
    let _ = <RModule as Module>::define_private_method::<&core::ffi::CStr>;
    let _ = RModule::define_module_function::<&core::ffi::CStr>;
    let _ = <RClass as Object>::define_singleton_method::<&core::ffi::CStr>;
    let _ = <RModule as Object>::define_singleton_method::<&core::ffi::CStr>;
    let _ = <ExceptionClass as Module>::define_method::<&core::ffi::CStr>;
    let _ = <ExceptionClass as Object>::define_singleton_method::<&core::ffi::CStr>;
    let _ = <RObject as Object>::undef_singleton_method::<&core::ffi::CStr>;
    let _ = Error::message;
    let _ = Error::backtrace;
    let _ = Error::is_kind_of::<RClass>;
    let _ = MethodDef::new;
    struct _SurfaceGem;
    impl Gem for _SurfaceGem {
        fn init(_mrb: &Mrb) -> Result<(), Error> {
            Ok(())
        }
    }
    let _ = Mrb::init_gem::<_SurfaceGem>;
    let _ = <_SurfaceGem as Gem>::init;
    fn _surface_typed(_mrb: &Mrb, _self: Value, _a: i32) -> i32 {
        0
    }
    fn _surface_any(_mrb: &Mrb, _self: Value, _args: &[Value]) -> Value {
        beni::value::qnil().as_value()
    }
    fn _surface_function(_mrb: &Mrb, _a: i32) -> i32 {
        0
    }
    let _ = beni::method!(_surface_typed, 1);
    let _ = beni::method!(_surface_any, -1);
    let _ = beni::function!(_surface_function, 1);
    let _ = RArray::from_value_unchecked;
    let _ = RArray::push::<Value>;
    let _ = RArray::entry::<Value>;
    let _ = RArray::iter;
    let _ = RArray::to_vec::<i64>;
    let _ = RArray::to_array::<i64, 1>;
    let _ = RArray::len;
    let _ = RArray::as_slice;
    let _ = RArray::is_empty;
    let _ = RString::from_value_unchecked;
    let _ = RString::cat;
    let _ = RString::buf_append;
    let _ = RString::as_slice;
    let _ = RString::to_char;
    let _ = RString::to_string;
    let _ = RString::len;
    let _ = RString::is_empty;
    let _ = Proc::from_value_unchecked;
    let _ = Proc::call::<(), Value>;
    let _ = Proc::dump;
    let _ = Mrb::proc_new::<Value>;
    let _ = Mrb::proc_from_fn::<fn(&Mrb, &[Value], Option<Proc>) -> Value, Value>;
    let _ = RHash::from_value_unchecked;
    let _ = RHash::aset::<Value, Value>;
    let _ = RHash::aref::<Value, Value>;
    let _ = RHash::keys;
    let _ = RHash::to_hash_map::<i64, i64>;
    let _ = RHash::to_btree_map::<i64, i64>;
    let _ = Range::from_value_unchecked;
    let _ = Range::beg::<Value>;
    let _ = Range::end::<Value>;
    let _ = Range::excl;
    let _ = Range::beg_len;
    let _ = Symbol::from_value_unchecked;
    let _ = Symbol::new::<&str>;
    let _ = IvarId::new::<&core::ffi::CStr>;
    let _ = CvarId::new::<&core::ffi::CStr>;
    let _ = ConstId::new::<&core::ffi::CStr>;
    let _ = GvarId::new::<&core::ffi::CStr>;
    let _ = <Value as ReprValue>::as_value;
    let _ = <Value as sys::AsRawValue>::as_raw;
    let _ = <RArray as ReprValue>::as_value;
    let _ = <RArray as sys::AsRawValue>::as_raw;
    let _ = <RHash as ReprValue>::as_value;
    let _ = <RHash as sys::AsRawValue>::as_raw;
    let _ = <Proc as ReprValue>::as_value;
    let _ = <Proc as sys::AsRawValue>::as_raw;
    let _ = <Range as ReprValue>::as_value;
    let _ = <Range as sys::AsRawValue>::as_raw;
    let _ = <RString as ReprValue>::as_value;
    let _ = <RString as sys::AsRawValue>::as_raw;
    let _ = <Symbol as ReprValue>::as_value;
    let _ = <Symbol as sys::AsRawValue>::as_raw;
    let _ = <RClass as ReprValue>::as_value;
    let _ = <RClass as sys::AsRawValue>::as_raw;
    let _ = <RModule as ReprValue>::as_value;
    let _ = <RModule as sys::AsRawValue>::as_raw;
    let _ = <ExceptionClass as ReprValue>::as_value;
    let _ = <ExceptionClass as sys::AsRawValue>::as_raw;
    let _ = <Id as sys::FromRawId>::from_raw;
    let _ = <Id as sys::AsRawId>::as_raw;
    let _ = <Symbol as From<Id>>::from;
    let _ = <Id as From<Symbol>>::from;
    let _ = Symbol::name;
    let _ = <&core::ffi::CStr as IntoId>::into_id;
    let _ = <&str as IntoId>::into_id;
    let _ = <String as IntoId>::into_id;
    let _ = <Id as IntoId>::into_id;
    let _ = <Symbol as IntoId>::into_id;
    let _ = ParseMessage::line;
    let _ = ParseMessage::column;
    let _ = ParseMessage::message;
    let _ = <i32 as IntoValue>::into_value;
    let _ = <f32 as IntoValue>::into_value;
    let _ = <bool as IntoValue>::into_value;
    let _ = <RArray as FromValue>::from_value;
    let _ = <RHash as FromValue>::from_value;
    let _ = <Range as FromValue>::from_value;
    let _ = <RClass as FromValue>::from_value;
    let _ = <RModule as FromValue>::from_value;
    let _ = <ExceptionClass as FromValue>::from_value;
    let _ = <Proc as FromValue>::from_value;
    let _ = <Symbol as FromValue>::from_value;
    let _ = <Symbol as IntoValue>::into_value;
    let _ = <RString as IntoValue>::into_value;
    let _ = <&str as beni::string::IntoRString>::into_r_string;
    let _ = <RString as beni::string::IntoRString>::into_r_string;
    let _ = <RArray as IntoValue>::into_value;
    let _ = <RHash as IntoValue>::into_value;
    let _ = <Proc as IntoValue>::into_value;
    let _ = <Range as IntoValue>::into_value;
    let _ = <RClass as IntoValue>::into_value;
    let _ = <RModule as IntoValue>::into_value;
    let _ = <ExceptionClass as IntoValue>::into_value;
    let _ = RArray::clear;
    let _ = RArray::concat;
    let _ = RArray::dup;
    let _ = RArray::join::<&str>;
    let _ = RArray::pop::<Value>;
    let _ = RArray::replace;
    let _ = RArray::resize;
    let _ = RArray::shift::<Value>;
    let _ = RArray::splice::<Value>;
    let _ = RArray::store::<Value>;
    let _ = RArray::unshift::<Value>;
    let _ = DataType::<u8>::new;
    let _ = DataType::<u8>::free_immediately;
    let _ = Error::new;
    let _ = RHash::clear;
    let _ = RHash::has_key::<Value>;
    let _ = RHash::delete::<Value, Value>;
    let _ = RHash::dup;
    let _ = RHash::foreach::<fn(Value, Value) -> Result<ForEach, beni::Error>, Value, Value>;
    let _ = RHash::lookup2::<Value, Value, Value>;
    let _ = RHash::is_empty;
    let _ = RHash::len;
    let _ = RHash::update;
    let _ = RHash::values;
    let _ = Mrb::arg1;
    let _ = Mrb::ary_new_capa;
    let _ = Mrb::ary_new_from_values::<Value>;
    let _ = Mrb::assoc_new::<Value, Value>;
    let _ = Mrb::block_given;
    let _ = Mrb::block_proc;
    let _ = Mrb::yield_value::<Value, Value>;
    let _ = Mrb::yield_values::<(Value,), Value>;
    let _ = Mrb::yield_splat::<Value>;
    let _ = Mrb::check_arity::<core::ops::Range<usize>>;
    let _ = Mrb::mid;
    let _: fn(&Mrb, value::Opaque<RClass>) -> RClass = Mrb::get_inner;
    let _: for<'a> fn(&Mrb, &'a value::Opaque<RClass>) -> &'a RClass = Mrb::get_inner_ref;
    let _ = Mrb::check_id;
    let _ = Mrb::check_symbol;
    let _ = debug::DebugInspector::frame_depth;
    let _ = debug::DebugInspector::frame_path;
    let _ = debug::DebugInspector::frame_lineno;
    let _ = debug::DebugInspector::frame_method_id;
    let _ = debug::DebugInspector::frame_local_variables;
    let _ = debug::DebugInspector::frame_self_get;
    let _ = debug::DebugInspector::frame_class_get;
    let _ = debug::DebugInspector::frame_iseq_get;
    let _ = debug::DebugInspector::is_root_fiber;
    let _ = Mrb::debug_inspector_current_depth;
    let _ = Mrb::debug_inspector_open::<fn(debug::DebugInspector<'_>) -> i32, i32>;
    let _ = Mrb::exc_get::<&core::ffi::CStr>;
    let _ = Mrb::exception_exception;
    let _ = Mrb::exception_standard_error;
    let _ = Mrb::exception_arg_error;
    let _ = Mrb::exception_float_domain_error;
    let _ = Mrb::exception_frozen_error;
    let _ = Mrb::exception_index_error;
    let _ = Mrb::exception_key_error;
    let _ = Mrb::exception_local_jump_error;
    let _ = Mrb::exception_name_error;
    let _ = Mrb::exception_no_matching_pattern_error;
    let _ = Mrb::exception_no_mem_error;
    let _ = Mrb::exception_no_method_error;
    let _ = Mrb::exception_not_imp_error;
    let _ = Mrb::exception_range_error;
    let _ = Mrb::exception_regexp_error;
    let _ = Mrb::exception_runtime_error;
    let _ = Mrb::exception_script_error;
    let _ = Mrb::exception_stop_iteration;
    let _ = Mrb::exception_syntax_error;
    let _ = Mrb::exception_sys_stack_error;
    let _ = Mrb::exception_type_error;
    let _ = Mrb::exception_zero_div_error;
    let _ = Mrb::gc_start;
    let _ = |mrb: &Mrb| Mrb::with_emergency_gc(mrb, || ());
    let _ = beni::EmergencyGcAllocator::<std::alloc::System>::new;
    let _ = Mrb::gc_add_region;
    let _ = Mrb::gv_remove::<&core::ffi::CStr>;
    let _ = Mrb::hash_new_capa;
    let _ = Mrb::incremental_gc;
    let _ = Mrb::intern;
    let _ = Mrb::intern_static;
    let _ = Mrb::register_class;
    let _ = Mrb::module_new;
    let _ = Mrb::str_new_static;
    let _ = beni::Id::dump;
    let _ = beni::Id::name_bytes;
    let _ = Mrb::set_user_data::<u8>;
    let _ = Mrb::user_data::<u8>;
    let _ = Mrb::take_user_data::<u8>;
    let _ = <RString as Ord>::cmp;
    let _ = RString::concat;
    let _ = RString::dup;
    let _ = RString::new_frozen;
    let _ = <RString as PartialEq>::eq;
    let _ = RString::index;
    let _ = RString::intern;
    let _ = RString::plus;
    let _ = RString::resize;
    let _ = RString::substr;
    let _ = RString::to_c_string;
    let _ = RString::to_dbl;
    let _ = RString::to_integer;
    let _ = Symbol::dump;
    let _ = Symbol::name_bytes;
    let _ = <Integer as Numeric>::add::<Integer, Value>;
    let _ = Float::to_f64;
    let _ = Integer::to_i64;
    let _ = Integer::to_i8;
    let _ = Integer::to_i16;
    let _ = Integer::to_i32;
    let _ = Integer::to_i128;
    let _ = Integer::to_isize;
    let _ = Integer::to_u8;
    let _ = Integer::to_u16;
    let _ = Integer::to_u32;
    let _ = Integer::to_u64;
    let _ = Integer::to_u128;
    let _ = Integer::to_usize;
    let _ = beni::Fixnum::to_i64;
    let _ = beni::Fixnum::to_i8;
    let _ = beni::Fixnum::to_i16;
    let _ = beni::Fixnum::to_i32;
    let _ = beni::Fixnum::to_i128;
    let _ = beni::Fixnum::to_isize;
    let _ = beni::Fixnum::to_u8;
    let _ = beni::Fixnum::to_u16;
    let _ = beni::Fixnum::to_u32;
    let _ = beni::Fixnum::to_u64;
    let _ = beni::Fixnum::to_u128;
    let _ = beni::Fixnum::to_usize;
    let _ = <Value as ReprValue>::check_frozen;
    let _ = <Value as ReprValue>::class;
    let _ = <Value as ReprValue>::cmp::<Value>;
    let _ = <RClass as Module>::const_defined_at::<&core::ffi::CStr>;
    let _ = <RClass as Module>::const_remove::<&core::ffi::CStr>;
    let _ = <RClass as Module>::const_set::<&core::ffi::CStr, Value>;
    let _ = <RClass as Module>::cvar_defined::<&core::ffi::CStr>;
    let _ = <RClass as Module>::cvar_set::<&core::ffi::CStr, Value>;
    let _ = <RObject as Object>::ivar_foreach::<fn(Symbol, Value) -> ForEach>;
    let _ = <Value as ReprValue>::eql::<Value>;
    let _ = <Value as ReprValue>::equal::<Value>;
    let _ = Float::to_integer;
    let _ = <Value as ReprValue>::freeze;
    let _ = <Value as sys::FromRawValue>::from_raw;
    let _ = <Value as ReprValue>::funcall_with_block::<&core::ffi::CStr, (), Value>;
    let _ = <Value as ReprValue>::inspect;
    let _ = Integer::to_r_string_radix;
    let _ = <Value as ReprValue>::is_instance_of::<RClass>;
    let _ = <Value as ReprValue>::is_kind_of::<RClass>;
    let _ = <RObject as Object>::ivar_remove::<&core::ffi::CStr, Value>;
    let _ = <Integer as Numeric>::mul::<Integer, Value>;
    let _ = <Value as ReprValue>::is_equal::<Value>;
    let _ = <Value as ReprValue>::object_id;
    let _ = <RObject as Object>::singleton_class;
    let _ = <Integer as Numeric>::sub::<Integer, Value>;
    let _ = RArray::to_ary;
    let _ = <Value as ReprValue>::to_bool;
    let _ = <Value as ReprValue>::to_sym;
}

#[test]
fn typed_mrb_func_t_coerces_from_value_trampoline() {
    // Companion to beni-sys's `mrb_func_t_is_a_valid_extern_c_fn_
    // pointer`: a function declared with the typed `Value`-based
    // signature must coerce to `beni::mrb_func_t` without a cast.
    // Should `Value`'s `#[repr(transparent)]` over `mrb_value` ever
    // drift, the `transmute` inside `Module::define_method` becomes
    // UB — this and `value_shares_abi_with_mrb_value` are the guard
    // rail.
    unsafe extern "C" fn _stub(_mrb: *mut beni::sys::mrb_state, _self_: Value) -> Value {
        beni::value::qnil().as_value()
    }
    let _f: beni::mrb_func_t = _stub;
}

/// The helpers `beni::sys` carries beside the raw bindings are free
/// functions, which `rake api:surface` does not list, so each is named
/// here by hand.
#[test]
fn raw_layer_helpers_are_reachable_from_outside() {
    let _ = beni::sys::protect::<fn(&Mrb) -> Value>;
    let _ = beni::sys::catch_unwind::<fn() -> u8, u8>;
}

/// The surface test for the `compiler` capability feature. An item the
/// feature carries is named here rather than above, so the ungated fns
/// stay whole for a consumer who never enables it and `rake
/// api:surface` can tell the two apart.
#[cfg(feature = "compiler")]
#[test]
fn compiler_surface_is_reachable_from_outside() {
    let _ = Ccontext::new;
    let _ = Ccontext::filename;
    let _ = Ccontext::load_nstring::<Value>;
    let _ = Ccontext::generate_code;
    let _ = Ccontext::warnings;
    let _ = Mrb::eval::<Value>;
}

/// The surface test for the `fiber` capability feature, kept apart
/// from the ungated fns as the `compiler` one is.
#[cfg(feature = "fiber")]
#[test]
fn fiber_surface_is_reachable_from_outside() {
    let _ = Mrb::fiber_new;
    let _ = Mrb::fiber_current;
    let _ = Fiber::resume::<(), Value>;
    let _ = Fiber::is_alive;
    let _ = Mrb::fiber_yield::<()>;
}

/// The never-released root where mruby's registry is an Array, whose
/// rejection it returns as a `Result`.
#[cfg(mruby_lt_4_1)]
#[test]
fn array_root_registry_surface_is_reachable_from_outside() {
    let _ = Mrb::gc_register_mark_object::<Value>;
}

/// The never-released root where mruby's registry is a counted table,
/// which rejects none.
#[cfg(mruby_gte_4_1)]
#[test]
fn counted_root_registry_surface_is_reachable_from_outside() {
    let _ = Mrb::gc_register_mark_object::<Value>;
}

/// The collector handover the task scheduler introduced in mruby 4.1.
#[cfg(mruby_gte_4_1)]
#[test]
fn gc_scheduler_surface_is_reachable_from_outside() {
    let _ = Mrb::gc_step;
    let _ = Mrb::gc_scheduler_driven;
    let _ = Mrb::is_gc_scheduler_pending;
}

/// The virtual globals mruby 4.1 introduced.
#[cfg(mruby_gte_4_1)]
#[test]
fn virtual_global_surface_is_reachable_from_outside() {
    fn _surface_gv_getter(_mrb: &Mrb) -> i32 {
        0
    }
    fn _surface_gv_setter(_mrb: &Mrb, _val: Value) {}
    let _ = Mrb::gv_define_virtual::<&core::ffi::CStr>;
    let _ = beni::method::GvGetter::new;
    let _ = beni::method::GvSetter::new;
    let _ = beni::gv_getter!(_surface_gv_getter);
    let _ = beni::gv_setter!(_surface_gv_setter);
}

/// The debug hooks' surface, present where the archive carries them and
/// gated as `beni` gates it.
#[cfg(mrb_debug_hook)]
#[test]
fn debug_hook_surface_is_reachable_from_outside() {
    let _ = Mrb::set_code_fetch_hook::<fn(debug::TraceArg<'_>), ()>;
    let _ =
        Mrb::set_code_fetch_hook::<fn(debug::TraceArg<'_>) -> Result<(), Error>, Result<(), Error>>;
    let _ = Mrb::remove_code_fetch_hook;
    let _ = debug::TraceArg::lineno;
    let _ = debug::TraceArg::path;
    let _ = debug::TraceArg::method_id;
    let _ = debug::TraceArg::debug_inspector;
    let _ = debug::TraceArg::tracearg_self;
    let _ = debug::TraceArg::defined_class;
}

/// The arbitrary-width Integer surface, gated on the bigint archive that
/// allocates it.
#[cfg(mrb_bigint)]
#[test]
fn bigint_surface_is_reachable_from_outside() {
    let _ = beni::RBignum::is_positive;
    let _ = Mrb::integer_from_u64;
    let _ = Mrb::integer_from_i128;
    let _ = Mrb::integer_from_u128;
    let _ = Mrb::fixnum_from_i64;
    let _ = Mrb::fixnum_from_u64;
    let _ = Mrb::bignum_from_i64;
    let _ = Mrb::bignum_from_u64;
    let _ = beni::RBignum::to_i32;
    let _ = beni::RBignum::to_i64;
    let _ = beni::RBignum::to_i128;
    let _ = beni::RBignum::to_isize;
    let _ = beni::RBignum::to_u32;
    let _ = beni::RBignum::to_u64;
    let _ = beni::RBignum::to_u128;
    let _ = beni::RBignum::to_usize;
    let _ = beni::RBignum::is_negative;
}

/// The `bytes` dependency feature's inherent surface, gated as the
/// feature gates it.
#[cfg(feature = "bytes")]
#[test]
fn bytes_surface_is_reachable_from_outside() {
    let _ = RString::to_bytes;
}
