# frozen_string_literal: true

module BeniCoverage
  # The held definitions ReleaseDiff finds whose callees changed: a body
  # that reads the same between two releases still answers differently
  # when a function or macro it calls does. One level deep, so each name
  # listed is read where it is defined.
  module CalleeDiff
    Callee = Data.define(:name, :changed)

    CALL = /\b([A-Za-z_]\w*)\s*\(/

    module_function

    # Each of the +same+ names that calls a definition the releases'
    # +found+ bodies differ on, with those callees.
    def held(same, found)
      same.filter_map do |name|
        changed = calls(name, found).select { |callee| changed?(callee, found) }
        Callee.new(name:, changed: changed.sort) unless changed.empty?
      end
    end

    def calls(name, found)
      found.flat_map { |defined| defined.fetch(name, []).join(" ").scan(CALL).flatten }.uniq - [name]
    end

    def changed?(name, found)
      found.any? { |defined| defined.key?(name) } && !ReleaseDiff.unchanged?(name, found)
    end
  end
end
