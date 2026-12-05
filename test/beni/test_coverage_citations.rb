# frozen_string_literal: true

require "test_helper"
require "tmpdir"

require_relative "../../tasks/support/beni_coverage"

# A citation of mruby's source holds when some supported release's file
# carries every symbol it names. Two trees stand in for two releases:
# mrb_both is defined in each, mrb_old only in the first.
class TestCoverageCitations < Minitest::Test
  # Spelled apart so this file's own text cites nothing.
  V = %w[vendor mruby].join("/")
  SRC = "#{V}/src".freeze

  def setup
    @root = Dir.mktmpdir
    @trees = { "old" => "mrb_both mrb_old\nclass NameError\n  def initialize",
               "new" => "mrb_both" }.map do |name, source|
      File.join(@root, name).tap do |tree|
        FileUtils.mkdir_p(File.join(tree, "src"))
        File.write(File.join(tree, "src", "x.c"), source)
      end
    end
  end

  def teardown
    FileUtils.remove_entry(@root)
  end

  def test_a_symbol_its_file_holds_on_every_release_holds
    assert_empty drift("(`mrb_both`, `#{SRC}/x.c`)")
  end

  def test_a_symbol_one_release_holds_holds
    assert_empty drift("(`mrb_old`, `#{SRC}/x.c`)")
  end

  def test_several_symbols_and_a_comment_break_are_read_together
    assert_empty drift("(`mrb_both`,\n/// `mrb_old`, `#{SRC}/x.c`)")
  end

  def test_a_ruby_method_is_read_by_its_class_and_name
    assert_empty drift("(`NameError#initialize`, `#{SRC}/x.c`)")
  end

  def test_a_symbol_no_release_holds_is_reported_alone
    assert_equal ["f: mrb_gone not found in vendor/mruby/src/x.c on any supported release"],
                 drift("(`mrb_both`, `mrb_gone`, `#{SRC}/x.c`)")
  end

  def test_a_file_no_release_has_is_reported
    assert_equal ["f: mrb_both not found in vendor/mruby/src/y.c on any supported release"],
                 drift("(`mrb_both`, `#{SRC}/y.c`)")
  end

  def test_a_file_cited_without_a_symbol_is_reported
    assert_equal ["f: vendor/mruby/src/x.c is cited without a symbol"], drift("(`#{SRC}/x.c`)")
  end

  def test_a_path_placeholder_is_no_citation
    assert_empty drift("(`symbol`, `#{V}/<path>`)")
  end

  def test_the_cited_names_are_the_c_symbols_without_ruby_methods
    assert_equal %w[mrb_both mrb_old MRB_ENV_LEN],
                 BeniCoverage::Citations.named("(`mrb_both`,\n/// `mrb_old`, `#{SRC}/x.c`) " \
                                               "(`NameError#initialize`, `MRB_ENV_LEN`, `#{SRC}/x.c`)")
  end

  private

  def drift(text)
    BeniCoverage::Citations.drift("f", text, @trees)
  end
end
