# frozen_string_literal: true

# `mrb_obj_id`, reached through Kernel#object_id (`mrb_obj_id_m`,
# `vendor/mruby/src/kernel.c`) on 4.0 and 4.1. Each case answers whether
# its values share one id.
def one_id?(*values)
  values.map(&:object_id).uniq.size == 1
end

probe("two NaN values") { one_id?(Float::NAN, 0.0 / 0.0) }
probe("two equal Floats made apart") { one_id?(2.5, 5.0 / 2) }
probe("two distinct objects") { one_id?(Object.new, Object.new) }
