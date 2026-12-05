# frozen_string_literal: true

# `mrb_ensure_integer_type`, reached through Kernel#Integer with a
# non-String argument (`mrb_f_integer`,
# `vendor/mruby/mrbgems/mruby-kernel-ext/src/kernel.c`) on 4.0 and 4.1.
probe("a fractional Float") { Integer(3.7) }
probe("NaN") { Integer(Float::NAN) }
probe("Infinity") { Integer(Float::INFINITY) }
probe("a Bignum") { Integer(2**64) }
probe("nil") { Integer(nil) }
