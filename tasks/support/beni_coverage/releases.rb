# frozen_string_literal: true

require "rubygems"
require "beni/vendor"

module BeniCoverage
  # The supported mruby releases and which of them declares each symbol.
  # The staged release's headers are the vendor tree's; every other
  # supported release is downloaded beside it, so a symbol declared on
  # some releases only is marked with them, and a release set renders as
  # the label a reader sees ("4.1 only", "4.0–4.1 only").
  class Releases
    # Every supported release, oldest first, with its source tarball's
    # checksum. The oldest is SPEC's minimum supported mruby release.
    SUPPORTED = {
      "4.0.0" => "e2ea271dbed14e9f2b33df773ae447b747dbc242ce2675022c0a57efea85a7b4",
      "4.1.1" => "05e20d99966fc91852accbd1fd285152ca33cc64d5f3274e608cff96c329c377"
    }.freeze

    attr_reader :staged

    # The supported release of +series+ ("4.1"), the one CI verifies it
    # against: SUPPORTED holds one release per series.
    def self.of_series(series)
      SUPPORTED.keys.find { |release| Beni::Vendor.release_series(release) == series } or
        raise KeyError, "no supported mruby release in series #{series}"
    end

    # +staged_names+ is the staged release's scanned inventory; every
    # other supported release's is scanned from its own download.
    def self.scan(staged:, staged_names:)
      declared = (SUPPORTED.keys | [staged]).to_h do |release|
        names = release == staged ? staged_names : Surface.parse(include_root(release)).map(&:name)
        [release, names.to_set]
      end
      new(staged:, declared:)
    end

    def self.include_root(release)
      File.join(source_root(release), "include")
    end

    # Every supported release's mruby tree, the +staged+ one the vendor
    # tree.
    def self.source_roots(staged)
      SUPPORTED.keys.map { |release| release == staged ? File.join(ROOT, "vendor", "mruby") : source_root(release) }
    end

    # A release's mruby tree. Each release other than the staged one
    # unpacks under +tmp/+, beside the vendor tree it leaves alone.
    def self.source_root(release)
      vendor_dir = File.join(ROOT, "tmp", "coverage-releases", release)
      stage(Beni::Vendor.mruby(vendor_dir:, version: release, sha256: SUPPORTED.fetch(release)))
    end

    # Unpack +dependency+ under +tmp/+, downloading its tarball only when
    # none is cached, and return where it landed.
    def self.stage(dependency)
      dependency.fetch unless File.exist?(dependency.tarball_path)
      dependency.install
      dependency.final_dir
    end

    # +declared+ maps each release to the names its headers declare.
    def initialize(staged:, declared:)
      @staged = staged
      @declared = declared.sort_by { |release, _| Gem::Version.new(release) }.to_h
    end

    def all
      @declared.keys
    end

    def names(release = @staged)
      @declared.fetch(release)
    end

    def declared?(name)
      @declared.any? { |_, names| names.include?(name) }
    end

    def declared_on(name)
      all.select { |release| @declared.fetch(release).include?(name) }
    end

    # Names some release declares and the staged one does not.
    def elsewhere
      (@declared.values.reduce(:|) - @declared.fetch(@staged)).sort
    end

    def holding(requirement)
      all.select { |release| requirement.satisfied_by?(Gem::Version.new(release)) }
    end

    # How a reader sees +releases+ when they are not every supported
    # release: "4.1 only", "4.0–4.1 only"; nothing when they are.
    def label(releases)
      return nil if releases == all
      return "no supported release" if releases.empty?

      "#{span(releases)} only"
    end

    # Each run of consecutive releases by major.minor: "4.0–4.1".
    def span(releases = all)
      runs = releases.slice_when { |a, b| all.index(b) != all.index(a) + 1 }
      runs.map { |run| [run.first, run.last].uniq.map { |release| minor(release) }.join("–") }.join(", ")
    end

    private

    def minor(release)
      release.split(".").first(2).join(".")
    end
  end
end
