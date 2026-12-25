# frozen_string_literal: true

module Beni
  module Vendor
    # The checksum a platform-keyed built-in pair or dependency definition
    # lacks for the build platform. It stands in for the checksum until
    # setup, which rejects it before anything downloads, so the tasks
    # still load there.
    class UnvendoredChecksum < Data.define(:name, :version, :platform)
      def message
        "[beni] #{name} #{version} has no checksum for build platform #{platform}; " \
          "give its dependency definition a sha256 for this platform"
      end
    end
  end
end
