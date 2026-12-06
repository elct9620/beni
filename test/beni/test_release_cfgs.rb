# frozen_string_literal: true

require "test_helper"

module Beni
  # A release bound is written as the bound it states, as magnus writes
  # rb-sys's `ruby_gte_X_Y`: `mruby_gte_4_1`, never `not(mruby_lt_4_1)`.
  # Each ordering cfg has its complement among the others, so a negated
  # one is a second spelling of a condition already named, and the
  # surface gate reads an item behind `not(..)` as build-specific rather
  # than as gated on the release.
  #
  # A release difference sits where it happens, as magnus places it: the
  # cfg marks the differing statement (`Range::excl`) or a pair of items
  # sharing one name (`RFile::as_raw_fd`). An item is named for what it
  # does, never for a release: which call differs on which release is a
  # fact of that call, which a release-named item takes out of its sight.
  class TestReleaseCfgs < Minitest::Test
    ROOT = File.expand_path("../..", __dir__)
    NEGATED = /\bnot\(\s*mruby_(?:lt|lte|gte|gt)_\d+_\d+\s*\)/
    RELEASE_NAMED = /
      \b(?:fn|struct|enum|trait|type|const|static|mod|macro_rules!)\s+
      \w*(?:\d+_\d+|(?:gte|lte|lt|gt)_\d)
    /x

    def test_no_release_bound_is_negated
      negated = tracked_rust_files.flat_map do |path|
        File.foreach(File.join(ROOT, path)).with_index(1).filter_map do |line, number|
          "#{path}:#{number}" if line.match?(NEGATED)
        end
      end

      assert_empty negated, "a release bound negated rather than written as its complement"
    end

    def test_no_item_is_named_after_a_release
      named = tracked_rust_files.flat_map do |path|
        File.foreach(File.join(ROOT, path)).with_index(1).filter_map do |line, number|
          "#{path}:#{number}" if line.match?(RELEASE_NAMED)
        end
      end

      assert_empty named, "an item named after an mruby release rather than for what it does"
    end

    private

    def tracked_rust_files
      IO.popen(["git", "-C", ROOT, "ls-files", "-z", "--", "*.rs"], &:read).split("\0")
    end
  end
end
