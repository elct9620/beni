//! The typed wrapper's test suite, run from consumer position.
//!
//! Carries no library surface of its own — the whole crate is the
//! suite, so the gate sits here rather than on each module below.
#![cfg(test)]

mod support;

mod arena_test;
mod arg_list_test;
mod args_test;
mod array_test;
mod ccontext_test;
mod class_test;
mod convert_test;
mod data_test;
#[cfg(mrb_debug_hook)]
mod debug_test;
mod define_test;
mod emergency_gc_test;
mod error_test;
mod exception_test;
mod factory_test;
#[cfg(feature = "fiber")]
mod fiber_test;
mod gem_test;
mod hash_test;
mod inspector_test;
// Two `f64`s outgrow a 32-bit target's inline-struct payload.
#[cfg(target_pointer_width = "64")]
mod inline_struct_test;
mod integer_test;
mod lazy_test;
mod length_limit_test;
mod load_test;
mod method_test;
mod name_test;
mod proc_test;
mod protect_test;
mod range_test;
mod reach_test;
mod registered_class_test;
mod release_test;
mod root_test;
mod scan_args_test;
mod smoke_test;
mod state_symbol_test;
mod state_test;
mod string_test;
mod surface_test;
mod symbol_test;
mod tagged_test;
mod try_convert_test;
mod typed_data_test;
mod user_data_test;
mod value_test;
#[cfg(mruby_gte_4_1)]
mod virtual_global_test;
mod wrap_test;
