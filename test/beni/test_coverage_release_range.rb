# frozen_string_literal: true

require "test_helper"

require_relative "../../tasks/support/beni_coverage"

# A classification naming the releases it holds on applies only where
# the measured release falls in that range, and is set apart elsewhere.
class TestCoverageReleaseRange < Minitest::Test
  SECTIONS = BeniCoverage::Coverage::SECTIONS

  def test_an_entry_naming_no_range_applies_on_every_release
    manifest, others = split({ "typed" => { "mrb_a" => "`A`" } }, "4.0.0")

    assert_equal({ "mrb_a" => "`A`" }, manifest.fetch("typed"))
    assert_empty others
  end

  def test_an_entry_whose_range_holds_the_release_leads_its_note_with_the_range
    manifest, = split({ "declined" => { "mrb_a" => { "mruby" => "< 4.1", "note" => "why" } } }, "4.0.0")

    assert_equal({ "mrb_a" => "mruby < 4.1 · why" }, manifest.fetch("declined"))
  end

  def test_an_entry_whose_range_misses_the_release_is_set_apart
    manifest, others = split({ "declined" => { "mrb_a" => { "mruby" => "< 4.1", "note" => "why" } } }, "4.1.0")

    assert_empty manifest.fetch("declined")
    assert_equal([%w[mrb_a declined] + ["< 4.1", "why"]], others.map { |o| [o.name, o.section, o.range, o.note] })
  end

  def test_a_range_may_combine_requirements
    manifest, = split({ "typed" => { "mrb_a" => { "mruby" => ">= 4.0, < 4.2", "note" => "`A`" } } }, "4.1.0")

    assert_includes manifest.fetch("typed"), "mrb_a"
  end

  def test_a_blank_ranged_note_stays_blank_for_the_reason_gate
    manifest, = split({ "declined" => { "mrb_a" => { "mruby" => ">= 4.1", "note" => nil } } }, "4.1.0")

    assert_nil manifest.fetch("declined").fetch("mrb_a")
  end

  def test_a_malformed_range_names_its_symbol
    error = assert_raises(ArgumentError) do
      split({ "typed" => { "mrb_a" => { "mruby" => "after 4.1", "note" => "`A`" } } }, "4.1.0")
    end

    assert_match(/mrb_a/, error.message)
  end

  def test_an_unknown_key_names_its_symbol
    error = assert_raises(ArgumentError) do
      split({ "typed" => { "mrb_a" => { "since" => "4.1", "note" => "`A`" } } }, "4.1.0")
    end

    assert_match(/mrb_a.*since/, error.message)
  end

  private

  def split(manifest, release)
    BeniCoverage::ReleaseRange.split(manifest, release, SECTIONS)
  end
end
