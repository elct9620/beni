# frozen_string_literal: true

module BeniCoverage
  # The mruby C functions and macros beni calls, compared definition by
  # definition between two releases: where a new release changed the code
  # under beni's feet, for a reader to weigh before beni supports it. A
  # definition is a function body, a header's static inline, a
  # function-like macro, or a definition written through such a macro;
  # every variant a name has, one per boxing mode, is compared together.
  # A held definition still answers differently when what it calls
  # changed, so each one is listed with its changed callees, one level
  # deep: an mruby function, static or not, or a macro. A name no tree
  # defines is counted apart and listed. The shims and helpers beni-sys
  # defines itself are beni's code, not mruby's, so only what they call
  # is compared. A tool's sources are left out: an mrbgem's `tools/`
  # builds an executable, never the library beni links.
  module ReleaseDiff
    Result = Data.define(:same, :changed, :undefined, :callees) do
      # The names whose answers may differ: those that changed, then the
      # held ones calling a changed definition.
      def leads = changed.map(&:name) + callees.map(&:name)
    end
    Change = Data.define(:name, :added, :removed)

    DEFINITION = /^(?:MRB_API\s+)?[A-Za-z_][\w\s*]*?\b([a-z_]\w*)\s*\([^;{]*\)\s*\{/
    MACRO = /^[ \t]*#[ \t]*define[ \t]+(\w+)\(((?:[^\n]*\\\n)*[^\n]*)/
    WRAPPED = /^([A-Z][A-Z0-9_]*)\(\s*(?:MRB_API\s+)?[^;{()]*?\b(mrb_\w+)\s*\(/
    MACRO_CALL = /\b([A-Z][A-Z0-9_]+)\s*\(/

    module_function

    # Each pair of adjacent supported releases with how the C functions
    # and macros beni calls changed between them, oldest pair first. +staged+ is the
    # release the vendor tree holds.
    def releases(staged)
      names = called(BENI_SRC, File.dirname(WRAPPER_H))
      trees = Releases::SUPPORTED.keys.zip(Releases.source_roots(staged))
      trees.each_cons(2).map do |(older, old_tree), (newer, new_tree)|
        [older, newer, compare(names, [old_tree, new_tree])]
      end
    end

    # The mruby names the typed crate under +beni_src+ calls through
    # +sys+, and the functions and macros the `wrapper.h` shims under
    # +sys_src+ call; comments, and the shims and Rust helpers beni-sys
    # defines there, left out.
    def called(beni_src, sys_src)
      header = Frequency.strip_comments(File.read(File.join(sys_src, "wrapper.h")))
      (sys_calls(beni_src) + shim_calls(header)).uniq.sort - own(header, File.join(sys_src, "lib.rs"))
    end

    def sys_calls(beni_src)
      Dir.glob(File.join(beni_src, "**", "*.rs")).flat_map do |path|
        Frequency.strip_comments(File.read(path)).scan(/\bsys::(mrb_\w+)\s*\(/).flatten
      end
    end

    def shim_calls(header)
      header.scan(/\b(mrb_\w+)\s*\(/).flatten + header.scan(MACRO_CALL).flatten - %w[MRB_API MRB_INLINE]
    end

    def own(header, lib_rs)
      helpers = Frequency.strip_comments(File.read(lib_rs)).scan(/\bpub (?:unsafe )?fn (mrb_\w+)/).flatten
      header.scan(DEFINITION).flatten + helpers
    end

    # How +names+ fare from the first of +trees+, an older release's mruby
    # tree, to the second.
    def compare(names, trees)
      found = trees.map { |tree| bodies(tree) }
      undefined, held = names.partition { |name| found.none? { |defined| defined.key?(name) } }
      same, differs = held.partition { |name| unchanged?(name, found) }
      Result.new(same:, changed: differs.map { |name| change(name, found) }, undefined:,
                 callees: CalleeDiff.held(same, found))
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

    # Each mruby definition the library sources under +tree+ hold, as its
    # statements with comments and spacing dropped.
    def bodies(tree)
      sources(tree).each_with_object({}) do |path, found|
        source = Frequency.strip_comments(File.read(path, encoding: "UTF-8", invalid: :replace))
        functions(source, found)
        macros(source, found)
      end
    end

    def sources(tree)
      Dir.glob(File.join(tree, "{include,src,mrbgems}", "**", "*.{c,h}")).reject { |path| path.include?("/tools/") }
    end

    def functions(source, found)
      source.to_enum(:scan, DEFINITION).each do
        match = Regexp.last_match
        (found[match[1]] ||= []).concat(statements(source[match.begin(0)...body_end(source, match.end(0))]))
      end
    end

    # A function-like macro's replacement, and a function written through
    # one: the invocation and the macro it names, compared together.
    def macros(source, found)
      defined = source.scan(MACRO).to_h { |name, rest| [name, statements(rest.delete("\\"))] }
      defined.each { |name, body| (found[name] ||= []).concat(body) }
      wrapped(source, defined, found)
    end

    def wrapped(source, defined, found)
      source.to_enum(:scan, WRAPPED).each do
        match = Regexp.last_match
        (found[match[2]] ||= []).concat(statements(invocation(source, match)) + defined.fetch(match[1], []))
      end
    end

    # The text of the macro invocation +match+ opens, through its closing
    # parenthesis.
    def invocation(source, match)
      source[match.begin(0)...paren_end(source, match.begin(0) + match[1].length + 1)]
    end

    # Where the body whose opening brace ends at +from+ closes.
    def body_end(source, from)
      closing(source, from, "{", "}")
    end

    # Where the argument list whose opening parenthesis ends at +from+ closes.
    def paren_end(source, from)
      closing(source, from, "(", ")")
    end

    def closing(source, from, open, close)
      depth = 1
      index = from
      while depth.positive? && index < source.length
        depth += { open => 1, close => -1 }.fetch(source[index], 0)
        index += 1
      end
      index
    end

    def statements(body)
      body.split(/(?<=[;{}])/).map { |piece| piece.gsub(/\s+/, " ").strip }.reject(&:empty?)
    end
  end
end
