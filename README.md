# Beni

beni gives Rust developers a magnus-like experience for mruby: a Ruby gem
manages the mruby build chain, and Rust crates expose a safe, typed API over
the archive it builds. Extracted from the
[kobako](https://github.com/elct9620/kobako) project; APIs follow 0.x semver
semantics and may still evolve between minor versions.

```
beni gem ──rake beni:build──▶ archive + sidecar ──▶ beni-sys ──▶ beni crate
```

> [!WARNING]
> The `beni` crate does not yet cover the full mruby C API. Anything missing
> stays reachable through the unsafe `beni::sys` escape hatch — issue reports
> for the gaps you hit are welcome.

## Packages

All four packages release in lockstep under a single version.

| Package | Registry | Role |
|---|---|---|
| `beni` gem | rubygems.org | Rake tasks + DSL config that download mruby and build the archive |
| `beni-sys` crate | crates.io | bindgen FFI surface over the mruby C API |
| `beni` crate | crates.io | safe typed wrapper over `beni-sys`, aligned with magnus idioms |
| `beni-macros` crate | crates.io | the `beni` crate's `wrap`, `TypedData`, and `InlineStruct` macros, used through `beni` |

## Getting started

### Build the mruby archive with the gem

Add `beni` to your Gemfile and install the task library in your Rakefile:

```ruby
require "beni/tasks"

Beni::Tasks.new
```

```bash
rake beni:build
```

This downloads the default mruby release, builds it with mruby's untouched
upstream default config, and stages `vendor/mruby/build/host/lib/` with the
archive and its `libmruby.flags.mak` compile-flags sidecar — everything the
crates need. The archive's own file name follows the toolchain that built it
(`libmruby.a`, `libmruby.lib` under MSVC), and the sidecar names it.

To tune the build, declare a config path and generate the seed:

```ruby
Beni::Tasks.new do
  build_config "build_config/mruby.rb"
end
```

`rake beni:config` writes a self-contained copy of the upstream default
config to that path. The file is yours to edit — add targets, gems, or
defines; beni never rewrites it.

### Embed mruby from Rust

Add the `beni` crate to your Cargo.toml, then point archive discovery at
the vendor tree the gem staged:

```bash
BENI_VENDOR_DIR=$PWD/vendor cargo build
```

A crate ships its Ruby surface as a `Gem` and installs it during
interpreter setup:

```rust
use beni::{method, Error, Gem, Module, Mrb, Value};

fn answer(_mrb: &Mrb, _self: Value) -> i32 {
    42
}

struct WidgetGem;

impl Gem for WidgetGem {
    fn init(mrb: &Mrb) -> Result<(), Error> {
        let widget = mrb.define_class(c"Widget", mrb.class_object())?;
        widget.define_method(mrb, c"answer", method!(answer, 0))?;
        Ok(())
    }
}

fn main() {
    let mrb = Mrb::open().expect("mruby interpreter");
    mrb.init_gem::<WidgetGem>().expect("Widget surface");
    // Widget#answer now returns 42 to any Ruby code the interpreter runs.
}
```

An interpreter is carried between threads but never reached from two at
once. `Mrb` is `Send` and not `Sync`: handing one to another thread
compiles, while sharing it needs a `Mutex` of your own. A handle stays on
the thread that made it; wrap it in `beni::value::Opaque` to carry it
along, and unwrap it there with `Mrb::get_inner`.

Every build needs the archive: with no discovery variable set the build
fails naming the ones it looked for, rather than handing you a crate
whose every call aborts later. Any C API the typed wrapper does not
cover stays reachable through the unsafe `beni::sys` escape hatch.

### Cross-compile for WASI

Declare a `wasi` target referencing the `wasi-sdk` dependency:

```ruby
Beni::Tasks.new do
  build_config "build_config/mruby.rb"

  target :host
  target :wasi do
    dependency "wasi-sdk"
  end
end
```

and append the cross build to the generated config. `target:` picks
the WASI target, `wasm32-wasip1` when omitted:

```ruby
MRuby::CrossBuild.new("wasi") do |conf|
  conf.toolchain :wasi, target: "wasm32-wasip2"
end
```

| mruby release | `conf.toolchain :wasi` resolves to |
|---|---|
| ships its own wasi toolchain file (4.1 onward) | that file, kept as is |
| ships none | the one `beni:vendor:setup` stages, taking the same `target:` |

To vendor another wasi-sdk release, define the dependency with one
checksum per build platform, keyed as wasi-sdk names its tarballs. A
platform the table leaves out refuses setup:

```ruby
dependency "wasi-sdk" do
  version "35.0"
  sha256 "arm64-macos" => "…", "x86_64-linux" => "…"
end
```

`rake beni:build` points either file at the vendored wasi-sdk. A
cross-compiled cargo target never reads the vendor tree, so name the
staged archive and the wasi-sdk root. Cargo must build for the target
the archive was built for:

```bash
MRUBY_LIB_DIR=$PWD/vendor/mruby/build/wasi/lib \
WASI_SDK_PATH=$PWD/vendor/wasi-sdk \
cargo build --target wasm32-wasip2
```

### Prism Source

An mruby release whose compiler gem parses with Prism keeps Prism in a
git submodule, which the release tarball leaves out. beni vendors that
commit for the release series it ships a pair for, such as 4.1, and stages
it into the mruby tree on `beni:vendor:setup`. For any other release,
declare the `prism` dependency with that submodule's commit; the
definition selects it and replaces a vendored one:

```ruby
Beni::Tasks.new do
  version "<mruby release>"

  dependency "prism" do
    version "<ruby/prism commit>"
    sha256 "…"
  end
end
```

The commit is the one the release records for
`mrbgems/mruby-compiler/lib/prism`.

## Toolchain

beni targets plain mruby and is not bound to WebAssembly. `rust-toolchain.toml`
keeps `wasm32-wasip1` and `wasm32-wasip2` only as build-verification targets
for downstream wasi consumers (kobako). For those targets two versions move in
lockstep, in both this repo and kobako; host builds are unaffected.

| Version | Lockstep reason |
|---|---|
| Rust channel | `crt1-command.o` references `__wasi_init_tp` from 1.96 on |
| wasi-sdk 33 | its `libc.a` supplies `__wasi_init_tp` |

## Development

After checking out the repo, run `bin/setup` to install dependencies, then
`bundle exec rake` for the default gate (tests + RuboCop + Steep). The repo
dogfoods its own gem: the Rakefile wires `Beni::Tasks` with the verification
config `build_config/mruby.rb`. It builds host, wasm32-wasip1 and
wasm32-wasip2 archives, and a repo-local rake chain verifies the crates
against each:

```bash
bundle exec rake rust:verify   # beni:build + check/test (host) + check/link (wasm32)
```

Behavior contracts live in `SPEC.md` — the source of truth the
implementation follows.

## Contributing

Bug reports and pull requests are welcome on GitHub at
https://github.com/elct9620/beni.

## License

The gem and crates are available as open source under the terms of the
[Apache License 2.0](https://www.apache.org/licenses/LICENSE-2.0).
