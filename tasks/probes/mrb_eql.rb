# frozen_string_literal: true

# `mrb_eql`, reached through Struct#eql? (`mrb_struct_eql`,
# `vendor/mruby/mrbgems/mruby-struct/src/struct.c`), which calls it on each
# member pair on 4.0 and 4.1.
Member = Struct.new(:value)
probe("the same NaN object") { Member.new(Float::NAN).eql?(Member.new(Float::NAN)) }
probe("an Integer against an equal Float") { Member.new(1).eql?(Member.new(1.0)) }
probe("two equal Strings") { Member.new("a".dup).eql?(Member.new("a".dup)) }
probe("a String subclass whose eql? raises") do
  raising = Class.new(String) do
    def eql?(_other)
      raise "eql?"
    end
  end
  Member.new(raising.new("a")).eql?(Member.new("a".dup))
end
