# frozen_string_literal: true

require "open3"

module BeniCoverage
  # What the C functions beni calls answer on each supported release,
  # read by running Ruby code that reaches them: +ReleaseDiff+ says a
  # definition changed, a probe says whether its answers did. Each probe
  # under +tasks/probes/+ is named for one C function and reaches it
  # through a Ruby method whose C body calls it on every supported
  # release. An answer that differs is a lead to weigh against SPEC,
  # never a verdict, so the query gates nothing.
  #
  # Each release runs an mruby executable built once from upstream's
  # untouched default config, in the tree +Releases+ unpacks under
  # +tmp/+, so beni's own build of the vendor tree is left alone.
  module Probe
    DIR = File.expand_path("../../probes", __dir__)

    # One case of a probe whose answers differ across releases.
    Case = Data.define(:label, :answers)

    module_function

    # The C functions a probe exists for.
    def available(dir = DIR)
      Dir.glob(File.join(dir, "mrb_*.rb")).map { |path| File.basename(path, ".rb") }.sort
    end

    # The probes to run — those +requested+, or else every +changed+
    # function a probe exists for — and the +changed+ functions no probe
    # covers.
    def scope(requested, changed, available)
      unknown = requested - available
      raise ArgumentError, "no probe for #{unknown.join(", ")}" unless unknown.empty?

      [requested.empty? ? changed & available : requested, changed - available]
    end

    # Each supported release's mruby executable, built on first use.
    def interpreters
      Releases::SUPPORTED.keys.to_h { |release| [release, interpreter(release)] }
    end

    def interpreter(release)
      tree = Releases.source_root(release)
      mruby = File.join(tree, "bin", "mruby")
      return mruby if File.executable?(mruby)

      stage_source_parts(release, File.dirname(tree))
      system({ "MRUBY_CONFIG" => "default" }, "rake", "-j", "all", chdir: tree, exception: true)
      mruby
    end

    # The source a release's tarball leaves out, such as the Prism
    # submodule its compiler gem builds from.
    def stage_source_parts(release, vendor_dir)
      pair = Beni::Vendor.source_part_pair("prism", release)
      return unless pair

      Releases.stage(Beni::Vendor.prism(vendor_dir:, version: pair[:version], sha256: pair[:sha256]))
    end

    # Each release's answers to +name+'s probe, label to answer.
    def run(name, interpreters, dir = DIR)
      interpreters.transform_values do |mruby|
        output, status = Open3.capture2e(mruby, "-r", File.join(dir, "prelude.rb"), File.join(dir, "#{name}.rb"))
        found = answers(output)
        status.success? ? found : found.merge("the probe itself" => "exit #{status.exitstatus}")
      end
    end

    # The prelude's lines, each a label and an answer split by a tab.
    def answers(output)
      output.each_line(chomp: true).filter_map { |line| line.split("\t", 2) if line.include?("\t") }.to_h
    end

    # The cases of one probe whose answer is not the same on every
    # release in +outputs+; a case a release never reached answers there
    # as missing.
    def differing(outputs)
      labels = outputs.values.flat_map(&:keys).uniq
      labels.filter_map do |label|
        answers = outputs.transform_values { |found| found.fetch(label, "(missing)") }
        Case.new(label:, answers:) if answers.values.uniq.size > 1
      end
    end
  end
end
