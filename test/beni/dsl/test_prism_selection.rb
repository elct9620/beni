# frozen_string_literal: true

require "test_helper"
require "beni"
require_relative "configuring"

module Beni
  module DSL
    # prism completes the mruby source: the release series' built-in pair
    # or a top-level definition selects it, and no reference reaches it.
    class TestPrismSelection < Minitest::Test
      include Configuring

      def test_a_version_with_a_built_in_prism_pair_selects_prism_with_it
        configuration = configure { version "4.1.1" }
        pair = Vendor.source_part_pair("prism", "4.1.1")

        assert_equal %w[mruby prism], configuration.dependencies.map(&:name)
        assert_equal [pair.fetch(:version), pair.fetch(:sha256)], pair_of(configuration)
      end

      def test_a_version_without_a_built_in_prism_pair_leaves_prism_unselected
        configuration = configure { version "4.0.0" }

        assert_equal %w[mruby], configuration.dependencies.map(&:name)
      end

      def test_a_prism_definition_selects_prism_with_its_own_pair
        configuration = configure do
          version "4.0.0"
          dependency "prism" do
            version "abc123"
            sha256 "cafe"
          end
        end

        assert_equal %w[mruby prism], configuration.dependencies.map(&:name)
        assert_equal %w[abc123 cafe], pair_of(configuration)
      end

      def test_a_prism_definition_replaces_the_built_in_pair
        configuration = configure do
          version "4.1.1"
          dependency "prism" do
            version "abc123"
            sha256 "cafe"
          end
        end

        assert_equal %w[abc123 cafe], pair_of(configuration)
      end

      def test_a_dependency_reference_naming_prism_fails
        error = assert_raises(Error) do
          configure { target(:host) { dependency "prism" } }
        end

        assert_match(/prism/, error.message)
        assert_match(/definition/, error.message)
      end

      def test_a_prism_definition_missing_sha256_fails
        error = assert_raises(Error) do
          configure { dependency("prism") { version "abc123" } }
        end

        assert_match(/sha256/, error.message)
      end

      private

      def pair_of(configuration)
        prism = configuration.dependencies.find { |dependency| dependency.name == "prism" }
        [prism.version, prism.sha256]
      end
    end
  end
end
