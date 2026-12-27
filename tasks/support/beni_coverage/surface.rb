# frozen_string_literal: true

module BeniCoverage
  # mruby's public embedder API surface, parsed from the vendored
  # headers. Each +Entry+ is one callable symbol (function or
  # function-like macro) the typed wrapper could graduate.
  module Surface
    # Curated embedder headers — mirrors the include set of
    # +crates/beni-sys/src/wrapper.h+ plus the few public headers an
    # embedder reaches (compile/gc/numeric/range). Internal headers
    # (internal.h, opcode.h, khash.h, presym/...) are excluded: their
    # symbols are not API the typed surface graduates.
    HEADERS = %w[
      mruby.h
      mruby/array.h
      mruby/class.h
      mruby/compile.h
      mruby/data.h
      mruby/debug.h
      mruby/dump.h
      mruby/error.h
      mruby/gc.h
      mruby/hash.h
      mruby/irep.h
      mruby/istruct.h
      mruby/numeric.h
      mruby/proc.h
      mruby/range.h
      mruby/string.h
      mruby/value.h
      mruby/variable.h
    ].freeze

    # Uppercase macros mruby documents for embedders. Function-like
    # macros named +mrb_*+ (lowercase) are always embedder API and are
    # admitted separately; every other uppercase macro is internal
    # layout (boxing, RArray flags, opcodes) and stays out of the
    # denominator.
    MACRO_ALLOW = [
      /\AMRB_ARGS_/,
      /\AMRB_EXC_/,
      /\ARSTRING_/,
      /\ARARRAY_/,
      /\ADATA_/,
      /\AMRB_SET_INSTANCE_TT\z/,
      /\AMRB_UNDEF_ALLOCATOR\z/
    ].freeze

    # +mrb_*+ macros that look like embedder API by name but are not:
    # debug and compile-time assertions, and the internal integer hash
    # helper. No embedder calls these, so they stay out of the
    # denominator (see SPEC's coverage measure).
    MACRO_DENY = [
      /\Amrb_assert/,
      /\Amrb_static_assert/,
      /\Amrb_int_hash_func\z/
    ].freeze

    # A cast a bare alias wraps its call in — mruby writes the data
    # accessors and the value constructors this way.
    ALIAS_CAST = /\(\s*(?:void|char|type|struct\s+\w+)\s*\**\s*\)/
    # A function-like macro definition, captured as name and body.
    DEFINITION = %r{^[ \t]*\#\s*define\s+([A-Za-z_]\w*)\([^)]*\)\s*(.+?)\s*(?:/\*.*)?$}

    Entry = Data.define(:name, :kind, :header)

    module_function

    def parse(include_root)
      HEADERS.flat_map { |rel| parse_header(include_root, rel) }.uniq(&:name)
    end

    def parse_header(include_root, rel)
      path = File.join(include_root, rel)
      return [] unless File.exist?(path)

      src = File.read(path)
      functions(src, rel) + macros(src, rel)
    end

    def functions(src, header)
      src.scan(/\bMRB_(?:API|INLINE)\b[^;{]*?\b(mrb_[a-z0-9_]+)\s*\(/m)
         .flatten.uniq.map { |name| Entry.new(name:, kind: :function, header:) }
    end

    def macros(src, header)
      src.scan(/^[ \t]*#\s*define\s+([A-Za-z_]\w*)\(/)
         .flatten.select { |name| embedder_macro?(name) }
                 .uniq.map { |name| Entry.new(name:, kind: :macro, header:) }
    end

    def embedder_macro?(name)
      return false if MACRO_DENY.any? { |re| re.match?(name) }

      name.start_with?("mrb_") || MACRO_ALLOW.any? { |re| re.match?(name) }
    end

    # Macros naming another embedder symbol's capability under a second
    # spelling — the body is one call and nothing else — as
    # +alias => target+. Covering either symbol covers both. A caller
    # that has already parsed the headers hands over the +inventory+.
    def aliases(include_root, inventory = parse(include_root).map(&:name))
      unambiguous_bodies(include_root).filter_map do |name, body|
        next unless inventory.include?(name)

        target = alias_target(body, inventory)
        [name, target] if target && target != name
      end.to_h
    end

    # Macro bodies keyed by name, keeping only what the include tree
    # defines once. The boxing headers give predicates like
    # +mrb_fixnum_p+ a second definition that is no alias at all, and
    # which one applies depends on the built ABI, which a scanner
    # cannot see — so an ambiguous macro is never read as an alias. This
    # reads every header, not the embedder set, because the definition
    # that would mislead lives outside it.
    def unambiguous_bodies(include_root)
      bodies = Hash.new { |hash, key| hash[key] = [] }
      Dir.glob(File.join(include_root, "**", "*.h")).each do |path|
        File.read(path).scan(DEFINITION) { |name, body| bodies[name] << body }
      end
      bodies.select { |_, found| found.one? }.transform_values(&:first)
    end

    def alias_target(body, inventory)
      calls = body.gsub(ALIAS_CAST, "").scan(/([A-Za-z_]\w*)\s*\(/).flatten
      calls.first if calls.one? && inventory.include?(calls.first)
    end
  end
end
