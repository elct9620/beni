# frozen_string_literal: true

require "test_helper"

module Beni
  # A release bound is written as the bound it states, as magnus writes
  # rb-sys's `ruby_gte_X_Y`: `mruby_gte_4_1`, never `not(mruby_lt_4_1)`.
  # Each ordering cfg has its complement among the others, so a negated
  # one is a second spelling of a condition already named, and the
  # surface gate reads an item behind `not(..)` as build-specific rather
  # than as gated on the release.
  class TestReleaseCfgs < Minitest::Test
    ROOT = File.expand_path("../..", __dir__)
    NEGATED = /\bnot\(\s*mruby_(?:lt|lte|gte|gt)_\d+_\d+\s*\)/

    def test_no_release_bound_is_negated
      negated = tracked_rust_files.flat_map do |path|
        File.foreach(File.join(ROOT, path)).with_index(1).filter_map do |line, number|
          "#{path}:#{number}" if line.match?(NEGATED)
        end
      end

      assert_empty negated, "a release bound negated rather than written as its complement"
    end

    private

    def tracked_rust_files
      IO.popen(["git", "-C", ROOT, "ls-files", "-z", "--", "*.rs"], &:read).split("\0")
    end
  end
end
