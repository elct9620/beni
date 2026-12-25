# frozen_string_literal: true

module Beni
  module DSL
    # Vocabulary inside a +target <name> do … end+ block — block-less
    # dependency references only. References are set-semantic: repeats
    # collapse, and referencing +mruby+ is legal redundancy.
    class TargetContext
      # Run +block+ on a fresh context and return the collected
      # reference names.
      def self.collect(&)
        context = new
        context.instance_exec(&)
        context.references
      end

      attr_reader :references

      def initialize
        @references = []
      end

      def dependency(name, &block)
        key = name.to_s
        if block
          raise Error,
                "`dependency #{key.inspect}` inside a target block must not carry a block — " \
                "definitions live at the top level"
        end
        DSL.assert_referenceable_dependency!(key)

        @references << key unless @references.include?(key)
      end
    end
  end
end
