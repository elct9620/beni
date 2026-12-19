# frozen_string_literal: true

require "test_helper"
require "beni/vendor"
require_relative "environment_overrides"

module Beni
  class TestVendor < Minitest::Test
    include EnvironmentOverrides

    VENDOR_DIR = "/tmp/beni-vendor-test"

    def test_factories_anchor_on_vendor_dir
      toolchains = [Vendor.mruby(vendor_dir: VENDOR_DIR), Vendor.wasi_sdk(vendor_dir: VENDOR_DIR),
                    Vendor.prism(vendor_dir: VENDOR_DIR, version: "abc123", sha256: "cafe")]

      assert(toolchains.all? { |t| t.final_dir.start_with?(VENDOR_DIR) })
    end

    def test_built_in_pairs_cover_every_toolchain_outside_the_mruby_source
      paired = Vendor::TOOLCHAIN_FACTORIES.keys - Vendor::MRUBY_SOURCE_PARTS

      assert_equal paired.sort, Vendor::BUILT_IN_PAIRS.keys.sort
      assert_equal Vendor::MRUBY_SOURCE_PARTS.sort, Vendor::MRUBY_SOURCE_PAIRS.keys.sort
    end

    def test_every_release_of_the_4_1_series_has_the_prism_pair_its_compiler_needs
      pairs = %w[4.1.0-rc2 4.1.0 4.1.1].map { |version| Vendor.source_part_pair("prism", version) }

      assert_equal ["c0e37816e97e23e92524a4070e1b99a4025bc63f"], pairs.map { |pair| pair.fetch(:version) }.uniq
    end

    def test_a_version_vendoring_no_source_part_has_no_pair
      assert_nil Vendor.source_part_pair("prism", "4.0.0")
      assert_nil Vendor.source_part_pair("wasi-sdk", "4.1.0")
    end

    def test_prism_stages_where_the_compiler_gem_reads_its_submodule_from
      toolchain = Vendor.prism(vendor_dir: VENDOR_DIR, version: "abc123", sha256: "cafe")

      assert_equal File.join(VENDOR_DIR, "mruby", "mrbgems", "mruby-compiler", "lib", "prism"), toolchain.final_dir
      assert_equal "https://github.com/ruby/prism/archive/abc123.tar.gz", toolchain.url
      assert_equal "cafe", toolchain.expected_sha256
    end

    def test_wasi_sdk_vendors_a_checksum_per_tarball_of_its_built_in_pair
      checksums = Vendor::BUILT_IN_PAIRS.fetch("wasi-sdk").fetch(:sha256)

      assert_equal %w[arm64-linux arm64-macos x86_64-linux x86_64-macos], checksums.keys.sort
    end

    def test_build_platform_derives_one_spelling_per_architecture_and_os
      # Both arm64 and aarch64 spellings resolve on each OS.
      assert_equal "arm64-macos", Vendor.build_platform("arm64-darwin23")
      assert_equal "arm64-macos", Vendor.build_platform("aarch64-darwin23")
      assert_equal "x86_64-macos", Vendor.build_platform("x86_64-darwin22")
      assert_equal "arm64-linux", Vendor.build_platform("aarch64-linux-gnu")
      assert_equal "arm64-linux", Vendor.build_platform("arm64-linux")
      assert_equal "x86_64-linux", Vendor.build_platform("x86_64-linux-gnu")
      # RubyInstaller spells x86_64 as x64 and names the runtime, not the OS.
      assert_equal "x86_64-windows", Vendor.build_platform("x64-mingw-ucrt")
      assert_equal "arm64-windows", Vendor.build_platform("aarch64-mingw-ucrt")
    end

    def test_build_platform_names_a_host_no_toolchain_vendors_a_tarball_for
      assert_equal "riscv64-linux", Vendor.build_platform("riscv64-linux")
      assert_equal "x86_64-freebsd14", Vendor.build_platform("x86_64-freebsd14")
    end

    def test_a_platform_keyed_pair_without_this_platform_names_it_rather_than_substituting
      version = Vendor::BUILT_IN_PAIRS.fetch("wasi-sdk").fetch(:version)

      checksum = Vendor.built_in_sha256("wasi-sdk", version, "x86_64-windows")

      assert_equal Vendor::UnvendoredChecksum.new(name: "wasi-sdk", version:, platform: "x86_64-windows"), checksum
      assert_includes checksum.message, "wasi-sdk"
      assert_includes checksum.message, "x86_64-windows"
    end

    def test_platform_sha256_answers_a_single_checksum_on_every_platform
      assert_equal "cafe", Vendor.platform_sha256("cafe", name: "demo-kit", version: "1.0", platform: "riscv64-linux")
    end

    def test_platform_sha256_picks_the_platform_entry_of_a_table
      table = { "arm64-macos" => "beef", "x86_64-linux" => "cafe" }

      assert_equal "cafe", Vendor.platform_sha256(table, name: "demo-kit", version: "1.0", platform: "x86_64-linux")
    end

    def test_dependencies_registry_implies_mruby_for_wasi_sdk
      assert_equal %w[mruby], Vendor::DEPENDENCIES.fetch("wasi-sdk")
    end

    def test_mruby_defaults_to_its_built_in_pair
      toolchain = Vendor.mruby(vendor_dir: VENDOR_DIR)
      pair = Vendor::BUILT_IN_PAIRS.fetch("mruby")

      assert_equal "#{pair.fetch(:version)}.tar.gz", toolchain.tarball_name
      assert_equal "mruby-#{pair.fetch(:version)}", toolchain.top_level_dir
      assert_equal pair.fetch(:sha256), toolchain.expected_sha256
    end

    def test_mruby_at_a_non_default_version_falls_to_tofu_pinning
      toolchain = Vendor.mruby(vendor_dir: VENDOR_DIR, version: "4.0.1")

      assert_equal "4.0.1.tar.gz", toolchain.tarball_name
      assert_equal "mruby-4.0.1", toolchain.top_level_dir
      assert_nil toolchain.expected_sha256
    end

    def test_wasi_sdk_defaults_to_the_build_platform_entry_of_its_built_in_pair
      toolchain = Vendor.wasi_sdk(vendor_dir: VENDOR_DIR)
      pair = Vendor::BUILT_IN_PAIRS.fetch("wasi-sdk")

      assert_includes toolchain.tarball_name, pair.fetch(:version)
      assert_includes toolchain.tarball_name, Vendor::BUILD_PLATFORM
      assert_equal pair.fetch(:sha256).fetch(Vendor::BUILD_PLATFORM), toolchain.expected_sha256
    end

    def test_wasi_sdk_override_replaces_version_and_checksum_together
      toolchain = Vendor.wasi_sdk(vendor_dir: VENDOR_DIR, version: "30.0", sha256: "cafe")

      assert_equal "wasi-sdk-30.0-#{Vendor::BUILD_PLATFORM}.tar.gz", toolchain.tarball_name
      assert_includes toolchain.url, "/wasi-sdk-30/"
      assert_equal "cafe", toolchain.expected_sha256
    end

    def test_base_url_for_strips_trailing_slash_from_override
      with_env("BENI_VENDOR_BASE_URL" => "http://127.0.0.1:8080/fixtures/") do
        assert_equal "http://127.0.0.1:8080/fixtures", Vendor.base_url_for("https://example.invalid")
      end
    end
  end
end
