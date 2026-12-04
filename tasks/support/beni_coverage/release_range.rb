# frozen_string_literal: true

require "rubygems"

module BeniCoverage
  # The mruby releases a classification holds on. An entry in a section
  # keyed by C symbol is a Note, holding on every release declaring its
  # symbol, or a mapping carrying that Note under +note+ and a narrower
  # range under +mruby+ — a RubyGems version requirement such as ">= 4.1".
  # Measured against the staged release, an entry holding there applies,
  # its Note leading with its releases where the range narrows them; any
  # other is set apart with the releases it holds on, neither covering nor
  # unknown. An entry whose symbol no release declares applies, so the
  # unknown gate sees it.
  module ReleaseRange
    # One record kept beside the measure: an entry set apart, or a symbol
    # only other releases declare (no +section+), with its releases'
    # label.
    Other = Data.define(:name, :section, :releases, :note)

    KEYS = %w[note mruby].freeze

    module_function

    # +manifest+ as it stands on the staged release: its keyed sections
    # narrowed to the entries applying there, each as a Note, beside the
    # entries set apart.
    def split(manifest, releases, sections)
      others = []
      applied = sections.to_h do |section|
        [section, narrow(manifest[section] || {}, section, releases, others)]
      end
      [manifest.merge(applied), others]
    end

    # One section's entries applying on the staged release; the rest go
    # to +others+.
    def narrow(entries, section, releases, others)
      entries.each_with_object({}) do |(name, entry), applied|
        note, range = parse(name, entry)
        declared = declared_on(name, releases)
        holds = range ? declared & releases.holding(range) : declared
        if holds.include?(releases.staged)
          applied[name] = holds == declared ? note : labelled(note, releases.label(holds))
        else
          others << Other.new(name:, section:, releases: releases.label(holds), note:)
        end
      end
    end

    # The releases declaring +name+; the staged one alone when none does,
    # so the unknown gate sees the entry.
    def declared_on(name, releases)
      releases.declared?(name) ? releases.declared_on(name) : [releases.staged]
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
    def labelled(note, label)
      text = note.to_s.strip
      text.empty? ? note : "#{label} · #{text}"
    end
  end
end
