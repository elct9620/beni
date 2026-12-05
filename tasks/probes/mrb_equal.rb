# frozen_string_literal: true

# `mrb_equal`, reached through Array#index (`mrb_ary_index_m`,
# `vendor/mruby/src/array.c`), which calls it on 4.0 and 4.1.
# Array#include? does not: 4.0 defines it in Ruby, sending == instead.
probe("the same NaN object") { [Float::NAN].index(Float::NAN) }
probe("an Integer past 2**53 against the Float it rounds to") { [(2**53) + 1].index(((2**53) + 1).to_f) }
probe("a Bignum against the Float of its value") { [2**64].index((2**64).to_f) }
probe("an Integer against an equal Float") { [1].index(1.0) }
probe("an object whose == raises") do
  raising = Object.new
  def raising.==(_other)
    raise "=="
  end
  [raising].index(1)
end
