# frozen_string_literal: true

require "test_helper"
require "rake"
require "tmpdir"
require "beni/tasks"
require_relative "fresh_rake_application"

module Beni
  # The tasks on a build platform a selected dependency's built-in pair
  # ships no checksum for: they load, and only setting that dependency
  # up fails, before anything downloads.
  class TestTasksMissingChecksum < Minitest::Test
    include FreshRakeApplication

    PLATFORM_WITHOUT_CHECKSUM = "riscv64-linux"

    PER_PLATFORM_DEFINITION = proc do
      toolchain "wasi-sdk" do
        version "30.0"
        sha256 "arm64-macos" => "cafe"
      end
    end

    def test_the_tasks_load_and_clean_on_a_platform_without_the_checksum
      on_platform_without_checksum do |dir|
        build_tree = File.join(dir, "mruby", "build", "wasi")
        FileUtils.mkdir_p(build_tree)

        capture_io { Rake::Task["beni:clean"].invoke }

        refute_path_exists build_tree
      end
    end

    def test_setting_up_the_dependency_names_it_and_the_platform_and_downloads_nothing
      on_platform_without_checksum do |dir|
        error = assert_raises(Error) { capture_io { Rake::Task["beni:vendor:setup:wasi_sdk"].invoke } }

        assert_includes error.message, "wasi-sdk"
        assert_includes error.message, PLATFORM_WITHOUT_CHECKSUM
        refute_path_exists File.join(dir, ".cache")
      end
    end

    def test_a_per_platform_definition_without_the_platform_fails_setup_alike
      on_platform_without_checksum(PER_PLATFORM_DEFINITION) do |dir|
        error = assert_raises(Error) { capture_io { Rake::Task["beni:vendor:setup:wasi_sdk"].invoke } }

        assert_includes error.message, "wasi-sdk 30.0"
        assert_includes error.message, PLATFORM_WITHOUT_CHECKSUM
        refute_path_exists File.join(dir, ".cache")
      end
    end

    private

    # Loads the tasks for a wasi target with the build platform swapped
    # for one the wasi-sdk pair ships nothing for, adding +declarations+
    # to the Rakefile block.
    def on_platform_without_checksum(declarations = nil)
      dir = Dir.mktmpdir("beni-missing-checksum")
      with_build_platform(PLATFORM_WITHOUT_CHECKSUM) do
        load_wasi_tasks(dir, declarations)
        yield dir
      end
    ensure
      FileUtils.rm_rf(dir) if dir
    end

    def load_wasi_tasks(dir, declarations)
      Tasks.new do
        vendor_dir dir
        target(:wasi) { toolchain "wasi-sdk" }
        instance_exec(&declarations) if declarations
      end
    end

    def with_build_platform(platform)
      original = Vendor::BUILD_PLATFORM
      swap_build_platform(platform)
      yield
    ensure
      swap_build_platform(original) if original
    end

    def swap_build_platform(platform)
      Vendor.send(:remove_const, :BUILD_PLATFORM)
      Vendor.const_set(:BUILD_PLATFORM, platform)
    end
  end
end
