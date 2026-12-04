# frozen_string_literal: true

module BeniCoverage
  # The mruby C functions beni calls, compared body by body between two
  # releases: where a new release changed the code under beni's feet, for
  # a reader to weigh before beni supports it. A name with no C body in
  # either tree — a macro, a static inline in a header, a shim beni
  # defines itself — is counted apart, since only its declaration can be
  # compared. A tool's sources are left out: an mrbgem's `tools/` builds
  # an executable, never the library beni links.
  module ReleaseDiff
    Result = Data.define(:same, :changed, :bodiless)
    Change = Data.define(:name, :added, :removed)

    DEFINITION = /^(?:MRB_API\s+)?[A-Za-z_][\w\s*]*?\b(mrb_\w+)\s*\([^;{]*\)\s*\{/

    module_function

    # Each pair of adjacent supported releases with how the C functions
    # beni calls changed between them, oldest pair first. +staged+ is the
    # release the vendor tree holds.
    def releases(staged)
      names = called(BENI_SRC, WRAPPER_H)
      trees = Releases::SUPPORTED.keys.zip(Releases.source_roots(staged))
      trees.each_cons(2).map do |(older, old_tree), (newer, new_tree)|
        [older, newer, compare(names, [old_tree, new_tree])]
      end
    end

    # The mruby names the typed crate under +beni_src+ calls through
    # +sys+, and those +wrapper_h+'s shims call, comments left out.
    def called(beni_src, wrapper_h)
      rust = Dir.glob(File.join(beni_src, "**", "*.rs")).flat_map do |path|
        Frequency.strip_comments(File.read(path)).scan(/\bsys::(mrb_\w+)\s*\(/).flatten
      end
      shims = Frequency.strip_comments(File.read(wrapper_h)).scan(/\b(mrb_\w+)\s*\(/).flatten
      (rust + shims).uniq.sort
    end

    # How +names+ fare from the first of +trees+, an older release's mruby
    # tree, to the second.
    def compare(names, trees)
      found = trees.map { |tree| bodies(tree) }
      bodiless, held = names.partition { |name| found.none? { |defined| defined.key?(name) } }
      same, differs = held.partition { |name| unchanged?(name, found) }
      Result.new(same:, changed: differs.map { |name| change(name, found) }, bodiless:)
    end

    def unchanged?(name, found)
      found.map { |defined| defined[name] }.uniq.size == 1
    end

    # How many statements +name+'s body gained and lost from the first
    # release's bodies in +found+ to the second's.
    def change(name, found)
      old_count, new_count = found.map { |defined| defined.fetch(name, []).tally }
      Change.new(name:, added: surplus(new_count, old_count), removed: surplus(old_count, new_count))
    end

    # How many statements +count+ holds beyond +other+.
    def surplus(count, other)
      count.sum { |statement, n| [n - other.fetch(statement, 0), 0].max }
    end

    # Each mruby function the library sources under +tree+ define, as its
    # statements with comments and spacing dropped.
    def bodies(tree)
      sources(tree).each_with_object({}) do |path, found|
        source = Frequency.strip_comments(File.read(path, encoding: "UTF-8", invalid: :replace))
        source.to_enum(:scan, DEFINITION).each do
          match = Regexp.last_match
          (found[match[1]] ||= []).concat(statements(source[match.begin(0)...body_end(source, match.end(0))]))
        end
      end
    end

    def sources(tree)
      Dir.glob(File.join(tree, "{src,mrbgems}", "**", "*.c")).reject { |path| path.include?("/tools/") }
    end

    # Where the body whose opening brace ends at +from+ closes.
    def body_end(source, from)
      depth = 1
      index = from
      while depth.positive? && index < source.length
        depth += { "{" => 1, "}" => -1 }.fetch(source[index], 0)
        index += 1
      end
      index
    end

    def statements(body)
      body.split(/(?<=[;{}])/).map { |piece| piece.gsub(/\s+/, " ").strip }.reject(&:empty?)
    end
  end
end
