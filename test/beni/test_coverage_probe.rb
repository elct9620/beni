# frozen_string_literal: true

require "test_helper"
require "tmpdir"

require_relative "../../tasks/support/beni_coverage"

# A directory of probes stands in for tasks/probes/, and a shell script
# for each release's mruby executable.
class TestCoverageProbe < Minitest::Test
  Probe = BeniCoverage::Probe

  def setup
    @dir = Dir.mktmpdir
    %w[prelude.rb mrb_equal.rb mrb_cmp.rb].each { |name| File.write(File.join(@dir, name), "") }
  end

  def teardown
    FileUtils.remove_entry(@dir)
  end

  def test_the_probes_available_are_the_c_functions_named_by_files
    assert_equal %w[mrb_cmp mrb_equal], Probe.available(@dir)
  end

  def test_no_request_runs_every_changed_function_a_probe_covers
    names, unprobed = Probe.scope([], %w[mrb_equal mrb_gc_step], %w[mrb_cmp mrb_equal])

    assert_equal %w[mrb_equal], names
    assert_equal %w[mrb_gc_step], unprobed
  end

  def test_a_request_runs_the_named_probes_whatever_changed
    names, = Probe.scope(%w[mrb_cmp], %w[mrb_equal], %w[mrb_cmp mrb_equal])

    assert_equal %w[mrb_cmp], names
  end

  def test_a_request_for_a_function_without_a_probe_is_refused
    error = assert_raises(ArgumentError) { Probe.scope(%w[mrb_absent], [], %w[mrb_cmp]) }
    assert_match "mrb_absent", error.message
  end

  def test_only_cases_answering_differently_across_releases_are_reported
    cases = Probe.differing(
      "4.0.0" => { "kept" => "1", "moved" => "0", "dropped" => "nil" },
      "4.1.0" => { "kept" => "1", "moved" => "nil" }
    )

    assert_equal [
      BeniCoverage::Probe::Case.new(label: "moved", answers: { "4.0.0" => "0", "4.1.0" => "nil" }),
      BeniCoverage::Probe::Case.new(label: "dropped", answers: { "4.0.0" => "nil", "4.1.0" => "(missing)" })
    ], cases
  end

  def test_each_release_answers_through_its_own_interpreter
    interpreters = { "4.0.0" => interpreter("case\\told"), "4.1.0" => interpreter("case\\tnew") }
    outputs = Probe.run("mrb_equal", interpreters, @dir)

    assert_equal({ "4.0.0" => { "case" => "old" }, "4.1.0" => { "case" => "new" } }, outputs)
  end

  def test_a_probe_that_aborts_answers_its_exit_status
    outputs = Probe.run("mrb_equal", { "4.0.0" => interpreter("case\\tnil", status: 3) }, @dir)

    assert_equal({ "case" => "nil", "the probe itself" => "exit 3" }, outputs.fetch("4.0.0"))
  end

  private

  def interpreter(output, status: 0)
    File.join(@dir, "mruby-#{output.hash.abs}").tap do |path|
      File.write(path, "#!/bin/sh\nprintf '#{output}\\nnoise without a tab\\n'\nexit #{status}\n")
      File.chmod(0o755, path)
    end
  end
end
