# frozen_string_literal: true

require_relative "lib/beni/version"

Gem::Specification.new do |spec|
  spec.name = "beni"
  spec.version = Beni::VERSION
  spec.authors = ["Aotokitsuruya"]
  spec.email = ["contact@aotoki.me"]

  spec.summary = "mruby vendoring and build toolchain"
  spec.description = "Vendors mruby and builds its static archive through a Rake task " \
                     "library, with generated build configs for customization. Aims to grow " \
                     "into a full mruby dependency manager."
  spec.homepage = "https://github.com/elct9620/beni"
  spec.license = "Apache-2.0"
  spec.required_ruby_version = ">= 3.3.0"
  spec.metadata["homepage_uri"] = spec.homepage
  spec.metadata["source_code_uri"] = "#{spec.homepage}/tree/main"
  spec.metadata["changelog_uri"] = "#{spec.homepage}/blob/main/CHANGELOG.md"

  # Require MFA for gem pushes, protecting the gem from supply chain
  # attacks by ensuring no one can publish a new version without
  # multi-factor authentication.
  # See: https://guides.rubygems.org/mfa-requirement-opt-in/
  spec.metadata["rubygems_mfa_required"] = "true"

  # The gem ships its library, its signatures, and the documents a user
  # reads; naming them keeps a file added anywhere else out of the
  # package. `sig/patches/` types this repo's own Steep run, not the gem.
  spec.files = IO.popen(%w[git ls-files -z lib sig README.md LICENSE CHANGELOG.md],
                        chdir: __dir__, err: IO::NULL) do |ls|
    ls.readlines("\x0", chomp: true).reject { |f| f.start_with?("sig/patches/") }
  end
  spec.bindir = "exe"
  spec.executables = spec.files.grep(%r{\Aexe/}) { |f| File.basename(f) }
  spec.require_paths = ["lib"]

  # Beni's public surface is a Rake task library (Beni::Tasks) and a
  # builder that drives mruby's own rake, so rake is a real runtime
  # dependency, not just a development tool.
  spec.add_dependency "rake", "~> 13.0"

  # For more information and examples about making a new gem, check out our
  # guide at: https://guides.rubygems.org/make-your-own-gem/
end
