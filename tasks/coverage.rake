# frozen_string_literal: true

# mruby C API coverage tracking
# =============================
#
# Regenerates +docs/api_coverage.md+, the index of which mruby public
# embedder symbols the Rust layers bind. "API coverage" — the binding
# gap between mruby's C surface and the typed +beni+ wrapper — not test
# line coverage. The .rake wrapper is the rake DSL surface; the parsing
# and rendering live in +tasks/support/beni_coverage.rb+.
#
#   $ rake api:aliases    — hold every alias relation the manifest's
#                           notes claim to what the headers define.
#                           Reads the vendored headers, so it runs
#                           where they are staged: as api:coverage's
#                           prerequisite, not in the default task.
#
#   $ rake api:citations  — hold every (`symbol`, `vendor/mruby/<path>`)
#                           citation the tracked files make to a supported
#                           release's source: its file carries the
#                           symbol. api:coverage's prerequisite.
#
#   $ rake api:coverage   — rewrite docs/api_coverage.md. Reads the
#                           generated bindings.rs when an archive is
#                           staged (run after `rake beni:build` for the
#                           exact sys surface), otherwise infers it.
#                           Downloads every other supported mruby
#                           release into tmp/ to mark what only some
#                           releases declare.
#   $ rake api:release_diff — compare the C functions and macros beni
#                           calls, definition by definition, between
#                           each pair of adjacent supported mruby
#                           releases: how many held, how many changed
#                           and by how many statements, which no release
#                           defines, and which held ones call a changed
#                           function or macro. Then the same for the
#                           definitions the tracked files cite as
#                           evidence but beni never calls: what it
#                           copies or reads through. Downloads the
#                           releases api:coverage does; a query only,
#                           writes no file.
#
#   $ rake api:probe          — run the Ruby probes under tasks/probes/ on
#   $ rake "api:probe[mrb_x]"   every supported release and print the
#                             cases whose answers differ: the named C
#                             functions, or else each one api:release_diff
#                             finds changed or calling a changed one,
#                             listing those no probe covers. Builds each
#                             release's mruby from upstream's default
#                             config under tmp/ once; a query only, gates
#                             nothing.
#
#   $ rake api:priority       — print the top 20 not-yet-typed embedder
#   $ rake "api:priority[50]"   symbols in the order downstream calls
#                             them, the worklist for what to graduate
#                             next: a Rust consumer's use first, then
#                             the mrbgems this repo builds. Point
#                             BENI_CONSUMER_PATHS at a consumer checkout
#                             to rank by what it calls. The optional
#                             argument caps the rows; a query only,
#                             writes no file.

require_relative "support/beni_coverage"

# The gate the derived alias tier needs, held to the vendored headers —
# so it runs where they are staged, ahead of the report that derives
# from them.
namespace :api do
  desc "Verify every recorded #define alias still matches the vendored headers"
  task :aliases do
    abort "[api:aliases] vendored headers absent; run rake beni:vendor:setup first" unless BeniCoverage.headers?

    problems = BeniCoverage.alias_drift
    problems.each { |problem| puts "[api:aliases] #{problem}" }
    abort "[api:aliases] recorded alias relations drifted from the headers" unless problems.empty?

    puts "[api:aliases] #{BeniCoverage.alias_claims_count} recorded alias relations all hold"
  end
end

# Every citation of mruby's source names a symbol its file holds on some
# supported release, so a citation outlives the lines it was read at.
namespace :api do
  desc "Verify every cited mruby symbol is in the file cited beside it"
  task :citations do
    abort "[api:citations] vendored headers absent; run rake beni:vendor:setup first" unless BeniCoverage.headers?

    problems = BeniCoverage.citation_drift
    problems.each { |problem| puts "[api:citations] #{problem}" }
    abort "[api:citations] cited symbols missing from their files" unless problems.empty?

    puts "[api:citations] every citation holds"
  end
end

