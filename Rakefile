# frozen_string_literal: true

require "bundler/gem_tasks"
require "minitest/test_task"

# Unit tests only — the consumer-scenario harnesses under
# test/scenarios/ vendor a full mruby tree whose own *_test.rb files
# the default glob would sweep in.
Minitest::TestTask.create do |t|
  t.test_globs = ["test/test_*.rb", "test/beni/**/test_*.rb"]
end

require "rubocop/rake_task"

RuboCop::RakeTask.new

require "steep/rake_task"

Steep::RakeTask.new

# Dogfooding: the repo builds its own vendored mruby through the gem's
# task library, exactly like a consumer with a custom build config
# would. build_config/mruby.rb is the verification config beni:build
# stages — host + wasm32-wasip1 + wasm32-wasip2 with the ABI defines
# the beni crates' verification mirrors. The gem's default stays mruby's
# untouched upstream build_config/default.rb.
require "beni/tasks"
require_relative "build_config/beni_build_config"

# BENI_MRUBY_VERSION selects the mruby release the chain builds; unset,
# it builds the gem's default.
MRUBY_VERSION = ENV.fetch("BENI_MRUBY_VERSION", nil)

Beni::Tasks.new do
  # The Rust tasks read this tree, so it stays put whatever
  # BENI_VENDOR_DIR a shell exports.
  vendor_dir "vendor"
  build_config "build_config/mruby.rb"
  version MRUBY_VERSION if MRUBY_VERSION

  target :host
  BeniBuildConfig::WASI_BUILDS.each_key do |name|
    target(name.to_sym) { dependency "wasi-sdk" }
  end
end

Dir.glob(File.join(__dir__, "tasks", "*.rake")).each { |f| load f }

task default: %i[test rubocop steep api:surface api:formats]
