# frozen_string_literal: true

require "test_helper"
require "tmpdir"

require_relative "../../tasks/support/beni_rust"

# A release series whose compiler shares parse state across the process
# runs the crates' tests on one thread; every other runs them in parallel.
class TestRustTestEnv < Minitest::Test
  def setup
    @source = Dir.mktmpdir("beni-rust-source")
  end

  def teardown
    FileUtils.remove_entry(@source)
  end

  def test_a_4_1_release_runs_the_tests_on_one_thread
    stage_source("4.1.1")

    assert_equal({ "RUST_TEST_THREADS" => "1" }, BeniRust.test_env(@source))
  end

  def test_a_4_0_release_leaves_the_thread_count_to_cargo
    stage_source("4.0.0")

    assert_empty BeniRust.test_env(@source)
  end

  private

  def stage_source(version)
    File.write(File.join(@source, Beni::Vendor::Tarball::VERSION_MARKER), "#{version}\n")
  end
end
