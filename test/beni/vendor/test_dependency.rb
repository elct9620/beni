# frozen_string_literal: true

require "test_helper"
require "tmpdir"
require "beni/vendor"
require_relative "../environment_overrides"
require_relative "../fixtures"
require_relative "demo_kit"

module Beni
  module Vendor
    class TestDependency < Minitest::Test
      include EnvironmentOverrides
      include Fixtures

      def setup
        @dir = Dir.mktmpdir("beni-dependency")
        @vendor_dir = File.join(@dir, "vendor")
        @dependency = build_dependency(expected_sha256: nil)
      end

      def teardown
        FileUtils.remove_entry(@dir)
      end

      def test_task_name_maps_dashes_to_underscores
        assert_equal :demo_kit, @dependency.task_name
      end

      def test_url_joins_base_url_and_tarball_name
        assert_equal "https://example.invalid/releases/demo-kit-1.0.tar.gz", @dependency.url
      end

      def test_url_honors_base_url_override
        with_env("BENI_VENDOR_BASE_URL" => "http://127.0.0.1:8080/fixtures/") do
          assert_equal "http://127.0.0.1:8080/fixtures/demo-kit-1.0.tar.gz", @dependency.url
        end
      end

      def test_final_dir_and_tarball_path_are_anchored_on_vendor_dir
        assert_equal File.join(@vendor_dir, "demo-kit"), @dependency.final_dir
        assert_equal File.join(@vendor_dir, ".cache", "demo-kit-1.0.tar.gz"), @dependency.tarball_path
      end

      def test_install_verifies_and_unpacks_cached_tarball
        put_fixture_tarball_in_cache

        capture_io { @dependency.install }

        assert_equal "hello", File.read(File.join(@dependency.final_dir, "README"))
        assert_path_exists "#{@dependency.tarball_path}.sha256"
      end

      def test_install_accepts_a_tarball_matching_expected_sha256
        put_fixture_tarball_in_cache
        dependency = build_dependency(expected_sha256: Digest::SHA256.file(@dependency.tarball_path).hexdigest)

        capture_io { dependency.install }

        assert_equal "hello", File.read(File.join(dependency.final_dir, "README"))
      end

      def test_install_establishes_a_fresh_pin_after_the_vendor_tree_is_clobbered
        put_fixture_tarball_in_cache
        capture_io { @dependency.install }
        first_pin = File.read("#{@dependency.tarball_path}.sha256")

        FileUtils.rm_rf(@vendor_dir)
        put_fixture_tarball_in_cache(content: "hello v2")
        capture_io { @dependency.install }

        refute_equal first_pin, File.read("#{@dependency.tarball_path}.sha256")
        assert_equal "hello v2", File.read(File.join(@dependency.final_dir, "README"))
      end

      def test_install_aborts_on_expected_sha256_mismatch_without_unpacking
        put_fixture_tarball_in_cache
        dependency = build_dependency(expected_sha256: "0" * 64)

        error = assert_raises(Beni::Error) { dependency.install }

        assert_match(/checksum mismatch/, error.message)
        refute_path_exists dependency.final_dir
      end

      private

      def build_dependency(expected_sha256:)
        Dependency.new(**DEMO_KIT, vendor_dir: @vendor_dir, expected_sha256:)
      end

      def put_fixture_tarball_in_cache(content: "hello")
        pack_tarball(@dependency.tarball_path, File.join(@dir, "src"), "demo-kit-1.0", "README" => content)
      end
    end
  end
end
