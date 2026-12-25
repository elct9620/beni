# frozen_string_literal: true

require "test_helper"
require "beni"
require_relative "configuring"

module Beni
  module DSL
    # A dependency definition carrying one checksum per build platform
    # resolves to the build platform's, as a per-platform built-in pair
    # does.
    class TestPerPlatformDefinition < Minitest::Test
      include Configuring

      def test_a_per_platform_definition_selects_the_build_platform_checksum
        selected = wasi_sdk_defined_with(Vendor::BUILD_PLATFORM => "beef", "riscv64-none" => "cafe")

        assert_equal "beef", selected.sha256
      end

      def test_a_per_platform_definition_without_the_build_platform_names_it_rather_than_substituting
        selected = wasi_sdk_defined_with("riscv64-none" => "cafe")

        expected = Vendor::UnvendoredChecksum.new(name: "wasi-sdk", version: "30.0", platform: Vendor::BUILD_PLATFORM)
        assert_equal expected, selected.sha256
      end

      def test_a_per_platform_definition_reads_symbol_keys_as_platform_names
        selected = wasi_sdk_defined_with(Vendor::BUILD_PLATFORM.to_sym => "beef")

        assert_equal "beef", selected.sha256
      end

      private

      def wasi_sdk_defined_with(checksum)
        configuration = configure do
          target(:wasi) { dependency "wasi-sdk" }
          dependency "wasi-sdk" do
            version "30.0"
            sha256 checksum
          end
        end
        configuration.dependencies.find { |dependency| dependency.name == "wasi-sdk" }
      end
    end
  end
end
