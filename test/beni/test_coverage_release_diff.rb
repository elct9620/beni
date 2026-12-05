# frozen_string_literal: true

require "test_helper"
require "tmpdir"

require_relative "../../tasks/support/beni_coverage"

# Two trees stand in for two mruby releases, and a crate source and the
# beni-sys sources for what beni calls.
class TestCoverageReleaseDiff < Minitest::Test
  OLD = <<~C
    MRB_API void
    mrb_kept(mrb_state *mrb)
    {
      /* says why */
      run(mrb);
    }

    static mrb_int
    mrb_edited(mrb_state *mrb, mrb_int n)
    {
      if (n) { return 1; }
      return 0;
    }
  C

  NEW = <<~C
    MRB_API void
    mrb_kept(mrb_state *mrb)
    {
      // says it otherwise
      run(mrb);
    }

    static mrb_int
    mrb_edited(mrb_state *mrb, mrb_int n)
    {
      check(mrb);
      if (n) { return 1; }
      return 0;
    }

    void mrb_added(mrb_state *mrb) { run(mrb); }
  C

  def setup
    @root = Dir.mktmpdir
    @trees = { "old" => OLD, "new" => NEW }.map do |name, source|
      File.join(@root, name).tap { |tree| write(tree, "src/x.c", source) }
    end
  end

  def teardown
    FileUtils.remove_entry(@root)
  end

  def test_a_body_differing_only_in_comments_and_spacing_is_the_same
    assert_equal %w[mrb_kept], compare(%w[mrb_kept]).same
  end

  def test_a_changed_body_counts_the_statements_it_gained_and_lost
    assert_equal [change("mrb_edited", 1, 0)], compare(%w[mrb_edited]).changed
  end

  def test_a_function_one_release_adds_has_changed
    assert_equal [change("mrb_added", 3, 0)], compare(%w[mrb_added]).changed
  end

  def test_a_name_neither_tree_defines_is_undefined
    assert_equal %w[MRB_MACRO_P], compare(%w[MRB_MACRO_P]).undefined
  end

  def test_a_header_inline_is_compared_across_its_variants
    header("#ifdef A\nMRB_INLINE int mrb_tag(mrb_value o) { return o.tt; }\n#else\n" \
           "MRB_INLINE int mrb_tag(mrb_value o) { return o.w; }\n#endif\n",
           "#ifdef A\nMRB_INLINE int mrb_tag(mrb_value o) { return o.tt; }\n#else\n" \
           "MRB_INLINE int mrb_tag(mrb_value o) { return lut[o.w]; }\n#endif\n")

    assert_equal [change("mrb_tag", 1, 1)], compare(%w[mrb_tag]).changed
  end

  def test_a_function_like_macro_is_compared_across_continued_lines
    header("#define RLEN(a) \\\n  ((a)->len)\n#define RSAME(a) ((a)->x)\n",
           "#define RLEN(a) \\\n  ((a)->as.len)\n#define RSAME(a) ((a)->x)\n")
    result = compare(%w[RLEN RSAME])

    assert_equal [%w[RLEN], %w[RSAME]], [result.changed.map(&:name), result.same]
  end

  def test_a_definition_written_through_a_macro_compares_the_macro_with_it
    use = "DEFINE_READ(\n  MRB_API int mrb_read(mrb_state *mrb, int n),\n  read(mrb, n))\n"
    @trees.zip(["", "check(n); "]).each do |tree, guard|
      write(tree, "src/load.c", "#define DEFINE_READ(decl, call) decl { #{guard}return call; }\n#{use}")
    end

    assert_equal %w[mrb_read], compare(%w[mrb_read]).changed.map(&:name)
  end

  def test_a_tool_source_is_not_the_library
    write(@trees.last, "mrbgems/mruby-bin-x/tools/x/x.c", "void mrb_kept(void) { stub(); }\n")

    assert_equal %w[mrb_kept], compare(%w[mrb_kept]).same
  end

  def test_called_names_come_from_sys_calls_and_shim_calls
    crate = File.join(@root, "crate")
    sys = File.join(@root, "sys")
    write(crate, "lib.rs", "unsafe { sys::mrb_kept(mrb) };\n// sys::mrb_mentioned(mrb)\nmrb_bare(mrb);\n" \
                           "unsafe { sys::mrb_helper() };\nunsafe { sys::mrb_shim_func(mrb) };\n")
    write(sys, "wrapper.h", "/* mrb_noted(mrb) */\nstatic inline int\nmrb_shim_func(mrb_state *mrb)\n" \
                            "{ mrb_edited(mrb, 1); return RLEN(a); }\n")
    write(sys, "lib.rs", "pub fn mrb_helper() -> mrb_aspec { 0 }\n")

    assert_equal %w[RLEN mrb_edited mrb_kept], BeniCoverage::ReleaseDiff.called(crate, sys)
  end

  private

  def compare(names)
    BeniCoverage::ReleaseDiff.compare(names, @trees)
  end

  def change(name, added, removed)
    BeniCoverage::ReleaseDiff::Change.new(name:, added:, removed:)
  end

  def header(old, new)
    @trees.zip([old, new]).each { |tree, source| write(tree, "include/mruby/x.h", source) }
  end

  def write(tree, path, source)
    full = File.join(tree, path)
    FileUtils.mkdir_p(File.dirname(full))
    File.write(full, source)
  end
end
