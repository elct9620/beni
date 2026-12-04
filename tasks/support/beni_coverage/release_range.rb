# frozen_string_literal: true

require "rubygems"

module BeniCoverage
  # The mruby releases a classification holds on. An entry in a section
  # keyed by C symbol is a Note, holding on every supported release, or a
  # mapping carrying that Note under +note+ and its range under +mruby+ —
  # a RubyGems version requirement such as ">= 4.1". Measured against one
  # release, an entry whose range holds it applies as a Note leading with
  # that range; one whose range does not is set apart, neither covering
  # nor unknown.
  module ReleaseRange
    # One entry set apart from the measured release, kept for the report.
    Other = Data.define(:name, :section, :range, :note)

    KEYS = %w[note mruby].freeze

    module_function

    # +manifest+ as it stands on +release+: its keyed sections narrowed to
    # the entries applying there, each as a Note, beside the entries set
    # apart.
    def split(manifest, release, sections)
      version = Gem::Version.new(release)
      others = []
      applied = sections.to_h do |section|
        [section, narrow(manifest[section] || {}, section, version, others)]
      end
      [manifest.merge(applied), others]
    end

    # One section's entries applying on +version+, each as a Note; the
    # rest go to +others+.
    def narrow(entries, section, version, others)
      entries.each_with_object({}) do |(name, entry), applied|
        note, range = parse(name, entry)
        if range.nil? || range.satisfied_by?(version)
          applied[name] = range ? ranged(note, range) : note
        else
          others << Other.new(name:, section:, range: range.to_s, note:)
        end
      end
    end

    def parse(name, entry)
      return [entry, nil] unless entry.is_a?(Hash)

      unknown = entry.keys - KEYS
      raise ArgumentError, "#{name}: unknown keys #{unknown.join(", ")}" unless unknown.empty?

      [entry["note"], Gem::Requirement.new(*entry.fetch("mruby").split(","))]
    rescue KeyError, Gem::Requirement::BadRequirementError => e
      raise ArgumentError, "#{name}: #{e.message}"
    end

    # A blank Note stays blank, so the gate that rejects an unexplained
    # classification still sees it.
    def ranged(note, range)
      text = note.to_s.strip
      text.empty? ? note : "mruby #{range} · #{text}"
    end
  end
end