namespace :api do
  desc "Regenerate docs/api_coverage.md (mruby C API ↔ Rust binding coverage)"
  task coverage: %i[aliases citations] do
    coverage = BeniCoverage.generate.coverage
    puts "[api:coverage] wrote #{BeniCoverage::OUTPUT}"
    if coverage.conflicting.any?
      abort "[api:coverage] symbols claimed by more than one section: #{coverage.conflicting.join(", ")}"
    end
    if coverage.unexplained.any?
      abort "[api:coverage] taken out of the measure with no reason: #{coverage.unexplained.join(", ")}"
    end
    if coverage.unknown.any?
      abort "[api:coverage] manifest entries match no scanned symbol: #{coverage.unknown.sort.join(", ")}"
    end
  end

  desc "Rank not-yet-typed mruby C API by what downstream calls it (worklist; top N, default 20)"
  task :priority, [:top] do |_task, args|
    top = Integer(args.top || 20)
    rows = BeniCoverage.priority
    puts " rust  gems  symbol"
    rows.first(top).each do |e|
      puts "#{e.rust_uses.to_s.rjust(5)} #{e.uses.to_s.rjust(5)}  #{e.name.ljust(34)} #{e.header}"
    end
    puts "showing #{[top, rows.size].min} of #{rows.size} not-yet-typed symbols"
    puts "demand: #{BeniCoverage.demand_signal}"
  end
end

# What a newer supported release changed under the C functions and
# macros beni calls, and under the definitions it cites but copies or
# reads through instead — a query for whoever weighs that release, so it
# gates nothing.
namespace :api do
  desc "Compare the C functions and macros beni calls between adjacent supported mruby releases"
  task :release_diff do
    abort "[api:release_diff] vendored headers absent; run rake beni:vendor:setup first" unless BeniCoverage.headers?

    staged = BeniCoverage.mruby_version
    BeniCoverage::ReleaseDiff.releases(staged).each do |older, newer, result|
      puts "[api:release_diff] #{older} -> #{newer}: #{result.same.size} same, " \
           "#{result.changed.size} changed, #{result.undefined.size} without a definition"
      result.undefined.each { |name| puts "  undefined  #{name}" }
      print_release_diff(result)
    end
    BeniCoverage::ReleaseDiff.releases(staged, BeniCoverage::ReleaseDiff.cited_uncalled).each do |older, newer, result|
      puts "[api:release_diff] cited, not called, #{older} -> #{newer}: #{result.same.size} same, " \
           "#{result.changed.size} changed, #{result.undefined.size} not a function or macro"
      print_release_diff(result)
    end
  end
end

def print_release_diff(result)
  result.changed.each { |change| puts format("  +%<added>-4d -%<removed>-4d %<name>s", **change.to_h) }
  puts "[api:release_diff] #{result.callees.size} same definitions call a changed one"
  result.callees.each { |callee| puts "  #{callee.name} -> #{callee.changed.join(", ")}" }
end

# The gate the default task runs: the record held to the repo's own
# sources, so it holds anywhere the checkout does — no vendored
# toolchain, no network.
namespace :api do
  desc "Verify every get_args specifier the crate reads is recorded in the coverage lens"
  task :formats do
    specifiers = BeniCoverage.read_specifiers
    problems = BeniCoverage.formats_drift(specifiers)
    problems.each { |problem| puts "[api:formats] #{problem}" }
    abort "[api:formats] get_args format lens drift detected" unless problems.empty?

    puts "[api:formats] #{specifiers.size} read specifiers all recorded"
  end
end

# What a changed definition answers on each supported release, read
# through the probes — leads for a reader, so it gates nothing.
namespace :api do
  desc "Run the Ruby probes of C functions beni calls on every supported mruby release"
  task :probe do |_task, args|
    abort "[api:probe] vendored headers absent; run rake beni:vendor:setup first" unless BeniCoverage.headers?

    probe = BeniCoverage::Probe
    changed = []
    if args.extras.empty?
      changed = BeniCoverage::ReleaseDiff.releases(BeniCoverage.mruby_version)
                                         .flat_map { |*, result| result.leads }.uniq
    end
    begin
      names, unprobed = probe.scope(args.extras, changed, probe.available)
    rescue ArgumentError => e
      abort "[api:probe] #{e.message}"
    end
    interpreters = probe.interpreters
    names.each do |name|
      outputs = probe.run(name, interpreters)
      cases = probe.differing(outputs)
      puts "[api:probe] #{name}: #{cases.size} of #{outputs.values.flat_map(&:keys).uniq.size} cases differ"
      cases.each { |c| puts "  #{c.label}: #{c.answers.map { |release, answer| "#{release} #{answer}" }.join(" | ")}" }
    end
    puts "[api:probe] changed without a probe: #{unprobed.join(", ")}" unless unprobed.empty?
  end
end
