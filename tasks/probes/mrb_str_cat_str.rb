# frozen_string_literal: true

# `mrb_str_cat_str`, reached through String#<< (`str_concat_m`,
# `vendor/mruby/mrbgems/mruby-string-ext/src/string.c`) on 4.0 and 4.1.
probe("an empty String appended to a frozen one") { "a".dup.freeze << "" }
probe("a frozen String appended to itself") do
  string = "a".dup.freeze
  string << string
end
probe("a String appended to itself") do
  string = "ab".dup
  string << string
end
