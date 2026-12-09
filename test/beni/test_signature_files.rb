# frozen_string_literal: true

require "test_helper"

module Beni
  # Each library file has its signature file at the mirrored path under
  # `sig/`, so a reader finds a file's types beside its name, and a file
  # added on one side alone fails here. `sig/patches/` types other
  # libraries, not this one.
  class TestSignatureFiles < Minitest::Test
    ROOT = File.expand_path("../..", __dir__)

    def test_every_library_file_has_a_mirrored_signature_file
      assert_equal stems("lib", "rb"), stems("sig", "rbs")
    end

    private

    def stems(dir, ext)
      base = File.join(ROOT, dir)
      Dir.glob("**/*.#{ext}", base: base)
         .reject { |path| path.start_with?("patches/") }
         .map { |path| path.delete_suffix(".#{ext}") }
         .sort
    end
  end
end
