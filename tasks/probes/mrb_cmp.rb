# frozen_string_literal: true

# `mrb_cmp`, reached through Array#<=> (`mrb_ary_cmp`,
# `vendor/mruby/src/array.c`), which calls it on each element pair on 4.0
# and 4.1.
probe("a number against NaN") { [1] <=> [Float::NAN] }
probe("NaN against a number") { [Float::NAN] <=> [1] }
probe("the same NaN object") do
  left, right = Array.new(2) { [Float::NAN] }
  left <=> right
end
probe("a String against an Integer") { ["a"] <=> [1] }
probe("an Integer against a Bignum") { [1] <=> [2**64] }
