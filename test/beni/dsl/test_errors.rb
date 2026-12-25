# frozen_string_literal: true

require "test_helper"
require "beni"
require_relative "configuring"

module Beni
  module DSL
    # The definition-time error paths from SPEC.md's error table — every
    # malformed declaration fails inside the DSL run, before any task
    # exists.
    class TestErrors < Minitest::Test
      include Configuring

      def test_an_unknown_dependency_reference_fails
        error = assert_raises(Error) do
          configure { target(:wasi) { dependency "llvm" } }
        end

        assert_match(/llvm/, error.message)
        assert_match(/mruby/, error.message)
      end

      def test_an_unknown_dependency_definition_fails
        error = assert_raises(Error) do
          configure { dependency("llvm") { version "1" } }
        end

        assert_match(/llvm/, error.message)
      end

      def test_a_definition_naming_mruby_fails
        error = assert_raises(Error) do
          configure { dependency("mruby") { version "4.0.1" } }
        end

        assert_match(/mruby/, error.message)
        assert_match(/version/, error.message)
      end

      def test_a_definition_missing_sha256_fails
        error = assert_raises(Error) do
          configure { dependency("wasi-sdk") { version "30.0" } }
        end

        assert_match(/sha256/, error.message)
      end

      def test_a_definition_missing_every_field_fails
        error = assert_raises(Error) do
          configure { dependency("wasi-sdk") { nil } }
        end

        assert_match(/version/, error.message)
      end

      def test_a_block_carrying_dependency_inside_a_target_block_fails
        error = assert_raises(Error) do
          configure do
            target(:wasi) { dependency("wasi-sdk") { version "30.0" } }
          end
        end

        assert_match(/block/, error.message)
      end

      def test_a_block_less_dependency_at_the_top_level_fails
        error = assert_raises(Error) do
          configure { dependency "wasi-sdk" }
        end

        assert_match(/block/, error.message)
      end

      def test_duplicate_dependency_definitions_fail
        error = assert_raises(Error) { configure_duplicate_wasi_definitions }

        assert_match(/duplicate/, error.message)
      end

      def test_duplicate_target_declarations_fail
        error = assert_raises(Error) do
          configure do
            target :host
            target "host"
          end
        end

        assert_match(/duplicate/, error.message)
      end

      def test_duplicate_scalar_settings_fail
        %i[version build_config vendor_dir].each do |setting|
          error = assert_raises(Error) do
            configure do
              public_send(setting, "first")
              public_send(setting, "second")
            end
          end

          assert_match(/duplicate/, error.message)
          assert_match(/#{setting}/, error.message)
        end
      end

      def test_a_duplicate_field_inside_a_definition_block_fails
        error = assert_raises(Error) do
          configure do
            dependency("wasi-sdk") do
              version "30.0"
              version "31.0"
            end
          end
        end

        assert_match(/duplicate/, error.message)
      end

      private

      # Two definitions naming the same dependency — SPEC's
      # duplicate-definition error row.
      def configure_duplicate_wasi_definitions
        configure do
          2.times do
            dependency("wasi-sdk") do
              version "30.0"
              sha256 "x"
            end
          end
        end
      end
    end
  end
end
