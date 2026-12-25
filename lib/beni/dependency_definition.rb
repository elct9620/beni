# frozen_string_literal: true

module Beni
  # A top-level +dependency <name>+ block (SPEC.md Terminology: dependency
  # definition) — carries the +version+ and +sha256+ pair that replaces
  # the named dependency's built-in pair. +sha256+ is one checksum, or a
  # table of one per build platform.
  class DependencyDefinition < Data.define(:name, :version, :sha256)
  end
end
