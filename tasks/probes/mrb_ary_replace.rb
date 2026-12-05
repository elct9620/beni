# frozen_string_literal: true

# `mrb_ary_replace`, reached through Array#replace (`mrb_ary_replace_m`,
# `vendor/mruby/src/array.c`) on 4.0 and 4.1.
probe("a frozen array replaced with itself") do
  array = [1].freeze
  array.replace(array)
end
probe("a frozen array replaced with another") { [1].freeze.replace([2]) }
probe("an array replaced with one past the shared-copy length") do
  source = (0...30).to_a
  copy = [].replace(source)
  source[0] = :changed
  copy.first
end
