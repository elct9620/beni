# frozen_string_literal: true

require "test_helper"

module Beni
  # Every documentation example in the crates compiles, so an example a
  # change to the API breaks fails `cargo test --doc` instead of
  # misleading the reader who copies it. A fragment takes its setup as
  # hidden `# ` lines, as magnus's examples do, rather than an `ignore`
  # fence nothing checks.
  class TestDocExamples < Minitest::Test
    ROOT = File.expand_path("../..", __dir__)

    def test_no_documentation_example_is_ignored
      ignored = Dir.glob(File.join(ROOT, "crates", "*", "{src,build}", "**", "*.rs")).flat_map do |path|
        File.foreach(path).with_index(1).filter_map do |line, number|
          "#{path.delete_prefix("#{ROOT}/")}:#{number}" if line.match?(%r{\A\s*//[/!]\s*```ignore\b})
        end
      end

      assert_empty ignored, "documentation examples fenced as `ignore`"
    end
  end
end
