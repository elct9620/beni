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
    @trees = %w[old new].zip(["return 0;", "check(n); return 0;"]).map do |name, helper|
      File.join(@root, name).tap do |tree|
        FileUtils.mkdir_p(File.join(tree, "src"))
        File.write(File.join(tree, "src/y.c"), format(SOURCE, helper:))
      end
    end
  end

  def teardown
    FileUtils.remove_entry(@root)
  end

  def test_a_held_definition_lists_the_changed_functions_it_calls
    assert_equal [BeniCoverage::CalleeDiff::Callee.new(name: "mrb_forward", changed: %w[helper])],
                 BeniCoverage::ReleaseDiff.compare(%w[mrb_forward mrb_kept], @trees).callees
  end
end
