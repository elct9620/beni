# frozen_string_literal: true

# `mrb_undef_method_id`, reached through Module#undef_method
# (`mrb_mod_undef`, `vendor/mruby/src/class.c`) on 4.0 and 4.1.
parent = Class.new do
  def inherited_method; end
end
undefining = Class.new(parent) { undef_method :inherited_method }

probe("a name nothing defines") { Class.new.send(:undef_method, :absent_name) }
probe("a name a superclass defines") { Class.new(parent).send(:undef_method, :inherited_method) }
probe("a name a superclass already undefined") { Class.new(undefining).send(:undef_method, :inherited_method) }
