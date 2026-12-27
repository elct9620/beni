# frozen_string_literal: true

require "yaml"
require "fileutils"

require_relative "beni_coverage/surface"
require_relative "beni_coverage/aliases"
require_relative "beni_coverage/releases"
require_relative "beni_coverage/citations"
require_relative "beni_coverage/definitions"
require_relative "beni_coverage/release_diff"
require_relative "beni_coverage/callee_diff"
require_relative "beni_coverage/probe"
require_relative "beni_coverage/release_range"
require_relative "beni_coverage/coverage"
require_relative "beni_coverage/frequency"
require_relative "beni_coverage/ranking"
require_relative "beni_coverage/appendix"
require_relative "beni_coverage/report"

# mruby C API coverage support module
# ====================================
#
# Pure-Ruby helpers backing the +api:coverage+ rake task. Builds the
# +docs/api_coverage.md+ tracking index. A symbol is covered by one of
# four sources, set aside for a recorded reason, or still owed — and
# +Coverage+ is what makes those the only three outcomes:
#
#   inventory — mruby's public embedder surface (+Surface+), scanned
#               from the vendored headers. The denominator; always
#               fresh, never hand-edited.
#   sys       — the raw +beni-sys+ FFI tier, derived automatically:
#               functions from bindgen's generated +bindings.rs+, macros
#               from the +wrapper.h+ static-inline shims (a macro is
#               bound iff a shim body names it). No build staged → the
#               function tier falls back to "all declared".
#   typed     — the safe +beni+ wrapper tier, read from the hand-authored
#               +.api_coverage.yml+ manifest. The Rust shape does not map
#               onto C names mechanically, so this tier is curated by
#               implementers, not inferred.
#   aliases   — symbols the headers make equivalent to a typed one
#               (+Aliases+), covered without being recorded. Derived, so
#               the manifest never spells out what a `#define` already
#               says.
#   subsumed  — a graduated item delivering a symbol's whole capability,
#               recorded because no header states it.
#
# The manifest also records why a symbol leaves the measure entirely —
# declined for want of a typed shape, or gated behind a build flag this
# ABI lacks — so what remains unrecorded is API still owed and nothing
# else. Every supported release's headers are read beside the staged
# one (+Releases+), so a symbol declared on some releases only, and a
# classification naming the releases it holds on (+ReleaseRange+), is
# marked with them; one not holding on the staged release is set apart
# rather than applied. Beside all of that it records the symbols admitted from a
# library-internal header: never embedder API, so never in the ratio,
# and each named with the typed item it was admitted for.
#
# The +release_diff+ query compares, body by body, the C functions beni
# calls, and those it cites without calling, between adjacent supported
# releases (+ReleaseDiff+), so a new
# release's changes under beni are counted rather than recalled. The
# +probe+ query runs Ruby code reaching those functions on each release
# (+Probe+), so a changed definition's results are compared, not guessed.
#
# The +priority+ query is a separate concern from the report: it orders
# the not-yet-typed surface by what downstream calls (+Frequency+,
# +Ranking+), to point graduation work at the symbols embedders lean on
# hardest.
module BeniCoverage
  ROOT = File.expand_path("../..", __dir__)
  INCLUDE_ROOT = File.join(ROOT, "vendor", "mruby", "include")
  WRAPPER_H = File.join(ROOT, "crates", "beni-sys", "src", "wrapper.h")
  MANIFEST = File.join(ROOT, ".api_coverage.yml")
  OUTPUT = File.join(ROOT, "docs", "api_coverage.md")
  VERSION_H = File.join(INCLUDE_ROOT, "mruby", "version.h")
  BENI_SRC = File.join(ROOT, "crates", "beni", "src")
  METHOD_RS = File.join(BENI_SRC, "method.rs")

  module_function

  # Scan the inventory, resolve the two coverage tiers, write the report.
  # Returns the report so the rake task can fail on manifest entries
  # that match no scanned symbol.
  def generate
    surface = Surface.parse(INCLUDE_ROOT)
    report = build_report(surface)
    FileUtils.mkdir_p(File.dirname(OUTPUT))
    File.write(OUTPUT, report.to_md)
    report
  end

  # Every embedder symbol still owed — neither covered nor recorded as
  # outside the measure — in the order +Ranking+ puts them.
  def priority
    surface = Surface.parse(INCLUDE_ROOT)
    coverage = coverage_of(surface, [])
    names = surface.map(&:name)
    Ranking.build(surface, coverage, Frequency.scan(ROOT, names), Frequency.scan_rust(ROOT, names))
  end

  # Which sources the ranking counted, so a reader knows how far to
  # trust the order — the +priority+ counterpart of the report's
  # linked-versus-heuristic sys detection.
  def demand_signal
    Frequency.signal(ROOT)
  end

  # The hand-authored typed tier's Notes, keyed by C symbol, whatever
  # releases each holds on.
  def typed_notes
    (load_manifest["typed"] || {}).transform_values { |entry| entry.is_a?(Hash) ? entry["note"] : entry }
  end

  # What the measure knows about every scanned symbol, joining the
  # authored sections as they stand on the staged release to the two
  # tiers nobody writes down.
  def coverage_of(surface, sys)
    releases = Releases.scan(staged: mruby_version, staged_names: surface.map(&:name))
    manifest, others = ReleaseRange.split(load_manifest, releases, Coverage::SECTIONS)
    equivalents = equivalents(manifest["typed"] || {}, releases.names)
    Coverage.new(manifest:, sys:, equivalents:, releases:, others:)
  end

  # Symbols an alias covers on a recorded partner's behalf — the tier no
  # one writes down.
  def equivalents(typed, inventory)
    Aliases.equivalents(Surface.aliases(INCLUDE_ROOT, inventory), typed)
  end

  # Whether the vendored headers are staged. They are the evidence every
  # header-reading gate holds its claims to; absent, the gate has nothing
  # to say rather than a verdict to report.
  def headers?
    Dir.exist?(INCLUDE_ROOT)
  end

  # Manifest notes whose claimed alias relation the headers no longer
  # support — the gate `api:aliases` gives the derived tier.
  def alias_drift
    Aliases.drift(Surface.aliases(INCLUDE_ROOT), typed_notes)
  end

  # Every citation of mruby's source the repo's tracked files make that
  # no supported release holds — empty when every one does. The report
  # is left out: it copies the manifest's citations, read here already.
  def citation_drift
    Citations.scan(ROOT, Releases.source_roots(mruby_version), skip: [OUTPUT.delete_prefix("#{ROOT}/")])
  end

  def alias_claims_count
    Aliases.claims(typed_notes).size
  end

  def build_report(surface)
    bindings = bindings_files
    coverage = coverage_of(surface, sys_covered(surface, bindings))
    Report.new(surface:, manifest: load_manifest, coverage:, version: mruby_version, linked: !bindings.empty?)
  end

  # Names reachable through the raw FFI: bound functions plus shimmed
  # macros.
  def sys_covered(surface, bindings)
    sys_functions(surface, bindings) + sys_macros(surface)
  end

  # Functions bindgen emitted into bindings.rs. With no archive staged
  # the file is absent, so fall back to every declared function (bindgen
  # binds nearly all MRB_API — an approximation the report flags as
  # heuristic).
  def sys_functions(surface, bindings)
    return surface.select { |e| e.kind == :function }.map(&:name) if bindings.empty?

    bindings.flat_map { |f| File.read(f).scan(/\bpub fn\s+(mrb_[a-z0-9_]+)/).flatten }.uniq
  end

  # Macros a wrapper.h static-inline shim binds — detected by the macro's
  # name appearing in the shim source (comments stripped so a mention in
  # prose does not count).
  def sys_macros(surface)
    names = wrapper_identifiers
    surface.select { |e| e.kind == :macro && names.include?(e.name) }.map(&:name)
  end

  def wrapper_identifiers
    src = Frequency.strip_comments(File.read(WRAPPER_H))
    src.scan(/\b[A-Za-z_]\w*\b/).uniq
  end

  def load_manifest
    return {} unless File.exist?(MANIFEST)

    YAML.load_file(MANIFEST) || {}
  end

  def bindings_files
    Dir.glob(File.join(ROOT, "target", "**", "beni-sys-*", "out", "bindings.rs"))
  end

  def mruby_version
    src = File.read(VERSION_H)
    %w[MAJOR MINOR TEENY].map { |part| src[/MRUBY_RELEASE_#{part}\s+(\d+)/, 1] }.join(".")
  end

  # Specifier chars the crate hands +mrb_get_args+: the format literal at
  # each call, and each format a typed method registration declares. The
  # lens gate's numerator is derived from Rust source, so a new read cannot
  # silently escape the coverage lens.
  def read_specifiers
    calls = Dir.glob(File.join(BENI_SRC, "**", "*.rs")).flat_map do |path|
      rust_code(path).scan(/mrb_get_args\(\s*[^,]+,\s*c"([^"]*)"/)
    end
    registrations = rust_code(METHOD_RS).scan(/^\s*c"([^"]*)",\s*$/)
    (calls + registrations).join.chars.uniq
  end

  def rust_code(path)
    File.readlines(path).reject { |line| line.strip.start_with?("//") }.join
  end

  # Problems between the specifiers the crate reads and the
  # +get_args_formats+ lens — empty when they agree. Every specifier read
  # must be recorded covered.
  def formats_drift(specifiers = read_specifiers)
    lens = load_manifest["get_args_formats"] || {}
    specifiers.filter_map { |ch| format_lens_problem(ch, lens[ch]) }
  end

  def format_lens_problem(char, entry)
    prefix = "specifier #{char.inspect} is read by the crate but"
    return "#{prefix} absent from get_args_formats" if entry.nil?
    return "#{prefix} not marked covered" if entry["status"] != "covered"

    nil
  end
end
