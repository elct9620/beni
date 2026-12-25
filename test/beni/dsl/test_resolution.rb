# frozen_string_literal: true

require "test_helper"
require "beni"
require_relative "configuring"

module Beni
  module DSL
    # Reference-driven dependency selection and version pairing — the
    # Configuration the task-definition phase consumes.
    class TestResolution < Minitest::Test
      include Configuring

      def test_zero_declarations_resolve_to_the_host_target_and_mruby_built_in_pair
        configuration = configure
        pair = Vendor::BUILT_IN_PAIRS.fetch("mruby")
        mruby = configuration.dependencies.fetch(0)

        assert_equal %w[host], configuration.targets
        assert_equal %w[mruby], configuration.dependencies.map(&:name)
        assert_equal pair.fetch(:version), mruby.version
        assert_equal pair.fetch(:sha256), mruby.sha256
      end

      def test_a_dependency_reference_selects_the_dependency_with_transitive_mruby
        configuration = configure do
          target(:wasi) { dependency "wasi-sdk" }
        end

        assert_equal %w[mruby wasi-sdk], configuration.dependencies.map(&:name).sort
      end

      def test_wasi_sdk_selection_defaults_to_the_built_in_pair_of_the_build_platform
        configuration = configure do
          target(:wasi) { dependency "wasi-sdk" }
        end
        pair = Vendor::BUILT_IN_PAIRS.fetch("wasi-sdk")
        selected = configuration.dependencies.find { |dependency| dependency.name == "wasi-sdk" }

        assert_equal pair.fetch(:version), selected.version
        assert_equal pair.fetch(:sha256).fetch(Vendor::BUILD_PLATFORM), selected.sha256
      end

      def test_a_definition_replaces_the_built_in_pair_for_a_referenced_dependency
        selected = configuration_with_wasi_override.dependencies.find { |dependency| dependency.name == "wasi-sdk" }

        assert_equal "30.0", selected.version
        assert_equal "cafe", selected.sha256
      end

      def test_a_definition_nothing_references_is_inert
        configuration = configure do
          dependency "wasi-sdk" do
            version "30.0"
            sha256 "cafe"
          end
        end

        assert_equal %w[mruby], configuration.dependencies.map(&:name)
      end

      def test_referencing_mruby_is_legal_redundancy
        configuration = configure do
          target(:host) { dependency "mruby" }
        end

        assert_equal %w[mruby], configuration.dependencies.map(&:name)
      end

      def test_a_repeated_reference_is_idempotent
        configuration = configure do
          target :wasi do
            dependency "wasi-sdk"
            dependency "wasi-sdk"
          end
        end

        assert_equal(1, configuration.dependencies.map(&:name).count { |name| name == "wasi-sdk" })
      end

      def test_mruby_version_reads_the_versioned_head_of_the_selection
        configuration = configure do
          version "3.2.0"
          target(:wasi) { dependency "wasi-sdk" }
        end

        # mruby leads the selection, so the configured version surfaces
        # as the head's even when other dependencies are selected.
        assert_equal "mruby", configuration.dependencies.first.name
        assert_equal "3.2.0", configuration.mruby_version
      end

      def test_a_symbol_dependency_name_normalizes_like_a_string
        configuration = configure do
          target(:wasi) { dependency :"wasi-sdk" }

          # A symbol definition keys the same as the string reference, so
          # the override still applies — the name normalizes like `target`.
          dependency :"wasi-sdk" do
            version "30.0"
            sha256 "cafe"
          end
        end
        selected = configuration.dependencies.find { |dependency| dependency.name == "wasi-sdk" }

        assert_equal %w[mruby wasi-sdk], configuration.dependencies.map(&:name).sort
        assert_equal "30.0", selected.version
      end

      private

      # A wasi target referencing wasi-sdk plus a definition overriding
      # its built-in pair — the override path.
      def configuration_with_wasi_override
        configure do
          target(:wasi) { dependency "wasi-sdk" }

          dependency "wasi-sdk" do
            version "30.0"
            sha256 "cafe"
          end
        end
      end
    end
  end
end
