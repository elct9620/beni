# frozen_string_literal: true

require "test_helper"
require "tmpdir"

require_relative "../../tasks/support/beni_coverage"

# Two trees stand in for two mruby releases: a forwarder that reads the
# same in both, over a static helper and an exported function.
class TestCoverageCalleeDiff < Minitest::Test
  SOURCE = <<~C
    static int
    helper(int n)
    {
      %<helper>s
    }

    MRB_API int
    mrb_kept(int n)
    {
      return n;
    }

    MRB_API int
    mrb_forward(int n)
    {
      return helper(n) + mrb_kept(n);
    }
  C

  def setup
    @root = Dir.mktmpdir
  end

  def teardown
    FileUtils.remove_entry(@root)
  end

  def test_a_held_definition_lists_the_changed_functions_it_calls
    trees = write_trees("return 0;", "check(n); return 0;")

    assert_equal [BeniCoverage::CalleeDiff::Callee.new(name: "mrb_forward", changed: %w[helper])], callees(trees)
  end

  def test_a_static_callee_is_read_from_the_callers_own_file
    trees = write_trees("return 0;", "return 0;")
    write(trees.last, "src/z.c", "static int\nhelper(int n)\n{\n  other(n);\n}\n")

    assert_empty callees(trees)
  end

  private

  def callees(trees)
    BeniCoverage::ReleaseDiff.compare(%w[mrb_forward mrb_kept], trees).callees
  end

  def write_trees(*helpers)
    %w[old new].zip(helpers).map do |name, helper|
      File.join(@root, name).tap { |tree| write(tree, "src/y.c", format(SOURCE, helper:)) }
    end
  end

  def write(tree, path, source)
    full = File.join(tree, path)
    FileUtils.mkdir_p(File.dirname(full))
    File.write(full, source)
  end
end
