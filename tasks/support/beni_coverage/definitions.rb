# frozen_string_literal: true

module BeniCoverage
  # The definitions an mruby tree's library sources hold, read for
  # comparison across releases: a function body, a header's static
  # inline, a function-like macro, or a definition written through such a
  # macro, each as its statements with comments and spacing dropped. A
  # tool's sources are left out: an mrbgem's `tools/` builds an
  # executable, never the library beni links.
  module Definitions
    DEFINITION = /^(?:MRB_API\s+)?[A-Za-z_][\w\s*]*?\b([a-z_]\w*)\s*\([^;{]*\)\s*\{/
    MACRO = /^[ \t]*#[ \t]*define[ \t]+(\w+)\(((?:[^\n]*\\\n)*[^\n]*)/
    WRAPPED = /^([A-Z][A-Z0-9_]*)\(\s*(?:MRB_API\s+)?[^;{()]*?\b(mrb_\w+)\s*\(/

    module_function

    # The definitions +files+ holds, each name's statements from every
    # file that defines it.
    def merge(files)
      files.each_value.with_object({}) do |defined, found|
        defined.each { |name, body| (found[name] ||= []).concat(body) }
      end
    end

    # Each mruby definition the library sources under +tree+ hold, as its
    # statements with comments and spacing dropped, by the source file,
    # relative to +tree+, that holds it: a static name two files share is
    # two definitions.
    def files(tree)
      sources(tree).to_h do |path|
        source = Frequency.strip_comments(File.read(path, encoding: "UTF-8", invalid: :replace))
        found = {}
        functions(source, found)
        macros(source, found)
        [path.delete_prefix("#{tree}/"), found]
      end
    end

    def sources(tree)
      Dir.glob(File.join(tree, "{include,src,mrbgems}", "**", "*.{c,h}"))
         .reject { |path| path.include?("/tools/") }.sort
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
