# frozen_string_literal: true

# `mrb_ary_splice`, reached through Array#[]= with a start and a length
# (`mrb_ary_aset`, `vendor/mruby/src/array.c`) on 4.0 and 4.1.
probe("an array spliced into itself past the shared-copy length") do
  array = (0...30).to_a
  array[1, 0] = array
  [array.size, array.first(3), array.last]
end
probe("a start past the end") do
  array = [1]
  array[3, 0] = [2]
  array
end
probe("a start before the beginning") { [1][-3, 1] = [2] }
probe("a frozen array") { [1].freeze[0, 1] = [2] }
