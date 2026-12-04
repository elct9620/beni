# frozen_string_literal: true

module Beni
  module Vendor
    # ---- Built-in pairs ----------------------------------------------------
    # The version and checksum pair this release vendors per toolchain.
    # wasi-sdk ships one tarball per build platform, so its checksum is
    # keyed by +BUILD_PLATFORM+ (values from the GitHub release asset
    # digests); mruby's source archive is host-agnostic with a single
    # checksum.
    #
    # wasi-sdk: must be >= 26 for native WASI setjmp/longjmp support.
    # 33's +libc.a+ supplies +__wasi_init_tp+, which Rust's
    # wasm32-wasip1 +crt1-command.o+ references from 1.96 onward. Keep in
    # lockstep with the channel in +rust-toolchain.toml+ — in both this
    # repo and kobako.
    BUILT_IN_PAIRS = {
      "mruby" => {
        version: "4.1.0",
        sha256: "4785adffb6d77ef14d3a4ae443e91304e751c1d4bb02d84ee5ff134635fac6e2"
      },
      "wasi-sdk" => {
        version: "33.0",
        sha256: {
          "arm64-linux" => "4f98ee738c7abb45c81a94d1461fc53cc569d1cd01498951c8184d841a027844",
          "arm64-macos" => "85c997a2665ead91673b5bb88b7d0df3fc8900df3bfa244f720d478187bbdc78",
          "x86_64-linux" => "0ba8b5bfaeb2adf3f29bab5841d76cf5318ab8e1642ea195f88baba1abd47bce",
          "x86_64-macos" => "18f3f201ba9734e6a4455b0b6410690395a55e9ffa9f6f5066f66083a94b93b3"
        }
      }
    }.freeze

    # The built-in pairs of the mruby source parts, keyed by the exact
    # mruby version whose source each completes: the commit that release's
    # submodule records. A later release of one series may record another.
    MRUBY_SOURCE_PAIRS = {
      "prism" => {
        "4.1.0" => {
          version: "c0e37816e97e23e92524a4070e1b99a4025bc63f",
          sha256: "1d90fcd65f78c361d8fb1f9a835611e3f48c1816471feed6764204f037f73383"
        }
      }
    }.freeze
  end
end
