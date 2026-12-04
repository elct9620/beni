# frozen_string_literal: true

require "test_helper"

require_relative "../../tasks/support/beni_coverage"

# Which releases a symbol and its classification hold on, as a reader of
# the report sees them. Two supported releases stand in for the real
# ones: mrb_both is declared on each, mrb_old on 4.0 alone, mrb_new on
# 4.1 alone.
class TestCoverageReleaseRange < Minitest::Test
  SECTIONS = BeniCoverage::Coverage::SECTIONS
  DECLARED = { "4.0.0" => Set["mrb_both", "mrb_old"], "4.1.0" => Set["mrb_both", "mrb_new"] }.freeze

  def test_a_symbol_every_release_declares_carries_no_label
    assert_nil releases.label(releases.declared_on("mrb_both"))
  end

  def test_a_symbol_one_release_declares_is_labelled_with_it
    assert_equal "4.1 only", releases.label(releases.declared_on("mrb_new"))
  end

  def test_the_supported_span_reads_by_major_minor
    assert_equal "4.0–4.1", releases.span
  end

  def test_symbols_only_other_releases_declare_are_elsewhere
    assert_equal %w[mrb_old], releases.elsewhere
  end

  def test_an_entry_naming_no_range_applies_unlabelled
    manifest, others = split({ "typed" => { "mrb_both" => "`A`" } })

    assert_equal({ "mrb_both" => "`A`" }, manifest.fetch("typed"))
    assert_empty others
  end

  def test_an_entry_for_a_symbol_only_another_release_declares_is_set_apart
    manifest, others = split({ "declined" => { "mrb_old" => "why" } })

    assert_empty manifest.fetch("declined")
    assert_equal [["mrb_old", "declined", "4.0 only", "why"]], rows(others)
  end

  def test_a_range_narrowing_the_releases_labels_the_note_where_it_holds
    manifest, = split({ "declined" => { "mrb_both" => { "mruby" => "< 4.1", "note" => "why" } } }, "4.0.0")

    assert_equal({ "mrb_both" => "4.0 only · why" }, manifest.fetch("declined"))
  end

  def test_a_range_excluding_the_staged_release_sets_the_entry_apart
    manifest, others = split({ "declined" => { "mrb_both" => { "mruby" => "< 4.1", "note" => "why" } } })

    assert_empty manifest.fetch("declined")
    assert_equal [["mrb_both", "declined", "4.0 only", "why"]], rows(others)
  end

  def test_an_entry_no_release_declares_applies_for_the_unknown_gate
    manifest, = split({ "typed" => { "mrb_typo" => "`A`" } })

    assert_includes manifest.fetch("typed"), "mrb_typo"
  end

  def test_a_blank_ranged_note_stays_blank_for_the_reason_gate
    manifest, = split({ "declined" => { "mrb_both" => { "mruby" => "< 4.1", "note" => nil } } }, "4.0.0")

    assert_nil manifest.fetch("declined").fetch("mrb_both")
  end

  def test_a_malformed_range_names_its_symbol
    error = assert_raises(ArgumentError) do
      split({ "typed" => { "mrb_both" => { "mruby" => "after 4.1", "note" => "`A`" } } })
    end

    assert_match(/mrb_both/, error.message)
  end

  def test_an_unknown_key_names_its_symbol
    error = assert_raises(ArgumentError) do
      split({ "typed" => { "mrb_both" => { "since" => "4.1", "note" => "`A`" } } })
    end

    assert_match(/mrb_both.*since/, error.message)
  end

  private

  def releases(staged: "4.1.0")
    BeniCoverage::Releases.new(staged:, declared: DECLARED)
  end

  def split(manifest, staged = "4.1.0")
    BeniCoverage::ReleaseRange.split(manifest, releases(staged:), SECTIONS)
  end

  def rows(others)
    others.map { |other| [other.name, other.section, other.releases, other.note] }
  end
end
