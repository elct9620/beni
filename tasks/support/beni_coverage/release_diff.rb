# frozen_string_literal: true

module BeniCoverage
  # The mruby C functions and macros beni calls, compared definition by
  # definition between two releases: where a new release changed the code
  # under beni's feet, for a reader to weigh before beni supports it.
  # Every variant a name has, one per boxing mode, is compared together.
  # An unchanged definition still behaves differently when what it calls
  # changed, so each one is listed with its changed callees, one level
  # deep: an mruby function, static or not, or a macro. A name no tree
  # defines is counted apart and listed. The shims and helpers beni-sys
  # defines itself are beni's code, not mruby's, so only what they call
  # is compared.
  module ReleaseDiff
    Result = Data.define(:same, :changed, :undefined, :callees) do
      # The names whose answers may differ: those that changed, then the
      # same ones calling a changed definition.
      def leads = changed.map(&:name) + callees.map(&:name)
    end
    Change = Data.define(:name, :added, :removed)

    MACRO_CALL = /\b([A-Z][A-Z0-9_]+)\s*\(/

    module_function

    # Each pair of adjacent supported releases with how +names+ changed
    # between them, oldest pair first: by default the C functions and
    # macros beni calls. +staged+ is the release the vendor tree holds.
    def releases(staged, names = called(BENI_SRC, File.dirname(WRAPPER_H)))
      trees = Releases::SUPPORTED.keys.zip(Releases.source_roots(staged))
      trees.each_cons(2).map do |(older, old_tree), (newer, new_tree)|
        [older, newer, compare(names, [old_tree, new_tree])]
      end
    end

    # The mruby names beni's tracked files cite as evidence but its code
    # never calls: definitions beni copies or reads through. The report
    # is left out: it copies the manifest's citations.
    def cited_uncalled
      Citations.names(ROOT, skip: [OUTPUT.delete_prefix("#{ROOT}/")]) - called(BENI_SRC, File.dirname(WRAPPER_H))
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
      header.scan(Definitions::DEFINITION).flatten + helpers
    end

    # How +names+ fare from the first of +trees+, an older release's mruby
    # tree, to the second.
    def compare(names, trees)
      files = trees.map { |tree| Definitions.files(tree) }
      found = files.map { |defined| Definitions.merge(defined) }
      undefined, same, differs = classify(names, found)
      Result.new(same:, changed: differs.map { |name| change(name, found) }, undefined:,
                 callees: CalleeDiff.calling_changed(same, files))
    end

    # +names+ split into those no release defines, those every release
    # defines alike, and the rest.
    def classify(names, found)
      undefined, known = names.partition { |name| found.none? { |defined| defined.key?(name) } }
      [undefined, *known.partition { |name| unchanged?(name, found) }]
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
  end
end
