# frozen_string_literal: true

require "test_helper"

module Beni
  # A citation of mruby's source names the symbol carrying the evidence,
  # (`symbol`, `vendor/mruby/<path>`), never a line: a line holds on one
  # release, and the supported range spans several. A path followed by a
  # line, or a C source or header named with a line or the lines it
  # spans, fails here; a backtrace entry such as a bare script name and
  # line is neither.
  class TestSourceCitations < Minitest::Test
    ROOT = File.expand_path("../..", __dir__)
    LINE_CITATION = %r{
      (?:[\w.-]+/)+[\w.-]+\.[a-z]+:\d+        # path:line
      | \b[\w-]+\.[chy]:\d+                   # source:line
      | \b[\w-]+\.[chy]>?`?,?\s+lines?\s+\d+  # source, then line N
      | \blines\s+\d+-\d+                      # a span of lines
    }x

    def test_no_tracked_file_cites_source_by_line
      cited = tracked_text_files.flat_map do |path|
        File.foreach(File.join(ROOT, path)).with_index(1).filter_map do |line, number|
          "#{path}:#{number}" if line.match?(LINE_CITATION)
        end
      end

      assert_empty cited, "source cited by line rather than by symbol"
    end

    private

    def tracked_text_files
      IO.popen(["git", "-C", ROOT, "ls-files", "-z"], &:read).split("\0").select do |path|
        full = File.join(ROOT, path)
        File.file?(full) && !File.binread(full, 8192).include?("\0")
      end
    end
  end
end
