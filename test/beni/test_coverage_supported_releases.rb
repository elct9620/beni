# frozen_string_literal: true

require "test_helper"

require_relative "../../tasks/support/beni_coverage"

# CI names each supported release series and reads the release it
# verifies from the supported list, so a patch release changes one entry.
class TestCoverageSupportedReleases < Minitest::Test
  SUPPORTED = BeniCoverage::Releases::SUPPORTED

  def test_the_supported_list_holds_one_release_per_series
    series = SUPPORTED.keys.map { |release| Beni::Vendor.release_series(release) }

    assert_equal series.uniq, series
  end

  def test_a_series_names_its_supported_release
    SUPPORTED.each_key do |release|
      assert_equal release, BeniCoverage::Releases.of_series(Beni::Vendor.release_series(release))
    end
  end

  def test_a_series_outside_the_supported_list_is_rejected
    error = assert_raises(KeyError) { BeniCoverage::Releases.of_series("3.4") }

    assert_match(/3\.4/, error.message)
  end
end
