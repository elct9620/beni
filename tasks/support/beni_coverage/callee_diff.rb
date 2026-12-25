# frozen_string_literal: true

module BeniCoverage
  # The same definitions ReleaseDiff finds whose callees changed: a body
  # that reads the same between two releases still behaves differently
  # when a function or macro it calls does. One level deep, so each name
  # listed is read where it is defined. A callee the caller's own file
  # defines is that file's definition, since a static name another file
  # shares is not the one called.
  module CalleeDiff
    Callee = Data.define(:name, :changed)

    CALL = /\b([A-Za-z_]\w*)\s*\(/

    module_function

    # Each of the +same+ names that calls a definition the releases'
    # +files+ differ on, with those callees.
    def calling_changed(same, files)
      found = files.map { |defined| Definitions.merge(defined) }
      same.filter_map do |name|
        changed = calls(name, found).select { |callee| changed?(callee, scope(name, callee, files, found)) }
        Callee.new(name:, changed: changed.sort) unless changed.empty?
      end
    end

    def calls(name, found)
      found.flat_map { |defined| defined.fetch(name, []).join(" ").scan(CALL).flatten }.uniq - [name]
    end

    # The definitions +callee+ is read from: those of the files defining
    # +name+ when one of them defines +callee+, or else every file's.
    def scope(name, callee, files, found)
      own = files.flat_map { |defined| defined.select { |_, names| names.key?(name) }.keys }.uniq
      return found unless files.any? { |defined| own.any? { |path| defined.dig(path, callee) } }

      files.map { |defined| Definitions.merge(defined.slice(*own)) }
    end

    def changed?(name, found)
      found.any? { |defined| defined.key?(name) } && !ReleaseDiff.unchanged?(name, found)
    end
  end
end
