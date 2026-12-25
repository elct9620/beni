# frozen_string_literal: true

require_relative "vendor/platform"
require_relative "vendor/downloader"
require_relative "vendor/checksum"
require_relative "vendor/unvendored_checksum"
require_relative "vendor/tarball"
require_relative "vendor/dependency"
require_relative "vendor/built_in_pairs"

module Beni
  # Vendor dependency façade. Owns each dependency's built-in pair and
  # the factory methods that build declarative +Dependency+ values anchored
  # on a caller-supplied +vendor_dir+; +Beni::Tasks+ calls the factories
  # with each selected dependency's resolved +(version, sha256)+ to wire
  # +file+ / +task+ declarations. Network download lives in
  # +Vendor::Downloader+, SHA256 verification in +Vendor::Checksum+,
  # tarball extraction in +Vendor::Tarball+, and the per-dependency
  # pipeline composition in +Vendor::Dependency+.
  #
  # Honors +BENI_VENDOR_BASE_URL+ to move every download to a mirror.
  module Vendor
    # Transitive dependencies, folded into the selected set at
    # task-definition time: referencing wasi-sdk implies mruby.
    TRANSITIVE_DEPENDENCIES = { "wasi-sdk" => %w[mruby] }.freeze

    # Dependencies completing the mruby source rather than serving a target.
    # No reference selects one: a top-level definition does, or a built-in
    # pair the selected mruby version's release series has.
    MRUBY_SOURCE_PARTS = %w[prism].freeze

    # Known dependency names mapped to their factory methods — the name
    # domain the DSL validates against and +Beni::Tasks+ dispatches on.
    DEPENDENCY_FACTORIES = {
      "mruby" => :mruby,
      "wasi-sdk" => :wasi_sdk,
      "prism" => :prism
    }.freeze

    # What every wasi toolchain file beni has shipped says about itself,
    # and an mruby release's own does not.
    WASI_TOOLCHAIN_MARKER = "beni:vendor:setup"

    # Where a dependency staging somewhere other than its own name under
    # the vendor tree unpacks; every other one unpacks at its name.
    STAGED_DIRS = {
      "prism" => File.join("mruby", "mrbgems", "mruby-compiler", "lib", "prism")
    }.freeze

    module_function

    def wasi_sdk(vendor_dir:, version: nil, sha256: nil)
      version ||= built_in_version("wasi-sdk")
      # The release tag carries the major version only; tarballs carry the
      # full version plus the platform.
      Dependency.new(
        name: "wasi-sdk",
        version_label: "#{version} (#{BUILD_PLATFORM})",
        base_url: "https://github.com/WebAssembly/wasi-sdk/releases/download/wasi-sdk-#{version.split(".").first}",
        tarball_name: "wasi-sdk-#{version}-#{BUILD_PLATFORM}.tar.gz",
        top_level_dir: "wasi-sdk-#{version}-#{BUILD_PLATFORM}",
        vendor_dir: vendor_dir,
        expected_sha256: sha256 || built_in_sha256("wasi-sdk", version)
      )
    end

    def mruby(vendor_dir:, version: nil, sha256: nil)
      version ||= built_in_version("mruby")
      Dependency.new(
        name: "mruby",
        version_label: version,
        base_url: "https://github.com/mruby/mruby/archive/refs/tags",
        tarball_name: "#{version}.tar.gz",
        top_level_dir: "mruby-#{version}",
        vendor_dir: vendor_dir,
        expected_sha256: sha256 || built_in_sha256("mruby", version)
      )
    end

    # The Prism source mruby's compiler gem carries as a git submodule,
    # which a release's source tarball leaves out. +version+ is a
    # +ruby/prism+ commit. It stages where the compiler gem reads the
    # submodule from, so mruby's build does not fetch it.
    def prism(vendor_dir:, version:, sha256:)
      Dependency.new(
        name: "prism",
        version_label: version,
        base_url: "https://github.com/ruby/prism/archive",
        tarball_name: "#{version}.tar.gz",
        top_level_dir: "prism-#{version}",
        vendor_dir: vendor_dir,
        staged_dir: staged_dir("prism"),
        expected_sha256: sha256
      )
    end

    # When BENI_VENDOR_BASE_URL is set, all tarballs are fetched from that
    # mirror, which serves each dependency's tarball under its exact
    # +tarball_name+.
    def base_url_for(default)
      override = ENV.fetch("BENI_VENDOR_BASE_URL", nil)
      return default if override.nil? || override.empty?

      override.chomp("/")
    end

    # The version +name+'s built-in pair vendors.
    def built_in_version(name)
      BUILT_IN_PAIRS.fetch(name).fetch(:version)
    end

    # The built-in pair completing +mruby_version+'s source as +name+:
    # the one its release series vendors, or +nil+ when the series has none.
    def source_part_pair(name, mruby_version)
      MRUBY_SOURCE_PAIRS[name]&.fetch(release_series(mruby_version), nil)
    end

    # The release series +mruby_version+ belongs to: its major and minor
    # number, such as "4.1" for "4.1.1" or "4.1.0-rc2".
    def release_series(mruby_version)
      mruby_version.split(".").first(2).join(".")
    end

    # Where +name+ unpacks, relative to the vendor tree.
    def staged_dir(name)
      STAGED_DIRS.fetch(name, name)
    end

    # The wasi-sdk root +beni:build+ hands a wasi toolchain file: the
    # caller's +WASI_SDK_PATH+, else the one unpacked in +vendor_dir+.
    def wasi_sdk_root(vendor_dir:)
      ENV.fetch("WASI_SDK_PATH") { File.join(vendor_dir, staged_dir("wasi-sdk")) }
    end

    # The built-in checksum for +name+ at +version+, resolved for
    # +platform+ as +platform_sha256+ does; +nil+ for any version other
    # than the vendored one — mruby's TOFU pinning path.
    def built_in_sha256(name, version, platform = BUILD_PLATFORM)
      return nil unless version == built_in_version(name)

      platform_sha256(BUILT_IN_PAIRS.fetch(name).fetch(:sha256), name:, version:, platform:)
    end

    # The checksum verifying +name+ at +version+ on +platform+: a single
    # one as given, or +platform+'s entry of a table keyed by build
    # platform. A table carrying no entry for +platform+ returns an
    # +UnvendoredChecksum+, which setup rejects, rather than letting
    # another platform's checksum stand in.
    def platform_sha256(sha256, name:, version:, platform: BUILD_PLATFORM)
      return sha256 unless sha256.is_a?(Hash)

      sha256.fetch(platform) { UnvendoredChecksum.new(name:, version:, platform:) }
    end

    # Put a wasi toolchain file in the staged mruby source, where
    # mruby's +conf.toolchain :wasi+ resolves it from. One the tree
    # already holds that beni did not write — an mruby release's own —
    # is kept; otherwise the gem-shipped file is written, so a
    # re-extracted tree or an older beni's copy converges on this
    # release's definition. Returns the staged path.
    def stage_wasi_toolchain_file(vendor_dir:)
      target = File.join(vendor_dir, "mruby", "tasks", "toolchains", "wasi.rake")
      return target if File.exist?(target) && !File.read(target).include?(WASI_TOOLCHAIN_MARKER)

      # `__dir__ || "."`: __dir__ is only nil under eval, which never
      # loads this file; the fallback satisfies steep's String? typing.
      source = File.expand_path("vendor/toolchains/wasi.rake", __dir__ || ".")
      FileUtils.mkdir_p(File.dirname(target))
      FileUtils.cp(source, target)
      target
    end
  end
end
