# Beni Specification

## Purpose

Beni gives Rust developers a magnus-like experience for mruby. A Ruby gem manages the mruby build chain; Rust crates expose a safe, typed API over the archive it builds.

```
beni gem ──builds──> archive ──exposed by──> Rust crates (safe, typed API)
```

## Users

Beni serves two kinds of user.

| User | Need |
|---|---|
| Rust developers who embed mruby | typed, memory-safe APIs instead of raw FFI |
| Rakefile-based projects | a reproducible mruby archive build wired into their own build pipeline |

## Impacts

Each row names a mechanism and its effect.

| Mechanism | Effect |
|---|---|
| `beni` crate dependency | a Rust project calls mruby without writing or maintaining FFI declarations by hand |
| `rake beni:build` | a Rust project produces the archive without vendoring mruby source or scripting tarball downloads |
| `conf.toolchain :wasi` | once a target declaration references `wasi-sdk`, a build config cross-compiles for a wasm32 WASI target, `wasm32-wasip1` unless it names another |
| wasm32 WASI cross-compile settings | come with the mruby release, or with beni for a release carrying none, instead of living hand-maintained inside the consumer's config |
| one installed beni release | the same `version`, `build_config`, `target`, and `toolchain` declarations always build the same way: same dependency versions, compile flags, and staged layout |
| documentation host | renders the published crates without an archive, so the typed surface can be read before a build chain exists to try it against |
| disabling default features | a project embedding mruby without a gem a capability feature carries — compiling Ruby at run time, running fibers — drops the surface that needs that gem, rather than linking code it never calls |

## Success criteria

Beni succeeds when every condition yields its outcome.

| Condition | Outcome |
|---|---|
| fresh checkout runs `rake beni:build` | the archive and its compile-flags sidecar sit at the staged path for every target the build config defines |
| a consumer's own cargo project depends on the `beni` crate; `BENI_VENDOR_DIR` points at that vendor tree | it links the archive and runs a Ruby surface it defined through `Mrb::open` |
| `beni` crate behavior | verified from outside the crate, through its public paths alone, so every export those paths reach — the `sys` escape hatch among them — fails the suite the moment it stops being public |
| default features disabled; archive built without mruby's compiler and fiber gems | the `beni` crate builds and links; none of the capability features' surface is reachable |
| outside a documentation build; no archive discovery variable set | the build fails on every cargo target, naming the variables archive discovery consults |
| documentation build; no archive present | renders the typed surface from documentation bindings the published package carries and the repository does not |
| a target declaration references `wasi-sdk`; the build config defines a target cross-compiled for wasm32; `MRUBY_LIB_DIR` names that target's staged path; `WASI_SDK_PATH` names the unpacked wasi-sdk root | a `wasm32-wasip1` or `wasm32-wasip2` cross-build for the target that archive was built for succeeds |
| the build config defines a target cross-compiled for the other macOS architecture; `MRUBY_LIB_DIR` names that target's staged path | a cross-build for that architecture succeeds |

## Non-goals

Beni excludes the following scope.

| Non-goal | Boundary |
|---|---|
| A WebAssembly project | `wasm32-wasip1` and `wasm32-wasip2` are downstream verification targets only |
| Embedding mruby into Ruby programs | the gem only manages the toolchain for Rust consumers |
| CRuby extension support | magnus and rb-sys own that boundary |

## Packages

One repository; the gem and the three published crates release in lockstep under a single version number.

| Package | Registry | Responsibility |
|---|---|---|
| `beni` gem | rubygems.org | Rake tasks + DSL config that download mruby and build the archive for the crates to consume |
| `beni-sys` crate | crates.io | `-sys` style FFI surface over the mruby C API, generated against the discovered archive per supported mruby version |
| `beni` crate | crates.io | safe typed wrapper over `beni-sys`, aligned with magnus idioms |
| `beni-macros` crate | crates.io | the `beni` crate's attribute and derive macros, reached through the `beni` crate's re-exports as `magnus`'s are through `magnus` |
| `beni-tests` crate | not published | the `beni` crate's behavior suite, held outside the crate so each test reaches it through public paths alone |

Responsibility boundary: the gem stages dependencies and archives; `beni-sys` binds them. The `beni` crate is the only package consumers write Rust against. `beni-macros` is reached through it: its macros are named through `beni` and expand to code against it. A consumer whose own build gates on the archive depends on `beni-sys` directly as well, its build script reading the width, release, debug-hook, and bigint metadata it publishes, as a `magnus` consumer reads `rb-sys`'s.

`beni-tests` ships to no one; it holds the `beni` crate's behavior from where a consumer stands. What no consumer can observe — an invariant internal to the crate — stays tested inside it.

## Features

### beni gem — toolchain management

Consumers install the task library in their Rakefile:

```ruby
require "beni/tasks"

Beni::Tasks.new do
  version "4.0.0"
  build_config "build_config/mruby.rb"

  target :host
  target :wasi do
    toolchain "wasi-sdk"
  end

  toolchain "wasi-sdk" do
    version "33.0"
    sha256 "arm64-macos" => "…", "x86_64-linux" => "…"
  end
end
```

#### Rakefile Settings

Relative `vendor_dir` and `build_config` paths resolve against the Rakefile's working directory. For `vendor_dir`, an explicit declaration overrides `BENI_VENDOR_DIR`, which overrides the default.

| Setting | Declared as | Default |
|---|---|---|
| `vendor_dir` | `vendor_dir <path>` — where dependencies unpack and mruby builds | `vendor/` under the Rakefile's working directory |
| `version` | `version <string>` — the mruby release version to download | `"4.0.0"` |
| `build_config` | `build_config <path>` — mruby build-config file path | undeclared — mruby's untouched upstream default config |
| targets | target declaration, optionally with a block of toolchain references | `host` when no target declaration appears |
| dependencies | toolchain reference inside a target block; toolchain definition at the top level | selection is reference-driven, `prism` excepted; every dependency other than `mruby` defaults to its built-in pair |

Target names match the `MRuby::Build.new(<name>)` names in the config; mruby names a build defined without a name `host`. Any target declaration replaces the `host` default; the declared set is the whole set.

`BENI_VENDOR_BASE_URL`, set to a non-empty URL, moves every dependency download to a mirror: each tarball is fetched from that URL joined with the tarball's own file name. The selected checksum verifies a mirrored tarball as it verifies any other.

#### Task Outcomes

Each task leaves this state.

| Task | Outcome |
|---|---|
| `beni:build` | dependencies staged, the archive built per target |
| `beni:clean` | every mruby build tree removed, declared or not, the vendored source and mruby's cloned gem sources kept |
| `beni:config` | self-contained, editable build config generated at the `build_config` path |
| `beni:vendor:setup` | selected dependencies downloaded and unpacked; a wasi toolchain file in place when `wasi-sdk` is selected |
| `beni:vendor:clean` | every dependency beni stages removed, selected or not, the tarball cache kept |
| `beni:vendor:clobber` | vendor tree removed entirely, tarball cache included |

#### Behaviors

The tasks keep these contracts.

| Behavior | Contract |
|---|---|
| Version convergence | The vendor tree converges on each dependency's selected version: `beni:vendor:setup` replaces a staged dependency at any other version, and `beni:build` rebuilds the archives; a stale dependency never survives a version change. |
| Dependency unpack | `beni:vendor:setup` unpacks from the tarball cache, downloading only the selected versions' tarballs it lacks; every unpacked tarball, cached or fresh, must match its dependency's selected checksum. |
| Dependency selection | The selected set is every target declaration's toolchain references plus the transitive dependencies beni resolves automatically (referencing `wasi-sdk` implies `mruby`); `mruby` is always selected. `prism` is selected when the selected mruby version's release series has a built-in prism pair, or by a `prism` definition; any other toolchain definition selects nothing by itself, and one for a dependency nothing references is inert. |
| Build & verify | `beni:build` builds every target the build config defines, then verifies each declared target produced its compile-flags sidecar and the archive that sidecar names; a target no `target` declaration names is not verified. The config owns the target definitions; beni never reads it. |
| Staged path | Dependencies unpack at their own names under the vendor tree (the mruby source at `mruby/`), `prism` excepted, which unpacks as the prism tree; each target's archive and compile-flags sidecar stage at `mruby/build/<name>/lib/` — the staged path. |
| Archive auto-discovery | The crates auto-discover only the `host` build's archive, serving host cargo targets; any other is reachable only via `MRUBY_LIB_DIR`. |
| Compile-flags sidecar | Every build writes each archive's sidecar; it is the single ABI-alignment channel to the crates. |

#### Version Selection

`version` selects mruby; a toolchain definition never names `mruby`. Every other dependency's selected version and checksum default to its built-in pair, and a toolchain definition replaces both. `prism`'s built-in pair is the one vendored for the selected mruby version's release series; for a series with none, only a definition selects `prism`. A dependency released as one tarball per build platform downloads the build platform's tarball.

| Source | Selected checksum |
|---|---|
| mruby, default `version` | the one the installed release ships |
| mruby, any other `version` | the pin that `version`'s first download establishes |
| built-in pair | its checksum; per-platform: the downloaded tarball's |
| toolchain definition | its `sha256`: a single one on every build platform; per-platform: the build platform's |

A per-platform built-in pair or toolchain definition carries one checksum per tarball, keyed by build platform; a single `sha256` matches one tarball, so a per-platform dependency defined with one fails checksum verification on every other build platform. A per-platform pair or definition lacking the build platform's checksum names the dependency and platform and downloads nothing. No other platform's checksum or tarball stands in. The mruby pin persists alongside the tarball cache and shares its lifecycle; once `beni:vendor:clobber` removes both, the next download establishes a new pin.

#### Wasi Toolchain File

The wasi toolchain file carries the wasm32 WASI cross-compile settings. A staged mruby source already holding one that beni did not write — an mruby release's own — keeps it; beni supplies one to any other. A re-extracted tree never lacks it, and a build config using it needs no toolchain setup of its own.

| Aspect | Contract |
|---|---|
| Not written by beni | kept; its settings apply instead of beni's |
| Beni's | written into the staged mruby source by every `beni:vendor:setup` run selecting `wasi-sdk` whose source holds no file beni did not write; replaces one an earlier beni wrote |
| Activation | `conf.toolchain :wasi` inside the build config's cross-build definition |
| Beni's WASI target | the activation's `target` parameter, `wasm32-wasip1` when omitted — the parameter and default mruby's own file takes |
| wasi-sdk root | `WASI_SDK_PATH`, `/opt/wasi-sdk` when unset; `beni:build` sets it to the vendor tree's unpacked `wasi-sdk` unless the caller has |

#### Prism Source

mruby releases whose compiler gem parses with Prism carry it as a git submodule, which a release's source tarball leaves out. The built-in prism pair of the selected version's release series or a `prism` definition supplies it, so a build config including that compiler gem builds from the tarball alone.

| Aspect | Contract |
|---|---|
| Selected | when the selected mruby version's release series has a built-in prism pair, or by a top-level `prism` definition; never by a toolchain reference |
| Built-in pair | keyed by a release series: the commit its releases' submodule records; none for a series whose compiler gem does not parse with Prism, nor for a series the installed beni ships no pair for. A release whose submodule records a commit other than its series' pair builds only with a `prism` definition |
| `version` | a `ruby/prism` commit; beni stages a definition's as given, without comparing it to the commit the mruby release's submodule records |
| Source | that commit's `ruby/prism` source tarball, verified against the selected checksum |
| Staged | as the prism tree; a re-extracted mruby source never lacks it while `prism` is selected |
| A release whose compiler gem does not parse with Prism | the prism tree is staged and nothing reads it |

#### Config Generation

`beni:config` seeds customization. It writes a self-contained equivalent of the configured `version`'s upstream default config to the `build_config` path.

| Property | Contract |
|---|---|
| Dependencies | requires nothing from beni at build time |
| Usability | builds without edits |
| Ownership | the consumer's; edited to define further targets, cross-compiled ones included |
| Rewrites | beni never rewrites the file |
| Parent directories | missing ones are created |
| Existing file | never overwritten; generation fails |

### beni-sys crate — FFI surface

#### Sidecar Reading

The crate follows the `-sys` crate convention. A compile-flags sidecar flag holds only for the compiler that built the archive.

| Sidecar entry | Use |
|---|---|
| archive file name | archive looked up under it, in the directory discovery resolved |
| compiler | compiles the C shims beside the bindings |
| compile flags | given to that compiler for the C shims unchanged; binding generation takes only the declaration flags, in the form its own toolchain reads |
| libraries the archive needs linked | the ones linked, each under the name its own token carries |

Binding generation parses the headers with its own toolchain, never that compiler. It takes only the flags deciding what the headers declare: macro definitions and removals, and the language standard. The target, the sysroot, and the header tree are the crate's own.

mruby writes the sidecar in the form of the toolchain that built the archive. The archive's file name, each library's name, and each compile flag take that form; a GNU-style toolchain and MSVC differ in all three. Each token is read for what it is rather than for one toolchain's form of it. A host cargo target is served by an archive from any of mruby's host toolchains; which one built it is the archive's to state.

#### Archive Discovery

One archive serves one cargo build target. Archive discovery is environment-driven, highest precedence first. The highest-precedence variable set is the sole source, never falling back to a lower one:

1. `MRUBY_LIB_DIR` — the `-sys` crate `*_LIB_DIR` convention — names the directory containing the active target's archive and compile-flags sidecar.
2. `BENI_VENDOR_DIR` names the vendor tree the gem populated. The crate reads the `host` build's staged path, serving host cargo targets only. A cross-compiled cargo target never reads the vendor tree and requires `MRUBY_LIB_DIR`.
3. With neither variable set, the build fails, naming the variables it consults.

A documentation build runs no archive discovery, so an archive discovery variable set in one changes nothing.

#### Cross Targets

The supported cross targets are wasm32 and the other macOS architecture. A build for any other cross-compiled cargo target fails and names the unsupported target.

| Cross target | Toolchain |
|---|---|
| `x86_64-apple-darwin` from an `aarch64-apple-darwin` host, and the reverse | none — the host compiler builds either |
| wasm32 | wasi-sdk, unpacked root `WASI_SDK_PATH`, default `/opt/wasi-sdk` |

The sidecar does not record which macOS architecture an archive was built for. `MRUBY_LIB_DIR` naming the other architecture's archive resolves and fails at link.

A sidecar that records the target its archive was built against holds every build to it: a cargo target other than the recorded one fails naming both, wasm32 or not. For wasm32, the sidecar records the toolchain root and the target, and both are required. The root in effect is that root, and the cargo target is that target; a build finding a different root, or no root or target recorded, fails naming what it has. One root reached by two spellings is one root. The libraries the sidecar names link from that root's sysroot for that target.

#### Version Bounds

An archive states its own version in the header tree staged beside it. No upper bound is declared: the FFI surface is generated from the discovered archive's own headers rather than declared per version.

| Archive | Outcome |
|---|---|
| at or above the minimum supported mruby release | builds |
| below it | the `beni-sys` build fails, named by the version its own headers record |
| headers state no version | fails the same way |
| a release the crates have not reconciled with | not rejected; its changes appear as compile failures |
| a release candidate | builds as the release it declares |
| an earlier patch release of a supported release series | builds as its series; beni verifies each supported series against its newest patch release only |

Such a compile failure is a symbol the wrapper calls that the archive does not declare, or a layout the crates pin.

Each operation returns what the C function it wraps returns on the running release. Where releases differ, that function decides. Beyond it, this specification states what the crate adds: a conversion, a shape the release's C signature dictates, or a guard where the running release's C behavior would be unsafe behind a safe signature.

The behavior this specification states is promised on final releases only.

#### Supported Configurations

The crate supports these configurations.

| Configuration | Supported |
|---|---|
| boxing | word boxing, no boxing |
| language standard | any under which mruby declares its never-returning functions as never-returning |

That is the standard in effect under each of mruby's own toolchains, whether set or the compiler's default. A standard losing that form leaves those declarations in a shape the bindings do not carry, and the typed wrapper's diverging raise does not compile. Binding generation parses under the standard the sidecar names. Where it names none, the archive was built under its compiler's default, which binding generation's own toolchain need not share. Binding generation then parses under a standard that keeps the form, not under that dependency's default.

#### Width Metadata

The crate publishes the configured integer width and the configured float width to its direct dependents, as the integer-width metadata and the float-width metadata. Both are read from the bindings the build uses: the discovered archive's own, or the documentation bindings in a documentation build.

The build fails for bindings that declare no integer width, and for bindings of an archive configured outside what the crates support:

| Unsupported archive configuration |
|---|
| built without floating point |
| a GC arena of fixed size |
| built with NaN boxing |

#### Release Metadata

The crate publishes the release series the bindings declare to its direct dependents as the release metadata. It is read from the bindings the build uses, as the widths are; the documentation bindings declare the release they were generated from.

#### Debug-hook Metadata

The crate publishes whether the archive carries the debug hooks to its direct dependents as the debug-hook metadata. It is read from the bindings the build uses, as the widths are.

| Bindings declare in the interpreter state | Metadata |
|---|---|
| the code fetch hook | `true` |
| no code fetch hook | `false` |

#### Bigint Metadata

The crate publishes whether the archive is a bigint archive to its direct dependents as the bigint metadata. It is read from the bindings the build uses, as the widths are; the documentation bindings, generated from the upstream default configuration, report a bigint archive.

| Bindings declare | Metadata |
|---|---|
| the arbitrary-width Integer conversions mruby declares under `MRB_USE_BIGINT` | `true` |
| none of them | `false` |

#### Layout Check

The `bindgen-layout-tests` cargo feature, disabled by default, turns on the layout check in a build that generates its bindings from the discovered archive. Enabling it adds no surface.

| Feature | Generating build |
|---|---|
| disabled | checks no layout |
| enabled | fails to compile on a type whose Rust layout differs from the one binding generation read from the headers, naming the type |

#### Documentation Build

A documentation build renders the whole typed surface where no archive can be staged. Every other build generates its bindings from the discovered archive's own headers.

| Aspect | Documentation build |
|---|---|
| Bindings | the documentation bindings |
| Linking | none |
| Cargo targets | host only |
| Archive discovery | does not run; an archive discovery variable set changes nothing |
| Layout check | none; the documentation bindings carry no layout check |

### beni crate — typed wrapper

#### Cargo features

The surface a consumer gets by default is mruby's core capability plus every
capability feature. Features fall on two axes:

| Axis | Carries | Default |
|---|---|---|
| capability feature | a capability mruby keeps in a gem rather than its core | enabled |
| dependency feature | conversions to a third-party Rust crate's types, gated as `magnus` gates the same integration | disabled |

Enabling any feature only adds surface. No combination of features removes or
replaces an item another combination carries, across the crate and inside a
type alike. A feature carries operations, never the shapes their results are
reported in. So the error a fallible operation returns has one shape in every
build, and a consumer matching on it writes the same match whatever they enabled.

##### Capability features

A consumer who never wanted the gem behind a capability feature can drop the
surface that needs it and still have a crate that builds. The feature states whether a consumer wants the
capability, not whether the archive in front of the crate carries it:

| Rule | Effect |
|---|---|
| gem inventory | the crate reads none and adapts to no archive |
| which surface exists | the consumer's declaration decides it |
| archive lacks what the declaration names | the consumer's to reconcile |

`compiler` is a capability feature, enabled by default. It carries exactly the
function surface mruby's compiler gem defines: the compiler context and the loads
that compile Ruby source into the running interpreter. Loading precompiled
bytecode needs no compiler and stays outside it. The parse message a compile
failure is reported in stays outside it too, being a result shape. Disabling
default features is how a consumer that never compiles Ruby at run time says so.

`fiber` is a capability feature, enabled by default. It carries exactly the
surface mruby's fiber gem defines: creating, resuming, testing, and yielding a
fiber, and reading the current one. The `Fiber` handle and its downcast, which
reads only the value tag, stay outside it.

##### Dependency features

A third-party trait that bounds a core capability is no dependency feature:
`bytemuck`, whose `Pod` bounds `InlineStruct`, is a dependency of every build.

`bytes` is a dependency feature carrying the `bytes` crate's `Bytes`, mirroring
`magnus`'s `RString::to_bytes` and the conversions its `bytes` feature carries:

| Operation | Effect |
|---|---|
| string handle read | reads its bytes as a `Bytes` |
| `TryConvert` | converts a String into a `Bytes` |
| `TryIntoValue` | copies a `Bytes` into a new String |

#### Handle, values, and conversions

The crate owns every Rust-level abstraction over the C API: an RAII interpreter
handle (`Mrb`, opened via `Mrb::open`), `Value` newtypes, and class and module
definition. These typed conversions convert values between Rust and Ruby:

| Conversion | Role |
|---|---|
| `IntoValue` | out of Rust, total |
| `TryIntoValue` | out of Rust, fallible past a length limit; covers every `IntoValue` |
| `IntoRString` | out of Rust into a string handle, for an argument only a string fills, mirroring `magnus`'s `IntoRString`; fallible as `TryIntoValue` is |
| `FromValue` | the downcast that reads a value only as what its type tag already is |
| `TryConvert` | the conversion a method's receiver and arguments go through, mirroring `magnus`'s `TryConvert` |

##### Type discrimination

Type discrimination is the typed handle's `FromValue` downcast, magnus's
`from_value`. Every type tag a value a typed caller holds can carry, the break
tag aside, converts into a handle. A handle accepts precisely what this table
names and rejects every other value:

| Handle | Accepts |
|---|---|
| `Qnil` / `Qtrue` / `Qfalse` | `nil` / `true` / `false` |
| `Qundef` | the undefined value no Ruby code can name; `value::qundef()` returns it, and it converts back into a value only through an `unsafe` `as_value` whose caller keeps that value from reaching Ruby code, mirroring `magnus` |
| `Integer` | an Integer, of the fixed-width or the arbitrary-width tag |
| `Fixnum` | an Integer of the fixed-width tag |
| `RBignum` | an Integer of the arbitrary-width tag; the handle exists only in a build against a bigint archive |
| `Float` / `Symbol` | a Float / a Symbol |
| `Flonum` | a Float the value word carries itself: some floats under word boxing with inline floats, every float without boxing, none under word boxing without inline floats |
| `RFloat` | a Float the collector allocates: every Float `Flonum` does not take |
| `RString` / `RArray` / `RHash` | a String / Array / Hash, subclass instances included |
| `Range` | a Range its `initialize` has set up — narrower than its tag |
| `Proc` | a Proc |
| `RClass` | a class or a singleton class |
| `RModule` | a module |
| `ExceptionClass` | a class descending from `Exception` — narrower than its tag |
| `Exception` | an exception object |
| `RObject` | an ordinary object — what `Object.new` allocates, and `new` on any class whose instances no other row names |
| `Fiber` / `RStruct` / `RSet` / `RComplex` / `RRational` | a Fiber / Struct / Set / Complex / Rational, from the gem defining each |
| `RTypedData` | a data object, holding a payload or not |
| `RInlineStruct` | an inline struct of any type |
| `RCptr` | a bare C pointer a C extension boxed |

The include-class, environment, freed-slot, and backtrace tags stay inside the
VM and carry no handle. The break tag is read through `ReprValue::as_break`. A
value reports whether it is `nil` (`ReprValue::is_nil`, as magnus's does); no
other per-type predicate exists. A class handle reports whether it names a
singleton class (`RClass::is_singleton`).

##### Numeric handle reads

Numeric handles read out as Rust numbers, mirroring `magnus`:

| Handle | Reads out as | Mirrors |
|---|---|---|
| `Integer` / `Fixnum` | each Rust integer type, through `to_` and the type's name: `to_i8` … `to_i128`, `to_isize`, `to_u8` … `to_u128`, `to_usize` | the same reads on `Integer` / `Fixnum` |
| `RBignum` | each Rust integer type of 32 bits or wider: `to_i32` … `to_i128`, `to_isize`, `to_u32` … `to_u128`, `to_usize` | the same reads on `RBignum` |
| `Float` | `f64` | `Float::to_f64` |

An integer read yields the Integer's value wherever the target's range holds it,
whichever tag carries it, and otherwise returns an `Err` carrying the
`RangeError` the TryConvert numbers rules name for a Rust integer. A `Fixnum` read into `i64` or `i128` is total and returns the
value itself; every other integer read returns a `Result`, a `Fixnum` read into
`isize` included, since a 64-bit configured integer width on a 32-bit target
holds values no `isize` does. An `RBignum` reports its sign, `is_positive` and
`is_negative`, as magnus's does. The `Float` read is total.

##### IntoValue rules

`IntoValue` converts a Rust value or typed handle into a `Value` and cannot
fail. `TryIntoValue` rejects a value past the string length limit or the array
length limit, or a range whose bounds mruby cannot compare, with an `Err`
carrying `ArgumentError`. Each row names its trait;
the `IntoValue` rows marked "always" also raise nothing and run no Ruby:

| Source | Result | Trait |
|---|---|---|
| `Value` | passes through unchanged | `IntoValue`, always |
| a scalar: `bool`, or a Rust integer or float the width rules admit | boxes into its Ruby value | `IntoValue`, always |
| `()` | `nil` | `IntoValue`, always |
| a typed handle on a Ruby value: every Type discrimination handle but `Qundef`, the `TryConvert`-only handles `NumericValue`, `Time`, `RFile`, and `Enumerator`, and `Obj<T>` | yields that same value | `IntoValue`, always |
| `Id` | boxes into the symbol value it names | `IntoValue`, always |
| `BoxValue<T>` | yields the rooted value, held in the arena before the root is released | `IntoValue` |
| `T: TypedData` | a data object: a new instance of the class its type names for it, as `obj_wrap` does | `IntoValue`, for every type keeping the `TypedData` contract |
| `Inline<T>` | the handle's own value, an inline struct | `IntoValue`, for every type keeping the `InlineStruct` contract |
| a `T` the `InlineStruct` macros implement | a new instance of its type's class, as `Inline::new` does | `IntoValue`, for every type keeping the `InlineStruct` contract |
| `String` / `&str` / `char` | a new String of its UTF-8 bytes | `TryIntoValue` |
| `CString` / `&CStr` | a copy of its bytes before the NUL in a new String | `TryIntoValue` |
| `PathBuf` / `&Path` | a new String of the path's bytes on a Unix target, of its UTF-8 text with each invalid sequence replaced on any other | `TryIntoValue` |
| `Bytes`, with the `bytes` feature | a copy of the bytes in a new String | `TryIntoValue` |
| `Option<T>` | `nil` for `None`, `T`'s conversion for `Some` | `TryIntoValue` |
| a tuple of 1 to 12 elements | a new Array of each element's conversion | `TryIntoValue` |
| a `core::ops` range | a new Range of its bounds' conversions, an open end as `nil` and `..` exclusive | `TryIntoValue` |
| `Vec<T>` of a native type | a new Array of each element's conversion | `TryIntoValue` |
| `HashMap<K, V>` / `BTreeMap<K, V>` of native types | a new Hash of each pair's conversion; a pair whose key raises while the Hash stores it is left out, as `magnus`'s conversion leaves it | `TryIntoValue` |

A `Vec` or map converts only native types, the `unsafe` `IntoValueFromNative`
trait marking them as it does in `magnus`, so no Rust heap structure carries a
`Value` into the conversion. Each element or pair converts in its own arena
scope, so the arena grows by the new collection alone, whatever its length. The
first element's or pair's `Err` ends the conversion.

###### Number widths

A Rust number type converts into an Integer or Float `Value` only where every
value it holds fits the configured integer width or configured float width, or
where a bigint archive holds it, so the conversion stays total. A Rust integer
the configured integer width holds boxes into a fixed-width Integer, any other
into an arbitrary-width one:

| Rust type | Converts under |
|---|---|
| `i8` / `i16` / `i32` / `u8` / `u16` | every configured integer width |
| `u32` / `i64` | a 64-bit configured integer width, or a bigint archive |
| `isize` | a configured integer width no narrower than the cargo target's pointer width, or a bigint archive |
| `u64` / `usize` / `i128` / `u128` | a bigint archive |
| `f32` | every configured float width |
| `f64` | a 64-bit configured float width |

A Rust number type outside its row's condition has no conversion and fails to
compile.

##### FromValue rules

`FromValue` converts a `Value` by the target's rule:

| Target | Converts | Otherwise |
|---|---|---|
| `Value` | identity — the value itself | total, never rejects |
| a typed handle | what the Type discrimination table names for the handle | rejects |

Only `Value` and the typed handles have a `FromValue`; every other Rust type
converts through `TryConvert`.

##### TryConvert contract

`TryConvert` returns the converted value, or an `Err` carrying the exception
mruby raises for the same mismatch, worded as mruby words it. It runs no user
Ruby. Each rule names what converts. Every other value is rejected with the `TypeError`
"*value* cannot be converted to *target*", unless the rule names another error:

| Placeholder | Names |
|---|---|
| *value* | the value's class — or `nil`, `true`, or `false` itself |
| *target* | the Ruby class the rule converts from |

##### TryConvert handles

The targets below convert by their own rule, and a handle among them converts what its `FromValue` downcast converts and nothing more:

| Target | Converts | Error for any other value |
|---|---|---|
| `Value` | identity — the value itself | never fails |
| `bool` | Ruby truthiness — `nil` and `false` to `false`, every other value to `true` | never fails |
| `Option<T>` | `nil` to `None`; any other value by `T`'s rule to `Some` | `T`'s `Err` where `T` rejects |
| `RString` / `RArray` / `RHash` / `Symbol` | downcast only | default `TypeError`; *target* is the handle's Ruby class |
| `Range` | downcast only | a Range nothing initialized: the `ArgumentError` "uninitialized range" mruby raises reading one; any other value: default `TypeError`, *target* `Range` |
| `NumericValue` | any value whose class descends from `Numeric`, as `magnus`'s does | default `TypeError`; *target* is `Numeric` |
| `Time` / `RFile` / `Enumerator` | an instance of the class the time, io, or enumerator gem binds to `Time` / `IO` / `Enumerator`, as `magnus`'s handles do; nothing in an interpreter without that gem | default `TypeError`; *target* is `Time` / `IO` / `Enumerator` |
| `RClass` / `RModule` / `ExceptionClass` | downcast only | `TypeError` "*value* is not a class", "*value* is not a module", or "*value* is not a class inheriting Exception" |
| `Proc` | a `Proc` alone | `TypeError` "wrong argument type *class* (expected Proc)" |
| `Qnil` / `Qtrue` / `Qfalse` / `Exception` / `RObject` / `Fiber` / `RStruct` / `RSet` / `RRational` / `RComplex` / `RInlineStruct` / `RCptr` | downcast only | `TypeError` "wrong argument type *value* (expected *name*)" |

mruby has no implicit `to_str`, `to_ary`, or `to_hash` conversion. A class,
module, or exception-class handle's *value* is the inspected form, as mruby
words a class or module mismatch. `Proc` dispatches no `to_proc`; mruby
converts to a `Proc` only a block being passed. An `Exception` handle dispatches
no `exception`. `Qundef` has no `TryConvert`. `NumericValue`, `Time`, `RFile`, and
`Enumerator` have no downcast: telling one needs the class the interpreter
holds. The gem handles read that class from `Object`'s constant table, so no
`const_missing` runs, and need no cargo feature, since they call nothing the gem
links.

In "wrong argument type *value* (expected *name*)", *value* is named as mruby's
own type check names it. *name* is the name that check gives the handle's type
tag — `Exception`, `Object`, `Fiber`, `Struct`, `Set`, `Rational`, `Complex`,
`istruct`, or `cptr` — and, for `Qnil` / `Qtrue` / `Qfalse`, `NilClass` /
`TrueClass` / `FalseClass`.

##### TryConvert numbers

Rust integer and float targets take the numeric values mruby's own C-method arguments take, and a Rust integer target reads every Integer its own range holds, as the integer reads do; the `Integer` and `Float` handles convert as the paragraph after this table says:

| Target | Converts | *target* |
|---|---|---|
| `i8` / `i16` / `i32` / `i64` / `i128` / `u8` / `u16` / `u32` / `u64` / `u128` / `isize` / `usize` | an Integer, or a Float truncated toward zero | `Integer` |
| a non-zero Rust integer, `NonZeroI8` … `NonZeroUsize` | as its integer does | as its integer |
| `f64` / `f32` | a Float, or an Integer widened | `Float` |
| `Integer` handle | the downcast, a Float truncated toward zero, an arbitrary-width Integer kept whole | `Integer` |
| `Fixnum` / `RBignum` handle | what the `Integer` handle converts, carried by the handle's own tag | `Integer` |
| `Float` handle | the downcast, an Integer widened | `Float` |
| `Flonum` / `RFloat` handle | what the `Float` handle converts, carried by the handle's own form | `Float` |

The `Integer` and `Float` handles take any non-downcast numeric value as the
number mruby's own numeric coercion yields. This mirrors `magnus`'s conversions
through `to_int` and `to_f` without dispatching either. `f64` and `f32` convert
under every configured float width. An `f32` narrows a wider Float to its
nearest `f32`, and a magnitude beyond `f32` becomes an infinity.

| Target | Value | Error |
|---|---|---|
| Rust integer, `Integer` handle | an infinite or NaN Float | the `RangeError` mruby raises |
| Rust integer | an Integer of the fixed-width tag outside the target's own range | `RangeError` "*value* out of range", *value* its inspected form |
| Rust integer | an Integer of the arbitrary-width tag outside the target's own range | `RangeError` "integer out of range", as mruby raises for it |
| `Fixnum` handle | an Integer of the arbitrary-width tag | `RangeError` "integer too big for fixnum" |
| `RBignum` handle | an Integer of the fixed-width tag | `RangeError` "integer too small for bignum" |
| `Flonum` handle | a Float the collector allocates | `RangeError` "float out of range for flonum" |
| `RFloat` handle | a Float the value word carries | `RangeError` "float in range for flonum" |
| non-zero Rust integer | zero | `ArgumentError` "value must be non-zero" |
| `f64` / `f32`, `Float` handle | `nil` | `TypeError` "can't convert nil into Float", as mruby raises |

##### TryConvert text and collections

Text targets convert a String's bytes; sequence and map targets convert each
element by its own type's rule:

| Target | Converts | *target* |
|---|---|---|
| `String` | UTF-8 bytes | `String` |
| `char` | UTF-8 bytes holding exactly one character | `String` |
| `CString` | any bytes without an embedded NUL | `String` |
| `PathBuf` | any bytes on a Unix target, UTF-8 bytes on any other | `String` |
| `Bytes`, with the `bytes` feature | any bytes | `String` |
| `Vec<T>` / `[T; N]` / a tuple of 1 to 12 elements | an Array | `Array` |
| `HashMap<K, V>` / `BTreeMap<K, V>` | a Hash, each key and value | `Hash` |

Bytes that are not UTF-8 where UTF-8 is required are rejected with the `ArgumentError`
"invalid UTF-8 byte sequence". For `char`, a string of any other length than one
character is rejected with the `TypeError` with *target* `char`. For `CString`, an
embedded NUL is rejected with the `ArgumentError` mruby raises for it. No path protocol
applies — mruby has no `to_path`.

A sequence returns the first element's `Err`, a map the first `Err`. A
fixed-length target converts an Array of exactly its length, and returns the
`TypeError` "expected Array of length *N*" for any other.

| Target | Element types | An element stays reachable |
|---|---|---|
| `Vec<T>`, `HashMap<K, V>`, `BTreeMap<K, V>` | owned types only | while its own conversion runs |
| `[T; N]`, a tuple | any type `TryConvert` converts to, a `Value` or typed handle included | as the Garbage collection section promises for every value handed to Rust |

An owned target's conversion therefore grows the arena by at most one element
or pair, whatever the length. The `unsafe` `TryConvertOwned` trait marks the
owned types, mirroring `magnus`'s; a fixed-length array or a tuple is itself an
owned type when every element type is.

##### TryConvert data

Data targets convert a data object or an inline struct:

| Target | Converts | Result |
|---|---|---|
| `RTypedData` | any data object, holding a payload or not | typed handle |
| `&T` / `Obj<T>` for `T: TypedData` | a data object holding a payload of `T`'s data type | reference to the payload, or typed handle |
| `Inline<T>`, or a `T` the `InlineStruct` macros implement, for `T: InlineStruct` | an inline struct whose class belongs to `T` | typed handle, or a copy of the payload |

Every other value is rejected with a `TypeError`. For `&T` / `Obj<T>` it is the one
mruby's own data-type check raises:

| Target | Value | `TypeError` message |
|---|---|---|
| `RTypedData`, `&T` / `Obj<T>` | no data object | "wrong argument type *value* (expected C data)" |
| `&T` / `Obj<T>` | a data object of another data type | "wrong argument type *name* (expected *T name*)" |
| `&T` / `Obj<T>` | a data object holding no payload | "uninitialized *class* (expected *T name*)" |
| `Inline<T>` / `T: InlineStruct` | any other value | "wrong argument type *value* (expected *T name*)" |

For `RTypedData` and the inline struct targets, *value* is named as mruby's own
type check names it. *name* is the other data type's name and *class* the
data object's class. *T name* is the name `T`'s data type declares, or for an
inline struct target the name `T` declares. The reference borrows the payload
for as long as its data object stays reachable.

##### Numeric quantities

Integer and float quantities cross the typed surface as Rust's own types, never
as the configured-width integer or float the raw bindings declare:

| Quantity | Rust type |
|---|---|
| an index or offset mruby counts back from the end when it is negative | `isize` |
| every other count, length, or offset — one mruby never computes with as a negative value, whether it rejects a negative one or cannot be handed one | `usize` |
| an integer mruby produces — an Integer's value, an object identifier | `i64`, holding every configured integer width |
| a float mruby produces — a Float's value, a parsed float, a numeric conversion's result | `f64`, holding every configured float width |

So a signature reads the same under every configured integer width and every
configured float width. An index, offset, or length beyond what the configured
integer width holds stands for the width's minimum or maximum it exceeds, so it
never wraps onto an in-range position. The crate takes each configured width
from its own metadata alone.

#### Strings

Rust bytes convert to a new mruby string, returned as a typed `RString`. A
string constructs four ways:

| Construction | Result |
|---|---|
| copying | a new string owning a copy of Rust bytes |
| from a C string | a new string owning a copy of a NUL-terminated C string's bytes before the NUL, mirroring `magnus`'s `str_from_c_str` |
| with capacity | an empty string with a preallocated buffer, as Ruby's `String.new(capacity:)` reserves for appends that follow, mirroring `magnus`'s `str_buf_new` |
| borrowed static | a string aliasing a borrowed static buffer, without copying its bytes |

A copying, C-string, or capacity construction past the string length limit
returns an `Err` carrying `ArgumentError`. The borrowed static construction
checks no length and cannot fail. It is the no-copy counterpart of the copying
conversion. The buffer must stay valid for the whole run of the program, since
mruby never frees it. The construction enforces this as a `'static` requirement,
making a dangling alias impossible. mruby treats such a string copy-on-write: an
in-place append or resize reallocates first, then behaves like any other string.
magnus has no direct analogue, so this construction anchors on mruby's own
`mrb_str_new_static`, with `mrb_str_new_lit` the convenience that borrows a
string literal.

##### Byte Reads

Rust reads an mruby string's bytes these ways. The reads below never raise. A String allocated without content, as `String.allocate` makes one, reads as zero bytes.

| Read | Yields | Rejects |
|---|---|---|
| borrowed slice | a byte view of the string, mirroring `magnus`'s `unsafe` `RString::as_slice` | — |
| owned `String` | the bytes when valid UTF-8 | a non-string tag, or non-UTF-8 bytes |
| owned `Vec<u8>` | arbitrary bytes | a non-string tag |
| owned `Bytes`, read from a string handle with the `bytes` feature | arbitrary bytes | — |

##### Fallible Reads

A string handle also reads its bytes in ways that return an `Err`:

| Read | Yields | `Err` when |
|---|---|---|
| owned `String` | the bytes | bytes not UTF-8: the `ArgumentError` "invalid UTF-8 byte sequence" |
| `char` | the one character | bytes not UTF-8: the same `Err`; other than exactly one character: a `TypeError` |
| NUL-terminated C-string view | the bytes, guaranteed to end in a `\0`, suitable for a C boundary | an embedded NUL: the `ArgumentError` mruby raises |

The `String`, `char`, and C-string reads mirror `magnus`'s `RString::to_string`,
`to_char`, and `to_c_string`, the reads the `String`, `char`, and `CString`
`TryConvert` rules make. A C string cannot carry an embedded NUL.

##### Numeric Parses

Rust also parses a string's bytes to a number, strictly or leniently as the
caller asks. Each `Err` carries the exception mruby raises for the bytes. An
integer parse returns the `Integer` handle, so a bigint archive's integer past
the configured width arrives whole.

| Parse | Yields | `Err` when | Anchor |
|---|---|---|---|
| integer | the integer in a given radix | invalid radix; past the integer width; strict: not an integer | `mrb_str_to_integer` |
| float | the float | strict: not a float | `mrb_str_to_dbl` |

The radix is one of 2 through 36, or 0 to auto-detect a leading base prefix
(`0x`, `0b`, `0o`) — the radixes Ruby's `String#to_i` accepts. A radix outside
that domain is invalid input to either kind of integer parse. An integer past
the configured integer width of an archive without bigint is an `Err` too.

A strict parse rejects any input that is not a clean number, trailing
characters included. A lenient parse reads the way Ruby's
`String#to_i` and `String#to_f` do. It takes the leading number, ignores
trailing characters, and returns `0` when no number begins the bytes, never an
`Err` for malformed content.

##### Numeric Conversions

An `Integer` handle and a `Float` handle convert as follows.

| Conversion | Example | `Err` when | Mirrors |
|---|---|---|---|
| `Integer` to a new `RString` in a given radix, as Ruby's `Integer#to_s(base)` | `12345` to `"3039"` in base 16 | radix outside 2 through 36: the `ArgumentError` mruby raises | `mrb_integer_to_str` |
| `Float` to the `Integer` it truncates toward zero, as Ruby's `Float#to_i` | `3.9` to `3`, `-3.9` to `-3` | infinite or NaN float, which has no integer: a `RangeError` | `mrb_float_to_integer` |

##### Integer Construction

`Mrb` constructs an Integer from a Rust integer, mirroring `magnus`'s `Ruby`
constructors of the same names. Each construction is total and runs no Ruby:

| Construction | Yields | Exists |
|---|---|---|
| `integer_from_i64` / `integer_from_u64` / `integer_from_i128` / `integer_from_u128` | an `Integer` holding the value, of the fixed-width tag where the configured integer width holds it and the arbitrary-width tag otherwise | where `IntoValue` converts the Rust type |
| `fixnum_from_i64` / `fixnum_from_u64` | the `Fixnum` where the configured integer width holds the value, otherwise an `Err` carrying the `RBignum` | in a build against a bigint archive |
| `bignum_from_i64` / `bignum_from_u64` | the `RBignum` where the configured integer width does not hold the value, otherwise an `Err` carrying the `Fixnum` | in a build against a bigint archive |

##### Numeric Arithmetic

Two numeric values add, subtract, or multiply into a new numeric value, the way
Ruby's `+`, `-`, and `*` do on `Integer` and `Float` — `2 + 3` to `5`, `2 + 3.5`
to `5.5`. The result stays in mruby's value domain:

| Operands | Result |
|---|---|
| both integers, result fits the configured integer width | an `Integer` of the fixed-width tag |
| both integers, result beyond the configured integer width, against a bigint archive | an `Integer` of the arbitrary-width tag |
| either operand a float | a `Float`; the integer operand widens |
| integer arithmetic exceeding the configured integer width, against any other archive | an `Err` carrying a `RangeError` |
| either operand of a Ruby subclass of `Numeric` | an `Err` carrying a `TypeError` |

Each operation dispatches its receiver on the numeric tag rather than trusting
it. magnus offers no mruby-native arithmetic — its `coerce_bin` routes through
the full Ruby coercion protocol with no mruby counterpart. These operations
anchor on mruby's own `mrb_num_add` / `mrb_num_sub` / `mrb_num_mul`.

##### String Appends

A registered method grows an `RString` in place, the way Ruby's `String#<<`
extends its receiver, by appending:

| Append | Source |
|---|---|
| bytes | Rust bytes |
| string (`buf_append`) | another mruby string's bytes |
| coerced value | any value coerced to a string, as Ruby's `String#concat` accepts a non-string argument |

A C string appends as its bytes before the NUL, as `magnus`'s byte append takes
it. The coerced append is the dispatching counterpart to the byte and string
appends.

##### String Operations

Beyond reading and appending, a string offers these operations:

| Operation | Ruby | Result |
|---|---|---|
| duplicate | `String#dup` | an independent copy |
| frozen copy | — | a frozen string holding the same bytes, mirroring `magnus`'s `RString::new_frozen`: the string itself when it is already frozen, otherwise a new copy that leaves the original unfrozen |
| byte equality against another | `String#==` | total read; dispatches nothing, never raises |
| byte-content order against another | `String#<=>` | total read; dispatches nothing, never raises |
| intern own bytes | `String#intern` | the typed `Symbol` they name |
| concatenate with another string | `String#+` | a new string |

The intern creates the symbol when it does not yet exist, and dispatches nothing.
Like every creating intern, it returns an `Err` for bytes too long to name a
symbol.

The concatenation anchors on mruby's own `mrb_str_plus`. The result is a freshly
allocated string holding both operands' bytes, and neither operand is mutated.
It is the non-mutating counterpart of the in-place append, which grows its
receiver. With both operands already strings, it dispatches nothing; a result
past the string length limit returns an `Err` carrying `ArgumentError`.

##### Resize and Search

A registered method also resizes and reads a string:

| Operation | Result |
|---|---|
| resize length in place | truncates, or extends with zero bytes |
| substring by character range | the substring, or nothing when the range falls outside the string |
| search for a substring | the first match's byte index at or after a start offset; nothing when absent |

The search is a total read that dispatches nothing and never raises. A negative
offset counts from the string's end. An offset past the end finds nothing. An
empty substring is found at the offset itself.

#### Symbols

The typed surface carries an interned id as the typed `Id`, and a symbol value
as the typed `Symbol` — `magnus`'s split:

| Type | Carries |
|---|---|
| `Id` | the id itself, which is not a value |
| `Symbol` | the handle on the symbol value that boxes the id |

Each converts into the other safely. The conversion dispatches nothing, never
raises, and needs no interpreter. A signature taking or yielding a name reads
the same whatever the raw bindings call the interned id.

`Id` is where the raw id itself converts: a raw id reifies into an `Id`, and an
`Id` reads its raw id back out. Through these conversions a consumer working below the
typed surface hands an id to `beni::sys` and takes one back.
Reading the id out is safe. Reifying one is `unsafe`, like every conversion into
the typed domain. A wrongly reified id has a concrete cost: the name reification
below returns, for an id naming no symbol, a value carrying no String handed
back as one.

##### Name Interning

The Rust-side name reaches the intern in these forms:

| Name form | Interns |
|---|---|
| NUL-terminated C string | the bytes up to the first NUL |
| borrowed byte slice carried with its own length | the exact bytes the slice spans |
| mruby String value | its bytes |
| borrowed static buffer | the caller's bytes, aliased without copying |

The length-carrying byte slice is the general form. A name that embeds a NUL or
is not NUL-terminated interns whole, where the C-string form would stop at the
first NUL.

The static intern is the no-copy counterpart of the copying interns: the
interned name aliases the caller's bytes instead of owning a copy. The borrowed
buffer must stay valid for the whole run of the program and end in a NUL, which
a `'static` C string guarantees, since mruby keeps the pointer, never frees it,
and reads the byte past the name. This
intern anchors on mruby's own `mrb_intern_static`, with `mrb_intern_lit` the
convenience that borrows a string literal.

##### Intern Outcomes

The interns and the existence checks behave as follows. None dispatches.

| Operation | Yields | `Err` |
|---|---|---|
| intern | the `Id` the name interns to, creating the symbol when none exists yet | the `ArgumentError` mruby raises for a name of `UINT16_MAX` bytes or more; from mruby 4.1, for a new name through any intern but the static one, the `RuntimeError` "symbol table overflow" mruby raises when a sweep leaves the interpreter at its limit of dynamic symbols |
| id existence check | the `Id` the name already interns to, or nothing | never raises |
| symbol existence check | the `Symbol` boxing the `Id` the name already interns to, or nothing | never raises |

The interns mirror `magnus`'s `intern`, and the existence checks its `check_id`
and `check_symbol`. A name of `UINT16_MAX` bytes or more is too long to be a
symbol; every shorter name interns. An existence check takes the name as a
length-carrying byte slice and never creates a symbol. It returns nothing for a
name not yet interned, and nothing for a name too long to be a symbol.

##### Id Equality

An `Id` and a `Symbol` compare and hash as follows — the equality and hashing
`magnus` gives the two:

| Pair | Compares by | Hashing |
|---|---|---|
| `Id` with `Id` | the id it is | hashes by the id; keys a Rust-side map |
| `Symbol` with `Symbol` | the id it boxes | keys no map itself |
| `Symbol` with `Id` | the id | — |

Interning is canonical while a symbol lives, so two ids of live symbols are
equal exactly when they name the same bytes. All of them are total, dispatch
nothing, and never raise.

##### Symbol Lifetime

How long a symbol lives depends on how it was interned and on the release:

| Symbol | mruby 4.0 | from mruby 4.1 |
|---|---|---|
| interned by the static intern, preallocated by the build, or short enough to pack into its id | until the interpreter closes | until the interpreter closes |
| any other, a dynamic symbol | until the interpreter closes | while Ruby references it; once the interpreter holds its limit of dynamic symbols, the build's `MRB_SYMBOL_MAX`, the next intern of a new name may sweep it |

Ruby references a symbol through a method or variable name, a value it holds,
a frame, or code it can still run. An `Id` or `Symbol` held only by Rust keeps
no symbol alive. Once a symbol is swept, an `Id` of it names nothing: every name
read returns the `RangeError` below, and interning the same name again yields
a different id. No id is ever reused, so a swept id never names another symbol.
The static intern is the form for a name Rust code stores.

##### Value Coercion

Where the interns take Rust bytes, an existing mruby value also coerces into a
typed `Symbol`:

| Value | Result |
|---|---|
| symbol | its own id |
| string | its contents interned; the creating interns' `Err` when too long to be a symbol |
| any other | an `Err`: the `TypeError` mruby raises for a non-symbol, non-string |

The coercion dispatches no user Ruby. It follows the raise/return contract like
the other converting operations.

##### Name Reads

Beyond the id, a symbol and an `Id` each read the name three ways, each copying
the name out into an owned Rust value; the `Id` reads carry `magnus`'s `Id::name`
placement and shape. All are non-dispatching reads returning a `Result`.

| Read | Yields | `Err` when |
|---|---|---|
| name as owned UTF-8 string | the name, escaped to its quoted dump form when it embeds a NUL | the name is not UTF-8: the `ArgumentError` "invalid UTF-8 byte sequence" |
| name as owned bytes | the raw name bytes with their true length, embedded NUL bytes included and unescaped | — |
| dump form | the name's symbol-literal representation, quoted and escaped when the name is not a plain identifier — Ruby's `Symbol#inspect` without the leading colon | — |

Every read also returns the `RangeError` "symbol id out of range" for an id the
interpreter holds no name for: an id breaking the interpreter pairing, or the id
of a swept symbol.

mruby has no storage a short symbol name can be borrowed from stably: a short
name unpacks into a buffer that the next name read overwrites. The typed surface
therefore copies the name out rather than aliasing it.

A symbol's string coercion reifies its name as an mruby String value, the way
Ruby's `Symbol#to_s` does: a distinct, mutable `RString` whose bytes are the
symbol's name — unfrozen, unlike `Symbol#name` — built without dispatching.

#### Ranges

A Range constructs and reads its parts as follows:

| Operation | Result |
|---|---|
| construct from begin value, end value, exclusive-end flag | a Range, mirroring Ruby's `Range.new(begin, end, exclusive)` |
| construct with bounds that cannot be compared | an `Err` — the `ArgumentError` mruby raises for a bad range |
| read begin value, end value, or whether it excludes its end | three non-dispatching reads under `magnus`'s `beg`, `end`, and `excl`: a bound converts through `TryConvert`, its rejection the one `Err`, and the exclusive-end read never fails |

##### Slice Computation

Given a collection length, a Range computes the begin offset and selected
length it covers of a collection that long, mirroring `magnus`'s
`Range::beg_len`. This is the primitive behind slicing a collection by a Range,
the way Ruby's `Array#[range]` resolves a Range index. Both numbers are
non-negative, and bounds resolve as follows:

| Bound | Treatment |
|---|---|
| negative begin or end | counts back from the collection length |
| missing begin or end | stands in for the collection's first or last index |
| end before the begin | selects a length of zero |
| begin or end past the collection length | taken as given |

##### Slice Errors

The computation does not dispatch until it fails. Every failure is an `Err`:

| Case | `Err` carries |
|---|---|
| a present (non-missing) bound neither an integer nor integer-convertible | the `TypeError` mruby's implicit integer coercion raises |
| the begin offset falls before the collection start | a `RangeError` reading `<range> out of range`, the Range rendered through its `to_s`, as mruby's `Array#[]=` words it |

#### Errors and the raise/return contract

A registered method raises its own exception by building one and returning it as an `Err`. The `Err` reaches the method's Ruby caller as an mruby exception like any other `Err`.

| Built from | Message |
|---|---|
| exception-class handle and Rust bytes | the bytes, copied into a fresh string; past the string length limit, mruby's `ArgumentError` instead |
| exception-class handle and an existing mruby `RString` value | the value, carried as-is without a Rust-side copy |
| a given count and the expected minimum and maximum, when validating its own argument count | the canonical `ArgumentError` ("wrong number of arguments (given N, expected …)") mruby itself produces |

Building the exception neither raises nor runs user Ruby. The handle names a class whose instances are exceptions, and the `RString`-valued form is statically a string, so neither has a type to reject.

##### Exception matching

An `Err` reports whether the exception it carries is an instance of a given class or module, walking the ancestry as Ruby's `is_a?` does.

| `Err` carries | Returns |
|---|---|
| an exception | Ruby's `is_a?` against the class or module |
| a parse failure, a panic, or a break object | no — it carries no exception |

Rescuing by class is a `match` on that result, and cleanup is the code after the operation. So the typed surface carries no `begin`/`rescue` or `begin`/`ensure` combinator.

##### Exit status

An `Exception` handle reports whether `exit` raised it and the status `exit` gave it, as mruby's `MRB_EXC_EXIT_P` and `MRB_EXC_EXIT_STATUS` do. mruby 4.0 keeps that status in an instance variable no Ruby name reaches and defines no `SystemExit#status`, so no method call reads it the way `magnus` reads CRuby's. Both reads call nothing the exit gem links and need no cargo feature; in an interpreter without that gem, the exit test holds for no exception.

| Read | Returns |
|---|---|
| exit test | whether the exception carries the flag `exit` sets; `raise SystemExit` and every other raise leave it unset |
| exit status | the status as an `i32`, read as the running release's `MRB_EXC_EXIT_STATUS` reads it: `exit(3)` gives 3, `exit(true)` 0, `exit(false)` 1 |

Reading the exit status returns an `Err` carrying mruby's exception when that macro cannot read the status held as an integer: the status is absent or not integer-convertible (`TypeError`), or a bigint beyond the configured integer width (`RangeError`). On mruby 4.0 only an exception `exit` did not raise holds no status; from mruby 4.1, Ruby can rebind or remove `@status` on any exception.

##### Raw helpers

`beni::sys` carries every raw binding and the conversions between a typed form and its raw one. These are the safe read of a value or interned id out of it, and the `unsafe` conversion back. It also carries two helpers for code working below the typed surface:

| Helper | Behavior |
|---|---|
| `sys::protect` | runs a body inside mruby's protected frame and returns its value |
| `sys::catch_unwind` | returns a panic in its closure as an `Err` carrying the panic's message |

Under `sys::protect`, an exception a raw binding raises is returned as an `Err` carrying it. The raise leaves the frames it crosses without returning through them. Whether their destructors run on the way is not guaranteed. So the code making that raw call keeps its own frames free of anything that could need dropping. A panic in the body aborts the process.

`sys::catch_unwind` is the boundary a Rust closure handed to mruby as a C callback needs.

##### Contract table

Every mutating or dispatching operation across the typed surface follows one raise/return contract:

| Operation kind | `Err` when | Returns |
|---|---|---|
| Mutates a receiver: array append / remove / extend / replace / clear; array indexed write and resize; hash assign / delete / merge / clear; string append and resize; instance-variable assignment and removal; class-variable assignment; constant assignment and removal | the running release's C function rejects it, as for a frozen receiver; an indexed write also when the index is out of range (a negative index past the beginning, or one too large); a string append or resize also when the length overflows, and a resize when it is negative | `Result` |
| Dispatches Ruby: a method call; `==` / `eql?`; a `<=>` comparison; an object `dup`; string coercion; a splat coercion to an array running a non-array's `to_a`; an array join rendering each element via `to_s`; an instance construction running `initialize`; a constant fetch running a `const_missing` hook; a constant assignment running a `const_added` hook; a hash read / assignment / fetch / key test / deletion / merge running a key's `hash` / `eql?`; a hash read running a `default` lookup for an absent key; a range construction comparing its two bounds; a current-fiber read running `Fiber.current`; from mruby 4.1, a global-variable read running a virtual global's getter | the dispatched code raises; a splat coercion also when a `to_a` responder returns a non-array non-`nil` value; a constant fetch also when the name resolves to no constant; a range construction also when its two bounds cannot be compared; a current-fiber read also when `Fiber` names no class, or `Fiber.current` returns anything but a Fiber (`TypeError`) | `Result`; a `<=>` comparison yields nothing when the two values are incomparable |
| Reads a named variable that raises on absence: a class-variable read, walking the ancestry | the name resolves to no class variable | `Result` |
| Converts or computes without dispatching: a `TryConvert` conversion; an instance-variable read, a Range begin / end read, an array element or hash value read or removed, a global-variable read, or the result of a method call, block call, or fiber resume, converted to a requested type; an Integer read out as a Rust integer, a `Fixnum` read into `i64` or `i128` aside; a Float to the Integer it truncates; an arithmetic (add / subtract / multiply) of two numeric values; an exception's exit status | a `TryConvert` mismatch, as its rule names; an Integer read out beyond its Rust target's range (`RangeError`); either arithmetic operand is non-numeric (`TypeError`); an infinite / NaN float converts to integer (`RangeError`); an integer arithmetic exceeds the configured integer width against an archive other than a bigint archive (`RangeError`); an exit status that mruby cannot read as an integer, as its rule names | `Result` |
| Interns a name, creating its symbol: a C-string, byte-slice, String-value, or static-buffer intern; a string interning its own bytes | the name is `UINT16_MAX` bytes or longer (`ArgumentError`); from mruby 4.1, a new dynamic symbol a sweep leaves no room for (`RuntimeError`) | `Result` |
| Reads or renders without dispatching but can still raise: a string's NUL-terminated C-string view; a parse of a string to an integer in a given radix, or to a float; rendering an integer to a string in a given radix; computing a Range's slice of a collection length; reading an object's singleton class; a symbol or `Id` name read, as a UTF-8 string, as bytes, or in dump form | the bytes contain an embedded NUL; the parse radix is invalid; a strict parse's bytes are not a valid integer in the radix; a parsed integer is beyond the configured integer width of an archive without bigint; a strict parse's bytes are not a valid float; the render radix is outside 2 through 36; a Range slice's present bound is neither an integer nor integer-convertible (`TypeError`), or its begin falls before the collection start (`RangeError`, whose message renders the Range through its `to_s`); mruby gives the object no singleton class (`TypeError`); a name read as a UTF-8 string: the name is not UTF-8 (`ArgumentError`); any name read: the interpreter holds no name for the id (`RangeError`) | `Result`; a Range slice returns its begin offset and selected length |
| Builds to a caller's length: a string copy, C-string, capacity, or concatenation; an array or hash capacity; an array from a slice; keys / values; a `TryIntoValue` conversion, and each operation taking one | a length past its limit, or a hash capacity past mruby's table (`ArgumentError`) | `Result` |
| Allocates an instance without dispatching: a class's bare allocation | the class is a singleton class, its default allocator is undefined, or its instances are of an immediate or C-pointer type (`TypeError`) | `Result` |
| Makes a class a data class; registers a `TypedData` type's classes with an interpreter | the class's instances are neither plain objects nor data objects: a singleton class, or a class whose instances have a built-in layout such as an exception, a string, or a number (`TypeError`); registering also when a class path resolves to no class, or to a value that is not a class | `Result` |
| Reads a data object's payload through an `RTypedData` handle; copies a data object through `typed_data::Dup`'s `clone` | the data object holds no payload, or one of another data type (`TypeError`); `clone` also when it is passed an argument (`ArgumentError`), the copy's `initialize_copy` raises, or that `initialize_copy` installs a payload of another data type (`TypeError`) | `Result` |
| Prepares an `InlineStruct` type's class in an interpreter; converts a value to an inline struct of a type; replaces an inline struct's payload | preparing: the class's instances are not plain objects and the class does not belong to the same type (`TypeError`), or the class path resolves to no class or to a value that is not a class; converting: the value is no inline struct of the type (`TypeError`); replacing: the receiver is frozen (`FrozenError`) | `Result` |
| Reads the call's arguments by shape: a scan read or the single-argument read in a method registered for any arity; a named keyword read of a keyword hash; a block read | the call does not fit the read's shape: too few or too many positionals; an argument or keyword value of the wrong type; a missing required block; a missing required keyword; a keyword no list names when the read collects no rest. A scan read of an array-handle splat and an optional block alone fits every call | `Result` |
| Compiles and runs Ruby source, under a caller's compiler context or one borrowed for the load | the source does not parse; the context's filename is too long to be a symbol; from mruby 4.1, a name the program carries finds no dynamic symbol slot; a codegen step fails; the program raises while it runs | `Result`; a parse failure carries a parse message, every other failure carries the exception |
| Switches fibers: a fiber creation, resume, or alive test; a registered method's returned fiber yield | creation: the `Proc` is backed by a C function; resume: the fiber has finished, is the running fiber or one already resumed, was transferred to, or was never initialized, or its block raises; alive test: the fiber was never initialized; fiber yield: the method runs outside a resumed fiber, or a call from C or Rust code into Ruby stands between the fiber's block and the method | `Result`; a fiber yield's `Err` raised to the method's Ruby caller |
| Reads or examines without dispatching: an array's borrowed slice; size; emptiness; container duplication; substring read by character range; substring search by byte index; byte comparison; a range's exclusive-end read; instance-variable, class-variable, and constant presence; `respond_to?`; `equal?`; `is_a?`; `instance_of?`; class; type downcast; `nil` test; an exception's exit test; a typed registration test | never | a bare value, or the absent value when the substring range falls outside the read |

##### Warnings and bugs

Two calls report to the process's standard error rather than to a caller:

| Call | Behavior |
|---|---|
| warn, on the `Mrb` handle | writes `warning: `, the message's bytes whole, and a newline, mirroring mruby's `mrb_warn`; a message longer than the longest string the interpreter holds writes nothing and returns the `Err` carrying mruby's `ArgumentError`; an archive built without standard I/O writes nothing and returns `Ok` for every message |
| bug, in `beni::error` | writes `bug: `, the message, and a newline, then ends the process with a failure status, mirroring `magnus`'s `error::bug`; it never returns; a message holding a NUL is written as `panic`; an archive built without standard I/O writes nothing and still ends the process |

warn writes on every call: mruby keeps no verbose switch, where `magnus`'s `Ruby::warning` writes only when Ruby runs verbose.

#### Containers

A container operation takes each key or value through `TryIntoValue`, whose
`Err` is returned before the operation acts. It reads each element or value out
through `TryConvert` into the type its caller names, mirroring `magnus`'s
signatures. The typed array carries Ruby `Array`'s surface:

| Operation | Behavior |
|---|---|
| construct | empty, with a preallocated capacity, from a slice of values, or as a pair of two given values; an `Err` past the array length limit |
| append | add a value to the end |
| indexed read | the element, or `nil` when the index is out of range |
| borrowed slice | the elements in place, mirroring `magnus`'s `unsafe` `RArray::as_slice`; the view holds until a call that could change or move them |
| iterate | visit the elements from first to last |
| indexed write | Ruby's `ary[i] = v`, growing with `nil` to reach past the end |
| resize | set the length: grow with `nil` to a longer length, truncate to a shorter one |
| remove | take a value from either end |
| extend | append another array's elements |
| replace | mutate the receiver in place to hold a copy of another array's elements, not a new array |
| splice | replace a subsequence in place |
| join | render the elements into one string, an `IntoRString` separator between each two elements |
| clear | empty it |
| duplicate | copy it |
| convert to a Rust sequence | each element through `TryConvert` |

##### Array iteration

The iteration reads each element as the indexed read does — the element, or `nil`. It dispatches no Ruby `#each` and runs over a length fixed when it begins. It reads the array itself, not a copy:

| Position during the iteration | Read |
|---|---|
| an element appended past that length | not visited |
| a position the array no longer reaches | `nil` |
| a position whose element changed | its current value |

Capturing the elements as they stand requires duplicating the array first. The iteration dispatches no Ruby and returns no `Err`.

##### Array splice

Splice is Ruby's `ary[head, len] = rpl`: it removes the `len` elements starting at `head` and puts the replacement in their place. It is the primitive behind indexed assignment, insertion, and deletion.

| Case | Behavior |
|---|---|
| `head` past the end | grows the array with `nil` to reach it |
| negative `head` | counts from the tail |
| replacement | any `TryIntoValue` value; a conversion `Err` leaves the array unchanged |
| array replacement | splices in its elements |
| any other replacement value | inserted as the single element it is |
| absent replacement | deletes without inserting |
| `len` overshoots the tail | the available run is truncated |
| receiver frozen | `Err` |
| `head` reaches past the beginning | `Err` |
| `head` and `len` together overshoot the maximum array size | `Err` |

##### Join and conversion

Join renders the elements into one string, separated by a given separator. Each element's `to_s` runs, and a raise inside it is returned as an `Err`. An absent separator concatenates the renderings with nothing between them.

Conversion to a Rust sequence converts each element through `TryConvert`, mirroring `magnus`'s `RArray::to_vec` and `to_array`:

| Target | Condition | `Err` returned |
|---|---|---|
| a Rust vector of an owned type | any length | the first element's `Err` |
| a fixed-length Rust array | the array holds exactly that many elements | the first element's `Err` |
| a fixed-length Rust array | any other length | `TypeError` "expected Array of length *N*" |

##### Hash operations

A typed hash constructs empty, or empty with a preallocated capacity. The capacity reserves room for the assignments that follow; it is a hint, not content, and the hash starts empty. A capacity past what mruby's hash table holds returns an `Err` carrying `ArgumentError`. Beyond construction it carries Ruby `Hash`'s surface:

| Operation | Behavior |
|---|---|
| assign (`aset`) | set a key's value |
| read (`aref`) | the value, or the hash's default when the key is absent; `Err` when a key's `hash` / `eql?` or the absent-key `default` lookup raises |
| read with a default (`lookup2`) | the value, or a supplied default when the key is absent, without running the hash's own default |
| key test | whether a key is present |
| delete | remove a key, returning its former value |
| merge | fold another hash into this one |
| clear | empty it |
| duplicate | copy it |
| keys / values | read as typed arrays; an `Err` past the array length limit |
| size / emptiness | the entry count, and whether it holds no entries |
| convert to a Rust map | each key and value through `TryConvert` into owned types, as a Rust hash map or ordered map, converting each pair as the iteration visits it; returns the first `Err`, and a conversion's panic as iterate returns a closure's; before mruby 4.1, an `Err` past half the array length limit in pairs |
| iterate | visit each key-value pair in insertion order |

Assign, read, and read with a default carry `magnus`'s `RHash` names: a key or value given converts through `TryIntoValue`, and a value read converts through `TryConvert`, its rejection an `Err`. The Rust map conversion mirrors `magnus`'s `RHash::to_hash_map` and `to_btree_map`.

##### Hash iteration

Iterate mirrors `magnus`'s `RHash::foreach` without its delete signal, which `mrb_hash_foreach` has no path for. It hands each key-value pair, in insertion order, to a closure, each converted through `TryConvert` into the types the closure takes. The closure returns whether to continue or stop, or an `Err`, and iterate returns a `Result`. The iteration dispatches no Ruby of its own. A pair handed to the closure stays reachable as every value handed to Rust does. A visit is one pair's conversion and the closure call on it.

| During the iteration | Outcome |
|---|---|
| the hash holds more pairs than half the array length limit | an `Err` carrying `ArgumentError`, before any visit |
| the closure stops | the iteration ends before the remaining pairs |
| a pair fails its conversion, or the closure returns an `Err` | the iteration ends before the remaining pairs; iterate returns that `Err` |
| a visit changes the hash's pairs and the running release rejects it | the iteration ends before the remaining pairs; iterate returns an `Err` carrying the error mruby raises for it, unless the closure returned an `Err` or panicked on that visit, which iterate returns instead |
| a visit changes the hash's pairs and the iteration continues | which pairs it still visits is unspecified; each pair it hands over is one the hash held during the iteration |
| the closure or a conversion panics | the iteration ends before the remaining pairs; iterate returns an `Err` carrying the panic's message, and the panic never crosses into mruby's frames |

#### Value operations

Each operation is reached through the handle its receiver must be, as `magnus` places it on `ReprValue`, `Object`, or `Module`:

| Receiver | Operations |
|---|---|
| any handle | every operation the next two rows do not name |
| object that can have instance variables | instance variable, singleton class |
| class or module handle | class variable, constant |

##### Identity and type

These operations test identity, equality, order, and type:

| Operation | Semantics |
|---|---|
| `equal?` | object identity — the same object or not, as the running mruby release decides its own `equal?`; a total predicate. A Float the value word carries itself is the same object as one holding the same bits, except without boxing before mruby 4.1, which compares by value: there a NaN is not itself and `0.0` is `-0.0` |
| `object_id` | mruby's integer identifier: one object always returns the same id, while distinct values may share one, a Float's id deriving from its value; dispatches nothing, never raises; total |
| `==` / `eql?` | Ruby value and hash-key equality; a value `equal?` to the other is equal to it without running any method, mirroring `magnus`; any other pair may run a user-defined `==` or `eql?` |
| comparison | three-way order by Ruby's `<=>`: less, equal, or greater |
| `is_a?` | an instance of a given class or module, walking the ancestry as Ruby's `is_a?` does |
| `instance_of?` | a direct instance of a given class or module |
| class | the class the value belongs to |
| `respond_to?` | whether the value responds to a named method; a total predicate |
| typed registration test | whether calling a named method on the value runs a given typed registration, by the rules below; a total predicate |

A comparison yields nothing when `mrb_cmp` finds the two values incomparable. It may run a user-defined `<=>`, and a raise inside it is returned as an `Err`. It is distinct from equality: it ranks rather than tests sameness, so the two may disagree on the same pair.

For `instance_of?`, only the class the value belongs to matches, so neither a superclass nor a module ever does.

The typed registration test follows the lookup a call makes, as `mrb_func_basic_p` does:

| The name resolves to | Result |
|---|---|
| the given registration, defined on the value's class or inherited | `true` |
| any other definition: an override in a subclass, a singleton method, an included or prepended module, or a reopened class | `false` |
| nothing, or a name undefined on the way | `false` |

The test takes a registration held in a Rust `static`, the one the method was registered from. Each `method!` or `function!` expansion is a registration of its own, and whether two expansions over one Rust function test as the same is unspecified. A `true` means the call runs the registration's code: Rust may give two functions of identical code one address.

##### Dispatch and rendering

These operations call, render, copy, or freeze a value:

| Operation | Semantics |
|---|---|
| dispatch | call a Ruby method by name with an argument list, returning its result through `TryConvert` into the requested type |
| inspect | the value's debug string, Ruby's `inspect`; runs a user-defined `inspect` |
| default render | the default `to_s` form as a new string, running no user Ruby; an `Err` carrying `ArgumentError` past the string length limit |
| `dup` | copy the object, running its `initialize_copy`; may raise |
| string coercion | the value as a string, by the rules below; may raise |
| freeze | freeze the value in place |
| frozen check | `Err` when the value is frozen, `Ok` otherwise; runs no user Ruby |

Dispatch can also pass an explicit block — a typed `Proc` the method yields to — alongside the argument list. The plain dispatch is the no-block call; a caller wanting no block uses it rather than passing a nil block.

A raise inside `inspect` yields the default render instead, as `magnus`'s `inspect` falls back to it, and the class name where the default render is past the string length limit; a render returned as a Rust string replaces each byte sequence that is not UTF-8 with U+FFFD. Default render gives `#<ClassName>` for an immediate and `#<ClassName:0x...>` for a heap object. It builds from the class name without dispatching the value's own `to_s`.

A `dup` copy is unfrozen and carries no singleton class; an immediate returns itself. The frozen check is a precondition guard, and an immediate counts as frozen.

###### String coercion

String coercion dispatches `to_s` only for a value outside the first four rows:

| Value | Renders as |
|---|---|
| String | itself |
| Symbol | its name, as a new unfrozen string |
| Integer | its decimal digits |
| class or module | the built-in `Module#to_s` form |
| any other | its `to_s`; default render for a non-string result |

The built-in `Module#to_s` form runs `inspect` on the class or module a singleton class is attached to. A value without `to_s` raises `TypeError`. Any raise is the coercion's `Err`.

##### Arithmetic

Arithmetic adds, subtracts, or multiplies two numeric values into a new numeric value — Ruby's `+` / `-` / `*` on `Integer` and `Float`. It stays in mruby's value domain and runs no user Ruby.

| Operands | Result |
|---|---|
| both integers, result fits the configured integer width | an `Integer` of the fixed-width tag |
| both integers, result beyond the configured integer width, against a bigint archive | an `Integer` of the arbitrary-width tag |
| either operand a float | a `Float` |
| either operand of a Ruby subclass of `Numeric` | `Err` carrying a `TypeError` |
| integer arithmetic exceeds the configured integer width, against any other archive | `Err` carrying a `RangeError` |

##### Splat coercion

Splat coercion spreads the value to a new typed `RArray`, Ruby's `*` coercion:

| Value | Result |
|---|---|
| an array | a copy of itself |
| a non-array whose `to_a` returns an array | that array |
| a non-array whose `to_a` returns `nil` | the value wrapped in a one-element array |
| a value that does not respond to `to_a` | the value wrapped in a one-element array |
| a non-array whose `to_a` raises or returns a non-array non-`nil` value | `Err` |

The tag-coercion to an `RArray` handle dispatches nothing and takes only an already-array-tagged value. Splat coercion instead runs `to_a` and always yields an array.

##### Singleton class

The singleton class operation reads the receiver's own singleton class, Ruby's `singleton_class`:

| Property | Behavior |
|---|---|
| holds | methods defined on that one object — the per-instance eigenclass |
| differs from | the regular class the receiver shares with its peers |
| creation | on first read; stable across re-reads of the same object |
| failure | `Err` carrying a `TypeError` only where mruby gives the object no singleton class |

It runs no user Ruby.

##### Instance variables

A receiver's instance variables support these operations:

| Operation | Behavior | `Err` when |
|---|---|---|
| read | through `TryConvert` into a requested type; `nil` when unset | the name is rejected, or the value fails to convert |
| assign | any `TryIntoValue` value, in place | the receiver is frozen, or the value fails to convert |
| presence test | whether it is set | never raises |
| remove | the former value through `TryConvert`; `None` when absent, unlike a removed `nil` | the receiver is frozen, or the former value fails to convert |
| iterate | every set instance variable whose name the receiver allows | see below |

The iteration hands each set variable's name as a typed symbol, and its value, to a closure that signals whether to continue or stop. Stopping ends the iteration before the remaining variables. It visits the variables and the values they held when the iteration began. A closure that assigns, removes, or adds the receiver's instance variables changes the receiver but never the visited set. The iteration dispatches no Ruby and returns no `Err`; for a receiver with no instance variables, it visits nothing. A closure panic ends the iteration before the remaining variables and resumes on the Rust side, never crossing into mruby's frames.

##### Class variables and constants

A class or module handle's named class variables and constants support these operations:

| Operation | Behavior | `Err` when |
|---|---|---|
| class-variable read | through `TryConvert` into a requested type, walking the ancestry | the name resolves to no class variable, or the value does not convert |
| class-variable assign | any `TryIntoValue` value, in place | the receiver is frozen, or the value fails to convert |
| class-variable presence | walking the ancestry | never; a total predicate |
| constant fetch | through `TryConvert` into a requested type | the name resolves to no constant, its `const_missing` hook raises, or the value does not convert |
| constant assign | any `TryIntoValue` value, in place; an unnamed class or module it binds is named by the constant's path when the receiver is `Object` or itself named | the receiver is frozen, its `const_added` hook raises, or the value fails to convert |
| constant presence | walking the ancestry | never; a total predicate |
| direct constant presence | on the receiver alone; true only for the receiver's own constant, never one inherited from an ancestor | never; a total predicate |
| constant removal | discards the former value; an absent constant is a no-op rather than an error | the receiver is frozen |

A top-level constant binds on the live `Mrb` handle as a constant assignment on `Object`, mirroring `magnus`'s `define_global_const`.

##### Global variables

A global variable belongs to the interpreter rather than to any value. So it reads, assigns, removes, and is defined as virtual on the live `Mrb` handle, by a name through `IntoId`. A name without a leading `$` names the global with one:

| Operation | Behavior | `Err` when |
|---|---|---|
| read | converted through `TryConvert`; unset reads as `nil` | the conversion fails; a virtual getter raises |
| remove | removing an unset global is a no-op | never |
| assign | takes the value through `TryIntoValue` | the name is rejected or the conversion fails; a virtual setter raises |
| define virtual, from mruby 4.1 | replaces the name's global, virtual or not, with a getter and a setter | the name is rejected |

The removal never dispatches Ruby, and removes a virtual global's getter and
setter with it.

###### Virtual globals

A virtual global serves every read, Ruby's and the handle's, through its
getter. It passes every assignment to its setter instead of storing the value.
mruby calls both without a payload, so each is a Rust function wrapped for the
registration, as a method body is, and closes over no state.

| The Rust function | Takes | The Ruby code receives |
|---|---|---|
| getter | the interpreter | the value it returns |
| setter | the interpreter and the assigned value through `TryConvert` | the assignment done, the setter's value discarded |

A definition takes both, since mruby calls the setter on every assignment; a
read-only global's setter returns `Err`. Each has the return types of a Rust-defined proc's
body, a `TryIntoValue` value or a `Result` of one, so neither returns a
fiber yield.

Its `Err`, a conversion `Err`, or a panic's exception carrying the panic's
message is raised to the Ruby code reading or assigning the global. The
handle's read or assignment returns the same error.

mruby 4.0 has no virtual globals, so the definition exists from mruby 4.1
only. `magnus` offers no counterpart to CRuby's virtual variables.

#### Classes, modules, and methods

##### Core classes

The live `Mrb` handle returns each core class and module mruby keeps on its state, mirroring `magnus`'s accessors of the same names. Each read is total and runs no Ruby.

| Read | Returns |
|---|---|
| `class_object` / `class_class` / `class_module` / `class_proc` | `Object` / `Class` / `Module` / `Proc` as an `RClass` |
| `class_string` / `class_symbol` / `class_array` / `class_hash` / `class_range` | `String` / `Symbol` / `Array` / `Hash` / `Range` as an `RClass` |
| `class_integer` / `class_float` | `Integer` / `Float` as an `RClass` |
| `class_true_class` / `class_false_class` / `class_nil_class` | `TrueClass` / `FalseClass` / `NilClass` as an `RClass` |
| `module_kernel` | `Kernel` as an `RModule` |

##### Class definition

Class and module definition are methods on the live `Mrb` handle: `define_class(name, superclass)` and `define_module(name)` return typed `RClass` and `RModule` handles. Class definition is top-level on the `Mrb` handle and within a namespace through the `Module` trait. A name the namespace itself already binds (a top-level constant, for top-level definition) resolves as follows.

| Name already bound to | Result |
|---|---|
| an ordinary class (not a singleton class) whose superclass is the one given | that bound class itself, whatever modules are prepended to it; binding untouched |
| anything else, a class with a different superclass included | Rust `Err` carrying a `TypeError` |

##### Anonymous classes

An anonymous class is created from a superclass through the `Class` trait, and an anonymous module on the live `Mrb` handle. Both mirror `magnus`'s anonymous creation. The result is unnamed, reachable only through the returned handle and never registered under a name in any namespace. It gains a name only when a constant assignment later binds it.

| Creation | Outcome |
|---|---|
| anonymous class from a class handle | an `RClass`; Rust `Err` when mruby rejects the superclass: a singleton class, or `Class` itself |
| anonymous class from an exception class | an `ExceptionClass`; always succeeds |
| anonymous module | an `RModule`; always succeeds |

##### Module trait operations

Methods register on those handles through the `Module` trait, and singleton methods on any object that can have instance variables through the `Object` trait, mirroring `magnus::Module` and `magnus::Object`. Both accept Rust closures whose receiver, arguments, and return values are converted through `TryIntoValue` / `TryConvert`. The `Module` trait also performs these operations.

| Operation | Effect |
|---|---|
| alias (`define_alias`) | aliases an existing method |
| include (Ruby's `Module#include`) | mixes another module in after the receiver in the ancestry; the receiver's own methods win |
| prepend (Ruby's `Module#prepend`) | mixes it in ahead of the receiver; the module's methods override the receiver's own |
| undefine (Ruby's `Module#undef_method`) | marks the name as not defined on the handle, even when an ancestor defines it |
| singleton undefine (`Object` trait) | undefines a singleton method |
| remove (Ruby's `Module#remove_method`) | deletes the method's own definition from the handle; the name reverts to any ancestor's method |

A global function registers on the live `Mrb` handle as a module function of `Kernel`, callable bare from any receiver, mirroring `magnus`'s `define_global_function`.

Removal strips the definition rather than masking ancestor lookups, which distinguishes it from undefinition. When mruby rejects a definition, registration, alias, module inclusion or prepend, undefinition, or removal, the operation returns a Rust `Err`. Rejections include a cyclic include or prepend and undefining a name absent from the handle and its ancestors. They also include removing a name not defined directly on the handle.

##### Class trait

The class handles, `RClass` and `ExceptionClass`, carry their class-only operations through the `Class` trait, mirroring `magnus::Class`; a module handle does not. Instance construction and bare allocation return a value through `RClass` and an `Exception` through `ExceptionClass`. Every class handle also yields the general `RClass` on the same class; an `RClass` yields itself.

| Operation | Section |
|---|---|
| anonymous class creation | Anonymous classes |
| instance construction | Instance construction |
| bare allocation | Bare allocation |
| superclass read | Superclass read |
| name read | Qualified path read |
| default allocator undefinition | Allocator undefinition |

##### Names

Every operation that takes a name takes it through `IntoId`, mirroring `magnus`'s: a string, an `Id`, or a `Symbol`.

| Family | Operations taking a name |
|---|---|
| definition | class, module, exception class, method, private method, module function, class method |
| lookup | class/module and built-in exception-class lookups on `Mrb`; class/module lookups within a namespace |
| variables | instance-variable, class-variable, constant, and global-variable operations |
| dispatch | method dispatch, the `respond_to?` test, and the typed registration test on a value |

Every name converts into an `Id`: a string by interning, an already-interned `Id` or `Symbol` as the id it already is. A NUL-terminated C string interns the bytes before its first NUL, and a Rust string interns all of its bytes. A consumer holding an `Id` or a `Symbol` reaches the operation without a redundant intern. The result is identical to passing the equivalent string, since both convert into the same id. A method alias takes the new and the original name this way, each independently.

A string too long to intern names no symbol, and is rejected as too long before its name is checked.

| Operation | Outcome for a too-long name |
|---|---|
| one that can report failure | returns the intern's `Err` as its own, without acting |
| total predicate | `false` |
| total read | `nil` |
| total removal | nothing done |

##### Allowed names

An id type is the kind of variable or constant a name refers to, as CRuby's `id_type` tells them apart.

mruby keeps state its C code reads back unchecked under names no Ruby program can write, such as a class's `__attached__`. So a variable or constant operation takes only a name Ruby could write for its id type. Such state is reachable only through `beni::sys`.

| Id type | Operations | Allows |
|---|---|---|
| instance variable | every instance-variable operation | `@`, then identifier characters; on a data object, any name |
| class variable | every class-variable operation | `@@`, then identifier characters |
| constant | constant operations, class and module definition and lookup, `define_global_const` | an ASCII uppercase letter, then identifier characters |
| global variable | every global-variable operation | every name, `$` prefixed when it lacks one |

An identifier character is an ASCII letter or digit, `_`, or any non-ASCII byte. An instance or class variable needs at least one, and its first is not a digit. A data object allows every name because its hidden instance variables keep what its payload holds. A global variable's name without `$` names the global with one, as CRuby's `rb_gv_get` and `rb_gv_set` do.

##### Rejected names

An instance-variable, class-variable, or constant name its id type does not allow is rejected before the operation acts. The rejection is returned as a Rust `Err` carrying a `NameError` whose `name` is that name. A total predicate returns `false` instead.

| Id type | Rejection message |
|---|---|
| instance variable | `'NAME' is not allowed as an instance variable name` |
| class variable | `'NAME' is not allowed as a class variable name` |
| constant | `wrong constant name NAME` |

`NAME` stands for the rejected name.

##### Variable and constant ids

`IvarId`, `CvarId`, `ConstId`, and `GvarId` are each an `Id` whose name is already allowed for one id type, so that type's operations repeat no check. Any other operation takes one as it takes the `Id`, and each converts into that `Id`.

| Id | Id type |
|---|---|
| `IvarId` | instance variable |
| `CvarId` | class variable |
| `ConstId` | constant |
| `GvarId` | global variable, already `$` prefixed |

##### Exception classes

An exception class has a typed handle of its own, `ExceptionClass`, mirroring `magnus::ExceptionClass`. Building and raising an exception take this handle rather than the general class handle. A built-in exception-class lookup on `Mrb` yields one; it is the typed path to a built-in exception class (`RuntimeError`, `ArgumentError`, `TypeError`) for raising from registered code. It reads the constant under `Object` as mruby's own raises do, never calling `const_missing`, so it runs no Ruby a program defines.

| Built-in lookup finds | Result |
|---|---|
| no constant under the name | Rust `Err` |
| a constant that is not a class | Rust `Err` |
| a class that is not an exception class | Rust `Err` |
| an exception class | `ExceptionClass` handle |

Each exception class mruby's core defines also has an accessor on `Mrb`, named as `magnus`'s `exception_*` accessor for the same class. `Exception` and `StandardError` are classes the interpreter holds itself, so their accessors return the handle and never an `Err`, whatever their constants are later bound to. Every other accessor is the built-in lookup under its class's name and behaves as that lookup does, so a constant rebound to another exception class returns that class.

| Accessor | Class |
|---|---|
| `exception_exception` | `Exception` |
| `exception_standard_error` | `StandardError` |
| `exception_arg_error` | `ArgumentError` |
| `exception_float_domain_error` | `FloatDomainError` |
| `exception_frozen_error` | `FrozenError` |
| `exception_index_error` | `IndexError` |
| `exception_key_error` | `KeyError` |
| `exception_local_jump_error` | `LocalJumpError` |
| `exception_name_error` | `NameError` |
| `exception_no_matching_pattern_error` | `NoMatchingPatternError` |
| `exception_no_mem_error` | `NoMemoryError` |
| `exception_no_method_error` | `NoMethodError` |
| `exception_not_imp_error` | `NotImplementedError` |
| `exception_range_error` | `RangeError` |
| `exception_regexp_error` | `RegexpError` |
| `exception_runtime_error` | `RuntimeError` |
| `exception_script_error` | `ScriptError` |
| `exception_stop_iteration` | `StopIteration` |
| `exception_syntax_error` | `SyntaxError` |
| `exception_sys_stack_error` | `SystemStackError` |
| `exception_type_error` | `TypeError` |
| `exception_zero_div_error` | `ZeroDivisionError` |

An exception beni builds on its own — a conversion's `TypeError`, a missing block's `ArgumentError`, a panic's `RuntimeError`, a parse failure's `SyntaxError` — names its class through the built-in lookup, as mruby's own raises name theirs. Where that class's constant is missing or names no exception class, the `Exception` mruby raises for the lookup stands in its place, so naming the class never raises past beni's own frames.

A consumer's own exception class is defined under a name from an exception-class superclass, yielding the handle directly, mirroring `magnus`'s `define_error`. Definition is top-level on the `Mrb` handle and within a namespace through the `Module` trait, by a name through `IntoId`. A name already bound resolves exactly as class definition resolves it: the bound ordinary class itself when its superclass is the one given, an `Err` otherwise. The handle registers methods and binds constants through the `Module` and `Object` traits, and yields the class handle for any operation that takes one.

##### Defined-name predicate

The class/module lookup family also tests, as a total boolean predicate, whether a class or module is defined under a name given through `IntoId`. It is top-level on the `Mrb` handle and within a namespace through the `Module` trait. Unlike the fetching lookups, the predicate never raises.

| Name in that scope | Returns |
|---|---|
| bound | `true` |
| unbound, a name too long to intern included | `false`, rather than an `Err` |

It is the precondition test a consumer runs before a fetching lookup that would otherwise raise on a missing name.

##### Real class resolution

A class handle resolves to its real class: its singleton-class and include-class links are skipped, yielding the first user-facing class in the chain. A handle that is already a real class returns itself. The resolution walks the class structure and never raises. It is the named normalization a consumer reaches for after obtaining a handle that may not be a real class.

| Handle obtained through | May be |
|---|---|
| the singleton-class read or the class handle's downcast | a singleton class |
| the raw FFI boundary | an include class |
| the value-level "class the value belongs to" | already the real class; needs no separate resolution |

The raw class of a value before that normalization may be a singleton or include class and demands VM-internal reasoning to use. It stays behind `beni::sys`.

##### Superclass read

A class handle reads its superclass, mirroring `magnus`'s `superclass`: the class mruby's `Class#superclass` returns, with the include classes of modules included or prepended along the chain skipped. The read dispatches no Ruby and never raises, so it returns an optional class handle rather than a `Result`: none for `BasicObject`, where every chain ends. The class it returns stays reachable as every value handed to Rust does.

##### Qualified path read

A class or module handle reads its fully-qualified path: the namespace chain leading to it. This is a total non-dispatching read that never raises. A consumer reaches for it to render a handle by its place in the namespace.

| Handle | Path read |
|---|---|
| class nested under modules `A` and `B` | `A::B::C` |
| top-level | the bare name |
| anonymous, with no place in any namespace | nothing |

A class handle also reads its name through the `Class` trait, a total non-dispatching read. The name is the qualified path when the class has one, and a synthesized `#<Class:0x…>` stand-in when the path read returns nothing.

A constant name may hold bytes that are not UTF-8, so the path read, the `Class` name, and a value's class name each replace such a byte sequence with U+FFFD, as `magnus`'s lossy name reads do.

##### Receiver conversion

A typed registration is a method, mirroring `magnus`'s `method!`, or a function, mirroring its `function!`. A function ignores its receiver, for a module function or a singleton method. Every method registration, whatever its arity, hands the registered Rust function its receiver converted through `TryConvert`, mirroring `magnus`'s typed `self`. A function taking the receiver as a `Value` sees it unchanged. One taking a typed handle or a Rust value sees the receiver converted by that type's rule. A call failing more than one check raises the first failure in this order:

1. A fixed-arity registration's positional count.
2. The receiver's conversion.
3. Each argument's conversion.

A receiver that fails the conversion raises its exception to the Ruby caller before the body runs, as a failed argument does.

##### Positional arguments

A typed registration declares its arity, mirroring `magnus`'s. The arity counts
the registered Rust function's parameters after the receiver, or after the
interpreter handle for a function:

| Arity | Parameters | Derived aspec |
|---|---|---|
| `0` through `15` | that many positionals, each through `TryConvert` | the required aspec |
| `-1` | the call's arguments as a slice | the any-arguments aspec |
| `-2` | the call's arguments as a new array | the any-arguments aspec |

A `TryConvert` failure on an argument raises its exception to the Ruby caller
before the body runs. Optional positionals, a splat, keywords, and a block are
read from the frame under `-1` or `-2`.

##### Block arguments

A registered method asks whether it was called with a block through a total
predicate on the `Mrb` handle, mirroring magnus's `Ruby::block_given`. It
reads the current call and never raises. A second read on the handle returns
the block itself as a typed `Proc`, mirroring magnus's `Ruby::block_proc`;
receiving a block needs no `beni::sys`.

| Call | Block-given predicate | Block read |
|---|---|---|
| passes a block | `true` | the block |
| passes none | `false` | an `Err` carrying the `ArgumentError` "no block given" mruby's required-block read raises |

##### Method returns

A registered method's body returns one of a closed set, mirroring `magnus`'s
sealed `ReturnValue`:

| Body returns | The Ruby caller receives |
|---|---|
| a `TryIntoValue` value | the converted value; a conversion `Err` raised |
| a `Result` of a `TryIntoValue` value and an `IntoError` error | the converted `Ok` value; the `Err` through `IntoError`, or a conversion `Err`, raised |
| a fiber yield, or a `Result` of one | the value the fiber's next resume passes, the fiber suspended until then; an `Err` raised |

The set is sealed: a consumer adds no return kind and converts no return
outside the registration, so a fiber yield takes effect only as the method's
return. `IntoError` is open, mirroring `magnus`'s: a consumer's error type
implements it to build its `Error` with the interpreter, and `Error` implements
it as itself.

##### Call frame reads

A registration of arity `-1` receives the call's arguments as a slice, mirroring `magnus`'s `-1`. One of arity `-2` receives a new array of the same values, mirroring its `-2`. The slice is the method's own copy, valid whatever the body re-enters.

| Call passes | Slice holds |
|---|---|
| positionals | each, in order |
| a non-empty keyword hash | the call's own hash, as one trailing value |
| no arguments | nothing |

Handing the slice over leaves the frame unchanged, so a scan read still finds the call's keywords. The body reads any further shape from its frame.

| Read | Returns | Failure |
|---|---|---|
| scan read | the frame projected into typed parts | `Result` |
| single-argument read | the one required argument | `Result` |
| arity check | whether a count lies within a range of counts, mirroring `magnus`'s `Ruby::check_arity` | `Result` |

A call not fitting a read's shape returns an `Err` carrying the exception raised for the mismatch. Mismatches are too few or too many positionals, a wrong argument type, or a missing required block. Nothing raises past the body, which decides how the failure leaves it. The single-argument read's shape is exactly one positional; the keyword hash stands in for it when the call passed keywords and no positional. The arity check reads no frame: a count outside its range is the mismatch, carrying the `ArgumentError` mruby raises for a wrong argument count.

A registered method also reads the name its call reached it by, so one function registered under several names tells them apart. The read is a total read on the `Mrb` handle returning an `Id`, and `magnus` offers no counterpart.

| Running | Name read returns |
|---|---|
| a registered method called by the name it was registered under | that name |
| a registered method called through an alias of it | the alias |
| no method: top-level code, or Rust code outside any method call | nothing |
| anything else, such as a Rust-bodied `Proc` | the name mruby records for the running call, or nothing |

##### Scan read

The scan read mirrors `magnus`'s `scan_args`, reading the frame where magnus reads an argument slice. It composes its shape from six parts, handed back separately so a body reads any argument shape mruby accepts in one read. Each part is declared by the type it hands back, and is absent when declared as `()`.

| Part | Binds |
|---|---|
| required positionals | each through `TryConvert` |
| optional positionals | `Some` of the converted value when supplied, `None` when omitted |
| splat | the remaining positionals: an array handle, or values each through `TryConvert` into an owned type |
| trailing required positionals | after the splat, each through `TryConvert` |
| keyword hash | the call's keyword arguments, always as a hash |
| block | a required block (absent: `ArgumentError`) or an optional one (absent: `None`) |

An array-handle splat stays valid for the whole call, whatever the body re-enters. A scan read without a block part ignores a block the call passes. A scan read whose only parts are an array-handle splat and an optional block fits every call and always returns `Ok`.

##### Scan read keywords

The keyword hash holds the call's keyword arguments apart from the positionals. Keywords land as follows.

| Case | Outcome |
|---|---|
| call passed no keywords | the keyword hash is empty, not absent |
| explicit positional hash the caller wrote | never captured; stays among the positionals |
| non-empty keyword hash, scan read without a keyword part | read as its last positional |

Every later read in the same call sees that last positional there.

##### Keyword read

The named keyword read mirrors `magnus`'s `get_kwargs`. It takes a keyword hash and two lists of names through `IntoId`: the required keywords and the optional ones. It hands back the required values, the optional values, and a rest, each part declared by its type as the scan read's are. Each value converts through `TryConvert`, and the given hash is left unchanged.

| Case | Outcome |
|---|---|
| optional keyword the hash lacks | binds `None` |
| required keyword the hash lacks | `ArgumentError` |
| keyword neither list names, rest declared | held in the rest, a new hash |
| keyword neither list names, rest absent | `ArgumentError` |
| name list length differs from its part's declared count | programming error; the read panics |

##### Instance construction

Constructing an instance of a class handle does what Ruby's built-in `Class#new` does. It allocates as the bare allocation does, then runs `initialize` with an argument list. A class's own `new`, Ruby-defined or not, is never called. An exception `initialize` or the allocation raises is returned as a Rust `Err`. This mirrors `magnus`'s `Class::new_instance`.

A module function registers on a module handle in one call and becomes two methods, the way `Math.sqrt` is callable both ways.

| Becomes | Reached as |
|---|---|
| a private instance method | a bare helper inside a class that mixes the module in |
| a singleton method on the module object | `Math.sqrt` |

Class methods need no separate form: a singleton method defined on a class is its class method, mirroring magnus.

##### Bare allocation

A class handle allocates an instance without running `initialize`, mirroring `magnus`'s `Class::obj_alloc`. The allocation dispatches no Ruby: a class's own `allocate` or `new`, Ruby-defined or not, is never called. The instance is the one mruby's built-in `allocate` makes. A class mruby does not allocate for is rejected with a Rust `Err` carrying mruby's `TypeError`, checked in this order.

| Class | Result |
|---|---|
| a singleton class | "can't create instance of singleton class" |
| its default allocator undefined (Allocator undefinition) | "allocator undefined for *class*" |
| instances of an immediate or C-pointer type, as for `NilClass`, `TrueClass`, `FalseClass`, and `Symbol` | "can't create instance of *class*" |
| any other class | the instance |

##### Typed data contract

A Rust-owned value backs an mruby object through the data-object mechanism (`CDATA`), in `magnus`'s typed-data shape. A Rust type opts in by implementing the `unsafe` `TypedData` trait.

| Trait item | Meaning |
|---|---|
| data type | a `'static` descriptor carrying the name mruby diagnostics show; its release hook drops the payload |
| class | the class its values wrap as, optionally per value: that class or a subclass |
| `register_classes` | makes the class the implementation's own `class` returns a data class in one interpreter |

The implementer upholds the trait's contract: every class it names is a data class, as below, before a value wraps into it. The macros below replace `register_classes` with one registering every class they name. A data type belongs to one Rust type, so a data object of `T`'s data type holds a `T`.

##### Data classes

A class is made a data class, whose instances are data objects holding Rust data. A class defined from a data class is a data class too. Making one is fallible.

| Class | Made a data class |
|---|---|
| instances are plain objects or data objects | accepted |
| a singleton class, whose one instance is the object it belongs to | `Err` carrying a `TypeError` |
| instances have a built-in layout of their own | `Err` carrying a `TypeError` |

Built-in layouts are an exception, a string, an array, a hash, a range, a proc, a number, and a class or module, subclasses included. A rejected class stays as it was, so every instance keeps the layout mruby's own methods read.

##### Allocator undefinition

A class's default allocator is undefined in one call, mirroring `magnus`'s `undef_default_alloc_func`. The effect covers the class and any class later defined from it. A singleton class, which Ruby never allocates through, is left unchanged.

| Afterwards | Result |
|---|---|
| Ruby's `new` and `allocate`, and the bare allocation | mruby's `TypeError` "allocator undefined for *class*" |
| a wrap into it | still allocates |
| `dup` / `clone` of one of its data objects | still allocates |

##### Typed data wrapping

A `TypedData` value wraps as a new instance of the class its type names for it, or of a given class. A given class is the type's class or a subclass of it, which a debug build asserts. The result is an untyped `RTypedData` handle or a typed `Obj<T>` handle, mirroring `magnus`'s `wrap` / `wrap_as` and `obj_wrap` / `obj_wrap_as`.

| Event | Behavior |
|---|---|
| wrap, type keeping its contract | does not fail |
| wrap into a class that cannot carry data | contract broken: reclaims the payload and panics rather than raising across the boundary |
| data object collected | the collector frees the payload, on whichever thread reaches the interpreter |

The mruby garbage collector owns a wrapped payload and frees it on whichever thread reaches the interpreter, so a type is `TypedData` only if it can cross threads. The collector never traces into a payload. A value a payload keeps past the frame that stored it stays valid only through a GC validity rule exemption. The exemptions are a hidden instance variable of its data object, or a root.

##### Freeing a payload

A payload's `Drop` may use the interpreter freeing it. That interpreter collects nothing until the `Drop` ends, then collects as it did before. The release hook has no caller to report to, so whatever the `Drop` ends in stays inside it.

| `Drop` | Outcome |
|---|---|
| asks for a collection, or allocates | no collection starts |
| panics, or raises an exception nothing inside it rescues | the panic or exception is discarded, and the collection goes on |
| rescues or discards an exception while the interpreter is raising another | the other exception is raised as it would have been |

##### Payload access

A wrapped payload reads back as `&T` through three paths.

| Path | Returns |
|---|---|
| the `TryConvert` rule for `&T` (a method's receiver or argument) | `&T` |
| an `RTypedData` handle's read | that rule's `Result` |
| an `Obj<T>` handle | dereferences to the payload it was converted or wrapped with |

The handle paths also return the payload as a raw `*mut T`, mirroring `magnus`'s `as_ptr`: the `RTypedData` handle with its read's `Result`, the `Obj<T>` handle always. Taking the pointer is safe; dereferencing it is `unsafe`, the caller keeping the data object reachable and the payload free of aliased writes.

A payload is installed only into a data object holding none, and nothing on the typed surface replaces or removes one once a data object holds it. A reference therefore stays valid for as long as its data object stays reachable.

##### Payload installation

mruby gives a class whose instances are data objects no allocator of its own: its `new` and `allocate` while its default allocator stands, and mruby's `dup` and `clone` of one of its data objects, make a data object holding no payload. A payload is installed into such a data object through its `RTypedData` handle, so a Ruby-side `initialize` or `initialize_copy` gives the data object its payload. `magnus` has no counterpart, CRuby's allocator filling a payload as it allocates.

| Data object | Install |
|---|---|
| holds no payload, frozen or not | installs the payload; the data object converts as `T` from then on |
| already holds a payload | rejected: the offered payload handed back, the held one unchanged |

The data object's class is `T`'s class or a subclass of it, which a debug build asserts. An install into a data object of another class completes, and the data object converts as `T`.

##### Data object copies

mruby's `dup` and `clone` of a data object copy the object without its payload, leaving a data object that holds none and converts to no `T`. A type that is `TypedData` and `Clone` copies its payload through `typed_data::Dup`, mirroring `magnus`'s.

| Method | Behavior |
|---|---|
| `dup` | returns a clone of the receiver's payload |
| `clone` | copies the receiver as mruby's `clone` does; returns the copy as `Obj<T>` |

A method returning `dup`'s result wraps it as a new instance. `clone` installs a clone of the payload into the copy, unless the copy's `initialize_copy` installed one of its own, which the copy keeps. It keeps the receiver's singleton class and frozen state and runs its `initialize_copy`. It takes no arguments, as mruby's own does not: an argument is rejected with the `ArgumentError` mruby raises for a wrong argument count. A raising `initialize_copy` is returned as an `Err`.

##### Data object comparisons

Four helper traits, mirroring `magnus`'s, give a `TypedData` type a Ruby method from a Rust trait it implements. Each registers as the method it defines:

| Helper | From | Method returns |
|---|---|---|
| `typed_data::Hash` | `Hash` | the payload's hash code, an `i32` |
| `typed_data::IsEql` | `Eq` | whether the argument is a `T` equal to the payload; `false` for any other value |
| `typed_data::Cmp` | `PartialOrd` | `-1`, `0`, or `1`; `nil` for a non-`T` or unordered argument |
| `typed_data::Inspect` | `Debug` | the payload's `Debug` rendering |

Both numbers are `i32`: mruby folds a hash code to 32 bits, and an `i64` converts only in a 64-bit integer build.

##### Typed data macros

`#[beni::wrap(class = "…")]` on a struct or enum implements `TypedData` for it, as does `#[derive(beni::TypedData)]` with a `#[beni(class = "…")]` attribute. They mirror `magnus`'s `wrap` and `TypedData` derive and generate the same implementation. The derive takes no companion derive, `beni` carrying no `DataTypeFunctions`.

| Attribute | On | Meaning |
|---|---|---|
| `class` (required) | the type | the constant path its values wrap as |
| `name` | the type | the data type's name; defaults to the `class` path |
| `free_immediately` | the type | a bare word: the type's data type is declared `free_immediately` |
| `class` | an enum variant | that variant wraps as this class: the type's class or a subclass |

Every other enum variant wraps as the type's class. `class` and `name` are strings holding no NUL byte. Every other attribute is a compile error, `magnus`'s `mark`, `size`, `compact`, `wb_protected`, `frozen_shareable`, `unsafe_generics`, and `opaque_attr_reader` included. A type with generic parameters or lifetimes is a compile error too.

##### Class path resolution

A `class` path's segments are fetched one after another, so `"Outer::Inner"` names a nested class.

| Segment | Fetched as |
|---|---|
| the first | a constant of `Object` |
| each later one | a constant of the segment before it |
| one nothing is bound under | a `const_missing` hook stands in |

A segment is fetched as the typed surface fetches any constant. No `const_get` method takes part, so a program defining one changes nothing a path resolves to.

##### Class registration

`TypedData::register_classes` registers every class a generated implementation names, the type's own and each enum variant's, with the interpreter at hand. This is how the macros uphold the `TypedData` contract. For each class it does the following:

1. Resolve the path.
2. Make the class a data class.
3. Undefine the class's default allocator.
4. Register the class with the interpreter, for the type's own `class` or for that enum variant.

It returns an `Err` when a path resolves to no class, resolves to a value that is not a class, or names a class that cannot be a data class. Registering a type again resolves each path again and replaces the class registered for it. The embedder calls `register_classes` for each type in each interpreter while installing its gems, before any Ruby program runs, so every path resolves against the classes the embedder defined.

mruby hands a class its superclass's instance layout and allocator state when the class is defined.

| Class defined from the type's class | Carries |
|---|---|
| before `register_classes` registers that class | neither; wrapping into it breaks the contract as any class that is no data class does |
| by a Ruby program | both, since registering while gems install precedes every class a Ruby program defines |

##### Registered classes

A registered class is held as a lazy value, so it is kept inside the interpreter it is registered with and stays reachable for as long as that interpreter lives. It is named as no Ruby global variable, so no Ruby program reads or writes it. No class crosses from one interpreter to another, and a type registers with each interpreter on its own.

| Reader | Returns |
|---|---|
| a generated `TypedData::class` | the class registered for the type |
| a generated enum variant's class | the class registered for that variant |
| either, before its class is registered | panics, naming the `register_classes` call that registers it |

Wrapping resolves no constant and dispatches no Ruby method, so what a Ruby program binds over a path changes no class a value wraps into.

##### Inline struct contract

A Rust value also backs an mruby object as an inline struct (`ISTRUCT`), mruby's layout for plain data stored inside the object itself. A Rust type opts in by implementing the `unsafe` `InlineStruct` trait, which requires `bytemuck::Pod` and `Send`. The type names the class its values wrap as and the name diagnostics show for it. `InlineStruct::register_classes` registers that class with one interpreter.

| Constraint | Consequence |
|---|---|
| size exceeds three pointer widths | does not compile as an `InlineStruct` |
| alignment exceeds a pointer's | does not compile as an `InlineStruct` |
| `Pod` admits no `Value` or typed handle | holds no value; the collector never traces its payload; no instance variables |

##### Inline struct classes

`register_classes` resolves the class path as the `TypedData` macros resolve theirs, makes the class's instances inline structs, and undefines its default allocator. It registers the class with the interpreter as the type's class, replacing the class an earlier `register_classes` of the type registered, and records which type the class belongs to. A class belongs to an `InlineStruct` type when the nearest class in its ancestry with a recorded type, the class itself or a superclass, is recorded for that type.

A generated `InlineStruct::class` returns the type's registered class, and panics naming `register_classes` when none is registered.

| Class | Outcome |
|---|---|
| instances are plain objects | accepted |
| belongs to the same type | accepted |
| any other, an inline-struct class mruby or a C gem defined included | rejected with a `TypeError`; stays as it was |
| path resolves to no class, or to a non-class value | `Err` |

##### Inline struct handle

An inline struct converts back only to the type its class belongs to. A value converts to `T` when it is an inline struct whose class belongs to `T`. Any other value is rejected with the `TypeError` "wrong argument type *value* (expected *T name*)", *value* named as mruby's own type check names it.

`Inline<T>` is the typed handle over an inline struct of `T`, mirroring `Obj<T>`. Nothing hands out a reference into the payload.

| Item | Behavior |
|---|---|
| `Inline::new` | wraps a value as a new instance of the type's class |
| `get` | returns a copy of the payload |
| `set` | replaces the whole payload |
| `set` on a frozen receiver | returns mruby's `FrozenError`; payload unchanged |

Wrapping into a class whose instances are not inline structs breaks the trait's contract, and the wrap panics rather than raising across the boundary. Wrapping into an inline-struct class of another type breaks it too: the wrap completes, and the value converts as that type, its payload read as plain bytes. mruby's `dup` and `clone` of an inline struct copy its payload, so a copy converts as the original does. Ruby's `new` and `allocate` raise as for any class whose allocator is undefined, so a type defines the constructor its Ruby callers use.

##### Inline struct macros

`#[derive(beni::InlineStruct)]` with a `#[beni(class = "…")]` attribute, and `#[beni::wrap(class = "…", inline)]`, implement `InlineStruct` for a struct. They take `class` and `name` as the `TypedData` macros take them. A type they implement it for also converts by value.

| Conversion | Behavior |
|---|---|
| `TryConvert` | returns a copy of the payload |
| `IntoValue` | wraps the value as `Inline::new` does |

They reject at compile time an enum, a union, a type with generic parameters or lifetimes, and every attribute but `class`, `name`, and `inline`. `inline` is accepted by `wrap` alone.

#### Garbage collection

Arenas and roots govern which values stay reachable. Collection timing governs when the collector reclaims the unreachable rest.

| Concern | Typed surface |
|---|---|
| Arena scope | `Mrb::arena_scope` |
| Root | `Mrb::gc_register_mark_object`, `BoxValue` |
| Lazy value | `Lazy`, `Mrb::get_inner` |
| Collection timing | `Mrb::gc_start`, `Mrb::incremental_gc`, `Mrb::gc_step`, `Mrb::gc_scheduler_driven`, `Mrb::is_gc_scheduler_pending` |
| Emergency collection | `EmergencyGcAllocator`, `Mrb::with_emergency_gc` |
| Heap region | `Mrb::gc_add_region` |

##### Arena scopes

`Mrb::arena_scope` bounds GC arena growth across a region of Rust code. Values handed to Rust inside the scope stay reachable until the scope ends. The scope's end releases the arena protection taken inside it. Scopes end in any order. A scope ending after one opened before it finds its region already released, so its end releases nothing more. Only what `escape` carries is then protected again.

| Scope ends by | Survivor |
|---|---|
| `escape` | what it carries, re-protected |
| dropping the scope | none |

`escape` returns what it is given.

| Given | Carries |
|---|---|
| a value | that value |
| an `Error` | the exception inside it, or nothing where it holds none |
| `()` | nothing |
| a `Result` over any of the above | what the variant it holds carries |

An `Err` that `?` returns out of an open scope drops that scope, so its exception is not a survivor. A caller that passes the error on hands it to `escape` first.

Arena protection reaches only as far as the C frame that opened the scope. A value a Rust caller holds past that frame needs a root.

##### Handed-out values

Every value the typed surface hands to a Rust caller stays reachable from the moment it is handed over. It stays reachable until the innermost arena scope then open ends. It stays reachable at most until the C frame it was handed over in returns to mruby. This holds even after the object that held it lets it go.

| Value handed out | Origin |
|---|---|
| created | by the typed surface |
| read out | of an array, a hash, a variable, or a frame's local variables |
| argument | of a method |
| exception | however it was produced |

A caller therefore renders an exception's message and backtrace without rooting it first. A value held past that point needs a root.

##### Roots

A **root** keeps a value reachable independently of the arena and of any Ruby reference to it. The two rooting shapes differ in whether the root is ever released.

| Shape | Returns | Root released |
|---|---|---|
| `Mrb::gc_register_mark_object` | nothing, or an `Err` where the running release's registry rejects the root | never |
| `BoxValue::new` | a `BoxValue` guard | when that guard drops |

`Mrb::gc_register_mark_object` roots a value for the interpreter's remaining lifetime, so the value is never reclaimed. It is the shape for a value an embedder holds as long as the VM itself, such as a cached class handle. Rooting an immediate value is a no-op, immediates being values the collector never reclaims.

##### Releasable roots

`BoxValue` is the shape for a value held across a round trip out of the VM and released afterwards, mirroring `magnus`'s `BoxValue`. The guard dereferences to the value it roots and never replaces it.

| Event | Effect |
|---|---|
| drop one `BoxValue` | releases that root alone |
| last root over the value released | value no longer rooted |

Each guard owns one root, so roots over the same value are independent and no drop affects another, a never-released root included. The value stays rooted while any root over it lives. Reachability from the arena or from Ruby is a separate matter, and neither depends on a root. Taking a root returns the guard without a `Result`, however many guards are held at once, and releasing one never fails.

##### Root records

Rooting keeps its record inside the interpreter. A Ruby program that enumerates globals sees at most one entry per owner, and an owner whose record is no global shows none.

| Holds | Before mruby 4.1 | From mruby 4.1 |
|---|---|---|
| never-released roots | mruby's entry | mruby's registry, no entry |
| releasable roots | beni's entry | mruby's registry, no entry |
| lazy values and registered classes | beni's entry | beni's entry |

Neither entry is named as a Ruby global variable, and neither record is an object `ObjectSpace` enumerates, so no Ruby program can read or write it; the entry's name is visible to enumeration alone.

A consumer reaching mruby's own root registry through `beni::sys` owns an invariant the typed shapes encode. Before mruby 4.1 that registry is keyed by value rather than by registration: removing a value removes every root over it, and a released root cannot be told from another caller's. From 4.1 it counts registrations, so each removal undoes one.

##### Lazy values

`Lazy<T>` lets a `static` name a value, mirroring `magnus`'s `Lazy`: a function computes the value from the interpreter on first use, and each later use reads the value it held.

| Operation | Behavior |
|---|---|
| `Lazy::new` | a const constructor taking the function that computes the value |
| `Mrb::get_inner` | the value this interpreter holds, computing and holding it first when it holds none; for an `Opaque`, the handle it carries |
| `Lazy::force` | computes and holds the value now when this interpreter holds none |
| `Lazy::try_get_inner` | the value when this interpreter holds one, `None` otherwise; computes nothing |

Each interpreter holds its own value for each `Lazy`, kept reachable for as long as that interpreter lives; no value crosses from one interpreter to another. No `Lazy` operation recomputes a held value. No Ruby program reads or writes it. The value is always held, so there is no counterpart to magnus's unmarked `Lazy`.

##### Collection timing

`Mrb::gc_start` and `Mrb::incremental_gc` drive collection directly, the first under `magnus`'s name.

| Method | Effect |
|---|---|
| `gc_start` | one complete collection cycle |
| `incremental_gc` | advances the collector a single step, as the allocation path does; nothing once collection is handed over |

Both are total: they return nothing, never raise, and are safe to call whenever the VM is alive. A disabled or mid-collection collector ignores the request. Both graduate because correct use needs no reasoning about VM internals.

Where the release provides a collector handover, `Mrb::gc_step`, `Mrb::gc_scheduler_driven`, and `Mrb::is_gc_scheduler_pending` carry it.

| Method | Effect |
|---|---|
| `gc_step` | advances the collector a single step whoever drives collection; returns the work the step did, `0` when a disabled or mid-collection collector ignores it; total |
| `gc_scheduler_driven(true)` | the allocation path stops stepping the collector, leaving `gc_step` to step it; generational mode turns off |
| `gc_scheduler_driven(false)` | the allocation path steps the collector again; generational mode stays off |
| `is_gc_scheduler_pending` | whether a step has work to do once collection is handed over; `false` while the allocation path steps it |

Handing collection over while the collector is disabled or an `ObjectSpace` iteration runs returns an `Err` carrying `RuntimeError`, the mode unchanged.

##### Emergency collection

mruby collects and tries again when an allocation of its own finds no memory. A Rust allocation asks no collector, so it fails while unreachable payloads still hold memory it could use. `EmergencyGcAllocator` gives Rust allocations the same second try.

| Item | Contract |
|---|---|
| `EmergencyGcAllocator::new` | a const constructor taking the allocator that serves every request, the wrapped allocator below |
| `Mrb::with_emergency_gc` | runs a closure, during which a failed allocation on its thread collects this interpreter |

The consumer installs the allocator as the process's global one; beni installs none. Where it is not installed, `with_emergency_gc` runs the closure and collects nothing. Allocations mruby makes itself keep the running release's behavior.

| The wrapped allocator has no memory for a request | Outcome |
|---|---|
| inside the closure | one complete collection cycle, then the wrapped allocator's second result, a failure included |
| inside the closure, the collector ignoring requests | the wrapped allocator's second result, nothing collected |
| inside nested closures | the innermost closure's interpreter is the one collected |
| outside every closure, or on another thread | the request fails, nothing collected |

The collector ignores requests while it is disabled, while an `ObjectSpace` iteration runs, and while it frees a payload.

##### Deferred drops

A Rust allocation may run anywhere, under a lock or a `RefCell` borrow a payload's `Drop` takes too. A collection it starts therefore runs no `Drop` the type's author has not declared safe there.

| Payload such a collection frees | Its `Drop` |
|---|---|
| a type with nothing to drop | none; its memory is free for the second try |
| a type declared `free_immediately` | runs in the collection |
| any other | deferred until its interpreter is next used |

A deferred `Drop` runs at the first of these. Each is a call the consumer makes on that interpreter, and any of them may run a payload's `Drop`.

| Call | Deferred drops |
|---|---|
| a closure of the interpreter ends | run before `with_emergency_gc` returns, panics, or raises |
| a payload with a `Drop` is wrapped | run before the wrap |
| `Mrb::gc_start` | run after the cycle |
| the interpreter closes | run before the close |

`DataType::free_immediately` makes the declaration, mirroring `magnus`'s `DataTypeBuilder::free_immediately`. It suits a `Drop` that takes no lock and no borrow. Every other collection drops each payload as it frees it, declared or not.

##### Emergency collection closures

Once the closure ends in one of these ways, a later failed allocation on its thread collects what it would have before the closure ran.

| Closure ends by | `with_emergency_gc` |
|---|---|
| returning | returns the value |
| panicking | continues the panic to its caller |
| an exception of its interpreter that nothing inside rescues | raises the exception to the nearest mruby frame outside |

A value handed to Rust inside the closure counts as handed over where `with_emergency_gc` was called.

The consumer upholds one closing rule. After another interpreter's exception leaves the closure, this one is closed on the same thread. Otherwise that thread's next failed allocation is undefined behavior.

##### Heap regions

`Mrb::gc_add_region` hands the collector a caller-owned byte buffer to carve into heap pages. Objects can then live in memory the caller placed, not only in pages the allocator hands out.

| Buffer | Returns |
|---|---|
| holds one page or more | number of heap pages yielded |
| too small to hold one | zero |

It adds to the collector's pages without capping them; once they are exhausted, the collector grows through the allocator as it otherwise would. The call takes the buffer by move for the process's whole lifetime. The caller cannot reach it again, and the same buffer cannot be handed over twice. mruby never frees it — the memory outlives the interpreter. Alignment within the buffer is the collector's concern, not the caller's.

#### Gems and blocks

The `Gem` trait is the unit of Ruby surface a Rust crate ships.

```rust
trait Gem {
    fn init(mrb: &Mrb) -> Result<(), Error>;
}
```

The embedder invokes each gem's `init` with the live interpreter handle during interpreter setup. The gem defines its classes, modules, and methods there. An `Err` from `init` aborts setup and returns to the embedder.

##### Block calls

A typed `Proc` handle wraps an mruby block. `Proc::call` invokes it with an argument list under exception protection, returning the block's value through `TryConvert` into the requested type. A non-local exit is returned as a Rust `Err` instead of unwinding across FFI.

| Block exits by | `Proc::call` returns |
|---|---|
| normal return | `Ok` with the returned value |
| a raised exception | `Err` |
| a thrown `break` / `return` object | `Err` |

`ReprValue::as_break` views an escaped value as a typed `Break` when it carries mruby's break tag, and yields no view for any other tag. `Break` exposes the value the break carries.

Whether a break is a real `break`, a `return` aimed past a frame, or a plain raise is the consumer's classification. The call-info frame indices that distinguish those cases are mruby VM internals with no stable public accessor. The typed surface does not expose them, so a consumer that must classify reaches them through the `beni::sys` escape hatch.

##### Rust-defined procs

The `Mrb` handle builds a `Proc` whose body is Rust, mirroring `magnus`'s `Ruby::proc_new` and `Ruby::proc_from_fn`. Building one never fails.

| Operation | Body |
|---|---|
| proc from a function | a plain function |
| proc from a closure | a closure that may be called more than once and can cross threads |

The body receives the interpreter handle, the call's arguments as a slice laid out as a method registered for any arity receives them, and the call's block as an `Option<Proc>`. It returns one of a closed set, mirroring `magnus`'s sealed `BlockReturn`:

| Body returns | The proc's caller receives |
|---|---|
| a `TryIntoValue` value | the converted value; a conversion `Err` raised |
| a `Result` of a `TryIntoValue` value | the converted `Ok` value; an `Err`, or the `Ok` value's conversion `Err`, raised |

A raise from the body reaches the proc's caller: a Ruby caller sees the exception, and `Proc::call` returns it as an `Err`. A closure called again while it is already running, through its proc or a copy of it, raises `RuntimeError` to that second caller, and the running call is unaffected.

A proc and every copy made of it share one closure. The interpreter drops the closure once it has reclaimed all of them, or when it closes. The collector never traces into a closure, so a value the closure captures stays valid only through a root.

A Rust-defined proc is backed by a C function: dumping it and creating a fiber from it each return `Err`.

##### Proc dumps

A Proc returns its compiled form as a byte buffer of its own — the bytecode a bytecode load reads back.

| Proc or dump | Returns |
|---|---|
| backed by a C function | `Err` carrying an exception |
| dump mruby cannot complete | `Err` carrying an exception |

Both failures are returned as every other failure the typed surface reports is. A dump carries the instructions alone. The line numbers a loaded program's exceptions are backtraced from, and the local variable names, are each carried only when the caller asks for that one.

#### Fibers

A `Fiber` handle runs a Ruby-defined block as a fiber, mirroring `magnus`'s
`Fiber`. Its operations are carried by the `fiber` capability feature.

| Operation | Behavior |
|---|---|
| create | a fiber from a `Proc` handle, not yet started |
| resume | starts the fiber with an argument list as its block's arguments, or continues a suspended one with the list as the value its pending yield returns; returns the value the fiber next yields, or its block's value once the block finishes |
| alive test | whether the fiber can still be resumed — false once its block has finished |
| fiber yield | built from an argument list on the `Mrb` handle, or an `Err` converting it, and returned from a registered method running inside a resumed fiber; the return suspends the fiber and hands the list to its resumer |
| current | on the `Mrb` handle, the fiber `Fiber.current` returns when dispatched — the running fiber, or the root fiber outside any resumed one |

A slice handed across a switch arrives as one value:

| Slice holds | Arrives as |
|---|---|
| nothing | `nil` |
| one value | that value |
| several values | an Array of them |

A fiber yield hands Rust no resumed value: the value the next resume passes
reaches the method's Ruby caller. Transferring to a fiber and raising into a
fiber are not carried.

#### User data

An interpreter holds at most one piece of user data — a Rust value of any type that can cross threads — in the auxiliary-data slot mruby's state carries for an embedder. The interpreter drops the value it holds when it closes.

| Operation | Who | Outcome |
|---|---|---|
| read | any borrow of the interpreter | borrows the held value in place |
| install | only the handle's owner | rejected when the slot holds a value |
| take | only the handle's owner | yields the held value; slot left empty |

Readers include a gem's installation and a registered method. A read lasts as long as the borrow of the interpreter it was read through. A rejected install hands the offered value back and leaves the held one in place, so replacing a value is taking it first.

A read or a take names the type it expects. Naming a type other than the one held, or reaching an empty slot, returns nothing. A take that returns nothing leaves the slot as it was.

##### Slot ownership

mruby publishes no call for the slot, so it belongs to this surface on every interpreter the surface runs on.

| Interpreter | Slot as the surface finds it |
|---|---|
| opened by `Mrb::open` | the surface's own |
| opened by a C host | empty; the host leaves it to the surface |

A write to the slot through `beni::sys` is the writer's own unsafe act.

#### Debug hooks

The `Mrb` handle installs a code fetch hook, the per-instruction callback a debugger drives breakpoints and stepping from. This surface exists only in a build whose archive carries the debug hooks, as the debug-hook metadata reports.

| Operation | Who | Outcome |
|---|---|---|
| `Mrb::set_code_fetch_hook` | only the handle's owner | installs the hook, dropping any installed before it |
| `Mrb::remove_code_fetch_hook` | only the handle's owner | drops the installed hook, if any |

The hook is a closure that may be called more than once and can cross threads. The interpreter calls it before each instruction it runs, in whichever fiber runs it. The interpreter drops it when it closes, calling it for nothing the close itself runs.

##### Hook calls

Each call hands the hook a `TraceArg`, mirroring `magnus`'s `TraceArg`, valid only for that call. The hook reaches no Ruby code: a `TraceArg` reads, and offers no interpreter handle to call Ruby through. The hook returns one of a closed set, mirroring `magnus`'s `InitReturn`:

| Hook returns | The running code receives |
|---|---|
| nothing | nothing; the instruction runs |
| `Ok` | nothing; the instruction runs |
| `Err` | the `Err` raised in place of the instruction, rescuable there |

A panic in the hook raises the same way, as an exception carrying the panic's message, and never unwinds into mruby's C frames.

##### Trace arguments

A `TraceArg` reads the instruction about to run.

| Read | Returns |
|---|---|
| `lineno` | its line, or nothing for code that carries no line numbers |
| `path` | its file name, which nothing done later changes, or nothing for code that carries no line numbers or whose file name a symbol sweep freed |
| `method_id` | the name of the method running it, or nothing at the top level |
| `tracearg_self` | the `self` of the code running it |
| `defined_class` | the class or module defining the method running it, or nothing at the top level |
| `debug_inspector` | a `DebugInspector` over the running fiber's frames, valid for the same call |

A class or module a read returns is a `ClassOrModule`, holding either a class handle or a module handle. It is the class or module the method was defined in, never an include class: a method of a class with prepended modules returns that class.

#### Frame inspection

A `DebugInspector` reads the frames of the running fiber, mirroring `magnus`'s `DebugInspector`. It exists in every build, whether or not the archive carries the debug hooks. Each read takes a frame index. Index `0` is the frame the inspector opened at, and each next index the frame that called it. An index past the fiber's outermost frame returns nothing.

| Read | Returns, for the indexed frame |
|---|---|
| `frame_depth` | how many frames lie beneath it, `0` for the outermost |
| `frame_path` | the file name of its code, as `path` does |
| `frame_lineno` | the line of its current instruction or pending call |
| `frame_method_id` | the name of its method, as `method_id` does |
| `frame_self_get` | its `self` |
| `frame_class_get` | the class or module defining its method, as `defined_class` does |
| `frame_iseq_get` | the identity of its code, mirroring `magnus`'s `frame_iseq_get` |
| `frame_local_variables` | each local variable its code can name, with its value |

Beside the frame reads, `is_root_fiber` reports whether the running fiber is the root fiber, the one the interpreter starts in. It returns true with no Ruby call running and false while any other fiber runs, and runs no Ruby.

A frame running Rust or C code has no file name, no line, no code identity, and no local variables. Code compiled without its local variable names declares none. A `DebugInspector` writes nothing.

A code identity is an `Irep` key, comparable and hashable and nothing more: it reads no code and crosses threads. Each method body, block, class or module body, and top-level program is one unit of compiled code. Frames running the same unit return equal keys, and frames running different units both still held return different keys. A unit is held while a proc or a running frame keeps it; a unit released afterwards may share its key with a unit compiled later.

##### Local variables

A frame's local variables are those mruby's `local_variables` lists for its code, valued as mruby's own debugger reads them.

| Scope | Variables | Value read from |
|---|---|---|
| the frame's own | each its code declares | the frame's registers |
| each enclosing one | each its captured environment holds | that environment |

The search outward stops at the nearest scope start. A scope starts with a method body, a block a method was defined from, a class or module body, or the top level. Scopes are listed innermost first, each in declaration order. An inner variable hides an outer one of the same name. An anonymous parameter's marker (`*`, `**`, `&`) names no variable.

Before a method's entry instruction runs, only its call's arguments are in place. Its other variables' registers hold what they held before the call.

##### Opening an inspector

In a build carrying the debug hooks, a hook opens one through `TraceArg::debug_inspector`, at the frame running the instruction about to run. Rust code a Ruby call reached opens one at the frame running that code, or counts the frames without opening one, mirroring `magnus`'s `Ruby::debug_inspector_open` and `Ruby::debug_inspector_current_depth`. Rust code no Ruby call reached, such as the interpreter's owner between runs, finds no frames: every index returns nothing, and the count is `0`.

| Operation | Outcome |
|---|---|
| `Mrb::debug_inspector_open` | runs a closure with a `DebugInspector` whose index `0` is the frame running the Rust code, or over no frames when no Ruby call is running; returns the closure's result as a value, or the `Err` it returns |
| `Mrb::debug_inspector_current_depth` | how many frames the running fiber holds, its outermost included; `0` when no Ruby call is running |

The inspector is valid for the closure's call. Each read describes the frames as they stand when it is made, so a closure that calls Ruby between reads sees the frames that remain.

#### Precompiled bytecode

No part of this section is carried by the `compiler` capability feature.

A precompiled bytecode blob is a byte slice carrying its own length, in the form a Proc's dump returns. Two operations take one:

| Operation | Returns |
|---|---|
| read | the program as a typed `Proc`, not yet run |
| load | the program's result, after running it at the interpreter's top level, converted through `TryConvert` into the type the caller names |

A program read from a blob is invoked through `Proc::call`, and invoking it runs it at the interpreter's top level, as a compiled program does.

##### Bytecode failures

Both operations fail the same way on a blob they cannot read, and only a load runs a program that can raise. When the target rejects a load's result, the load returns that conversion's `Err`.

| Outcome | Returns |
|---|---|
| blob unreadable as a program | `Err` carrying a `ScriptError`; nothing runs |
| loaded program raises while it runs | `Err` carrying that exception |

The `ScriptError` message distinguishes four conditions:

| Condition |
|---|
| blob shorter than the format's header |
| header ident not the format's |
| format version the interpreter does not read |
| body fails validation |

When a loaded program raises, the pending exception is cleared from the handle as it is returned. That is also the contract of a load under a compiler context. Neither failure carries an outcome of its own: both are the `Err` every fallible operation on this surface returns.

##### Bytecode trust

The interpreter validates a blob's structure, not the instructions it carries. What a blob reaches therefore turns on where it came from:

| Blob | Reaches |
|---|---|
| unmodified output of a Proc's dump or mruby's compiler, same mruby release | the program it holds |
| structurally invalid | the `ScriptError` above; nothing runs |
| any other | possibly memory outside the program |

The blob's origin is a caller-owned invariant, so both operations are `unsafe`.

#### Compiling and running source

The `compiler` capability feature carries everything in this section. Both operations take a slice of Ruby source under a compiler context.

| Operation | Success |
|---|---|
| compile and run | `Ok` with the program's result, converted through `TryConvert` into the type the caller names |
| compile without running | the compiled program as a typed `Proc` |

##### Compiler contexts

A compiler context is created against a live interpreter and released when it is dropped. It never outlives that interpreter and stays on the thread that made it. It is created with no filename; setting one replaces any set before it, and holds for every later load and compile under the context.

| Filename | Setting it | Every later load and compile under the context |
|---|---|---|
| none set | — | names the release's default file: none before mruby 4.1, so the code carries no file name or line numbers; from 4.1 the compiler names the code `-e` and records its lines |
| under `UINT16_MAX` bytes | accepted | records the filename |
| `UINT16_MAX` bytes or more | accepted | fails with the creating interns' `ArgumentError` |

Everything compiled through a context records its filename, so the exceptions the compiled program raises carry a source-line backtrace. The recorded filename is a symbol each load interns as it compiles, which is why setting accepts any filename. A filename of `UINT16_MAX` bytes or more is too long to be a symbol. One context serves any number of loads and carries the top-level local variables across them, so successive loads see each other's locals.

##### Loads and compiles

The source is a byte slice carrying its own length, so it needs no terminating NUL; the bytes need not be valid UTF-8. Failures are returned as a Rust `Err`, distinguished by what the error carries rather than by the text of a message.

| Failure | `Err` carries |
|---|---|
| source does not parse | a parse message |
| filename too long to be a symbol | the exception |
| from mruby 4.1, no dynamic symbol slot for a name the program carries | the exception |
| codegen failure | the exception |
| raise while the program runs | the exception |
| a load's result the target type rejects | that conversion's error |

Every failure that carries the exception clears the pending exception from the handle as it is returned. Only the exception carries a backtrace. The two operations differ in what they produce and in nothing else, the warnings the context returns included. Whether an operation stops before running is decided per operation and is never a state the context keeps. No load's meaning depends on what an earlier call left behind.

##### Compiled programs

A compiled program is invoked through `Proc::call` like any other block, and invoking it runs the program at the interpreter's top level.

| Program | Context's top-level local variables |
|---|---|
| run by the context itself | reach it |
| invoked by the caller | start without them |

It is a value like any other, so outliving the arena scope that produced it needs a root.

##### Parse messages

A parse message carries one compiler diagnostic's line, column, and message text, read through accessors rather than exposed as fields.

| Compiler recorded | Parse message for unparsable source |
|---|---|
| one or more diagnostics | the first one recorded |
| none | zero line, zero column, empty text |

The no-diagnostic case never reads a diagnostic that was never written.

##### Warnings

A context returns the warnings the compiler produced for its most recent load as parse messages. Warnings do not change a load's outcome: a load that produces warnings and no error still yields its result value as `Ok`.

| Context state | Warnings returned |
|---|---|
| no load run | none |
| most recent load produced none | none |
| most recent load produced some | those, as parse messages |

The compiler's diagnostics never reach the process's standard error. The returned parse message and the context's warnings are the only place they surface. Where a diagnostic is written is the host's choice, not beni's.

##### Contextless loads

`Mrb` compiles and runs Ruby source text without being given a compiler context, converting the program's result through `TryConvert` into the type the caller names, mirroring `magnus`'s `eval`. It borrows a context with no filename for the load and releases it when the load returns. A failure is returned exactly as under a caller's context: a parse failure as a parse message, a codegen failure or a raise as the exception; when the target rejects the result, `eval` returns that conversion's `Err`. Source that is not UTF-8 loads under a caller's context.

| Context | Recorded filename | Captured warnings |
|---|---|---|
| caller's own, with a filename | the one set; source-line backtrace | returned by the context |
| caller's own, with none | the release's default, as with no filename set | returned by the context |
| borrowed | the release's default, as with no filename set | gone when the load returns |

The borrowed context differs only where a context is the thing that would carry the difference. A caller who wants the warnings holds a context of their own, and one who wants the filename recorded sets it.

##### Backtraces

An error returns its backtrace as a list of rendered frames.

| Error | Backtrace |
|---|---|
| carries no exception | empty list |
| exception holds no backtrace | empty list |

#### Graduation, safety, and coverage

##### GC Validity Rule

The safe API cannot cause undefined behavior while the consumer upholds three
rules the type system does not enforce. They are the GC validity rule, the
interpreter pairing the Thread Contract states, and the closing rule Emergency
collection closures states. Under the GC validity rule, a
value handed to Rust — created or read — is not used after either
end below. A survivor carried out through `escape` counts as handed
to Rust where its scope was opened.

| End | Reached when |
|---|---|
| Arena scope | the innermost arena scope open as it was handed over ends |
| C frame | the C frame it was handed over in returns to mruby |

A value is exempt while something keeps it reachable for the collector, which
lets it outlive the frame that made it. The type system does not enforce the
rule; the consumer upholds it.

| Kept reachable by | Exempt for as long as |
|---|---|
| a root | the root lives |
| a hidden instance variable of a data object | the data object stays reachable and the variable keeps that value |

##### Raw Conversions

The typed and raw domains meet asymmetrically. This is `magnus`'s `rb_sys`
asymmetry, and both directions sit beside the raw bindings as they do there.

| Direction | Form | Safety |
|---|---|---|
| typed → raw | a value handle is read as its value, an `Id` as its interned id | safe |
| raw → typed | a raw value or id is taken as its typed form | `unsafe` |

What the caller does with a raw form it read is a raw call, already `unsafe`
on its own account. Nothing about a raw value or id says it came from the
interpreter it will be used against. The typed surface trusts what it is
handed rather than re-testing it, so a wrongly converted one reaches operations
that read it as the thing it claims to be.

A class handle is a value handle like the others, as a class is in `magnus`.
Its raw form is the value; the class pointer is what a raw binding unboxes
from that value. A raw class pointer reaches the typed domain only boxed as a
value and through the checked downcast.

##### Thread Contract

An interpreter crosses threads; it is never reached from two at once. It is
carried rather than shared.

| Use | Typed surface |
|---|---|
| one thread hands an interpreter to another | permits the move |
| separate threads each hold their own | permits |
| two threads reach one interpreter | rejects the share; the consumer supplies its own mutual exclusion |

A guard that borrows the interpreter — an arena scope, a root, a compile
context — pins both to the thread they were made on for as long as the guard
lives. A typed handle stays on the thread it was made on, mirroring `magnus`.
A handle crosses threads inside an `Opaque`, mirroring `magnus`'s
`value::Opaque`, which offers nothing until `Mrb::get_inner` hands the handle
back, or `Mrb::get_inner_ref` lends it, on the thread holding the
interpreter. An `Id` crosses freely.

| Carried across threads | Typed surface |
|---|---|
| a typed handle | rejected by the type system |
| an `Opaque` holding a handle | permits; unwrapped only through the interpreter |
| an `Id` | permits |

A handle, an `Opaque`, or an `Id` means something only against the
interpreter that produced it, and wrapping exempts nothing from the GC
validity rule. The type system does not enforce that pairing; the consumer
upholds it, as with the GC validity rule above.

##### Graduation Bar

A capability reaches the safe typed surface only when the wrapper can encode
its invariant — a lifetime, a type, or a runtime check — so a caller
uses it without reasoning about mruby's VM internals. This bar is stronger
than freedom from undefined behavior.

| Case | Form |
|---|---|
| invariant encodable and `magnus` gives no `unsafe` form | safe typed surface |
| `magnus` gives an `unsafe` form | `unsafe`, encodable or not |
| not encodable; a typed shape still carries the value | typed `unsafe fn` on the `beni` surface |
| not encodable; VM-internal value, no typed shape to add | raw `beni::sys` binding |

The safe surface's shape is `magnus`'s: one a `magnus` consumer reaches for
through `unsafe` is not one this surface makes safe under the same name. A
typed `unsafe fn` leaves one caller-owned invariant unencoded. VM-internal
values include call-info frame indices and VM-object internals, where a
safe-looking wrapper would misrepresent its sharpness. A capability unsafe
only for want of an unwritten typed item graduates once the item exists, unlike
one permanently VM-internal. Closing a consumer's `beni::sys` use to zero is
not a goal; any unexposed C API stays reachable there.

##### Internal Symbol Admission

mruby stages its whole include tree beside an archive, its library-internal
header included, so what the crate can reach is wider than what mruby
publishes for an embedder. The typed surface follows what is published and
reaches past it only under this admission rule.

| Aspect | An internal symbol is admitted |
|---|---|
| Granularity | one at a time, never by taking its header in whole |
| Need | only where no published symbol delivers the capability |
| Safety | only where the graduation rule above can encode its invariants |
| Typed item | for the item that exposes it, never on its own |
| Record | with its reason |

An admitted symbol lands on the safe typed surface rather than beside it.
Nothing enters on the chance that a consumer might one day want it.

##### Coverage Measure

`docs/api_coverage.md` measures how far the typed surface has graduated
mruby's embedder API — the functions and macros an embedder calls across the
public embedder headers. A capability the typed surface graduates through a
Rust-native construct rather than the matching C symbol counts as covered
through that construct.

| Rust-native construct | Covers |
|---|---|
| a typed handle's downcast read from the value tag | the per-type `_p` macro it stands in for |
| a typed registration's arity | the argument-spec aspec it declares |

The derived aspecs are the required, the required-and-optional, the
any-arguments, and the block aspecs.

`mrb_get_args` is one symbol whose format string is a vocabulary of argument
specifiers, so that vocabulary is measured as its own lens. Every specifier
is covered through the typed surface, and the lens records which surface
covers each one.

| Surface covering a specifier |
|---|
| a part of the scan read |
| a read composed with a conversion |
| the named keyword read |
| the typed method registration that declares it |

##### Shared Capability

Symbols carrying the same capability are covered together.

| C symbols | Coverage |
|---|---|
| one defined as another | covering either covers both |
| two differing only in what a Rust caller already expresses otherwise | the graduated item covers both |
| one a graduated item cannot express | not covered by it, however close their purposes |

What a Rust caller already expresses otherwise is a length the byte slice
carries or an argument count the slice carries. Such a pair is recorded with
what the Rust shape carries in the C form's place.

##### Measure Boundary

API an embedder cannot call never enters the measure: what the headers publish
for an embedder is the whole of it.

| API | In the measure |
|---|---|
| a library-internal header's declarations | never, however plainly staged |
| compile-time, debug assertion, and internal helper macros | never |
| an internal symbol the admission rule above lets through | no; recorded apart from the ratio |
| a symbol a capability feature carries | covered; the measure names the feature |

An admitted internal symbol is neither embedder API nor API still owed.
Turning a capability feature off subtracts nothing from the measure.

##### Measure Exits

What does enter the measure leaves again only for a reason the measure
records.

| API | Leaves as |
|---|---|
| public API the typed surface deliberately does not carry | declined |
| a capability awaiting a typed item | does not leave; stays as the work it is |
| API a build's ABI lacks because a compile-time flag gates it | flag-gated |

Declined API is what the graduation rule above leaves in `beni::sys` for want
of a typed shape to add, named for the measure. A capability awaiting a
typed item is not declined. Flag-gated stays distinct from declined because
letting a consumer choose its ABI turns the flag-gated set into work while the
declined set stays declined.

Each reason cites its source — a statement in this specification, the
graduation rule above, or the vendored source it reads from — so a
classification can be reviewed rather than taken on trust. What remains is the
embedder API a build's ABI intends to carry, so a fully graduated surface
measures complete.

##### Measured Release

The measure is taken against one mruby release, the one whose headers are
staged, and reads every supported release's headers beside it. A symbol
declared on some supported releases only is shown with them, in a label such as
`4.1 only`. A classification holds on every release declaring its symbol; one
true on some of them only names its release range, a version requirement such
as `>= 4.1` or `< 4.1`.

| On the measured release | The report |
|---|---|
| symbol declared, classification holding | applies it, labelled with its releases where they are fewer than its symbol's |
| symbol declared, classification not holding | lists it apart, with its releases |
| symbol not declared | lists it apart, with its releases, classified or owed |

## Error scenarios

| Scenario | Behavior |
|---|---|
| A toolchain reference or definition naming anything other than `mruby`, `wasi-sdk`, or `prism` | `Beni::Tasks.new` fails, no task defined, nothing downloaded |
| A toolchain reference naming `prism` | `Beni::Tasks.new` fails, no task defined, nothing downloaded |
| A toolchain definition naming `mruby` | `Beni::Tasks.new` fails, no task defined, nothing downloaded |
| A toolchain definition missing its `version` or `sha256` | `Beni::Tasks.new` fails, no task defined, nothing downloaded |
| A block-carrying `toolchain` declaration inside a target declaration's block | `Beni::Tasks.new` fails, no task defined, nothing downloaded |
| A block-less `toolchain` declaration at the top level | `Beni::Tasks.new` fails, no task defined, nothing downloaded |
| More than one toolchain definition naming the same toolchain | `Beni::Tasks.new` fails, no task defined, nothing downloaded |
| More than one `target` declaration naming the same target | `Beni::Tasks.new` fails, no task defined, nothing downloaded |
| More than one declaration of the same setting (`version`, `build_config`, or `vendor_dir`) | `Beni::Tasks.new` fails, no task defined, nothing downloaded |
| Dependency download fails (network failure, HTTP 4xx/5xx, disk write error) | `beni:vendor:setup` aborts, no partial unpack, the vendor tree is left in its pre-setup state |
| A downloaded or cached tarball fails checksum verification | `beni:vendor:setup` aborts and removes that tarball from the tarball cache, nothing unpacked; the next setup downloads it again |
| A selected dependency whose per-platform built-in pair or toolchain definition carries no checksum for the build platform | `beni:vendor:setup` aborts and names the dependency and the build platform, nothing downloaded; `Beni::Tasks.new` and every task that sets up no dependency still run |
| `build_config` naming a path that does not exist | `beni:build` aborts and names the missing config path, no archive built |
| `beni:build` with a `target` declaration naming a target the build config does not define | verification fails, each missing archive reported |
| A build config including a compiler gem that parses with Prism, with no prism tree staged | `beni:build` aborts, mruby's own build failing to fetch the submodule |
| A build config selecting the `wasi` toolchain with no wasi toolchain file staged | `beni:build` aborts, mruby naming the unknown toolchain |
| `beni:config` with no `build_config` declaration | task fails, nothing generated |
| `beni:config` with the configured `version`'s mruby source not staged | task fails and names the missing source, nothing generated |
| `beni:config` targeting an existing file | generation fails, existing config untouched |
| A staged path with no compile-flags sidecar | `beni-sys` build fails and names the compile-flags sidecar |
| A compile-flags sidecar the crate cannot read — no line naming the archive, the compiler, the flags, or the libraries, or a token in a form it cannot attribute to a toolchain | `beni-sys` build fails and names the sidecar, never reading a partial set from it |
| No archive discovery variable set, outside a documentation build | `beni-sys` build fails and names the variables it consults |
| A documentation build whose documentation bindings are absent | `beni-sys` build fails and names the bindings it expected |
| `MRUBY_LIB_DIR` or `BENI_VENDOR_DIR` set but the archive its sidecar names is absent | `beni-sys` build fails and names the expected path |
| Discovered archive below the minimum supported mruby release | `beni-sys` build fails and names the archive's version |
| Discovered archive whose headers state no mruby version | `beni-sys` build fails and names the headers it read |
| Cross-compiled build for a cargo target that is neither wasm32 nor the other macOS architecture | `beni-sys` build fails and names the unsupported target |
| Cross-compiled build without `MRUBY_LIB_DIR` | `beni-sys` build fails |
| A cross-build whose `MRUBY_LIB_DIR` names an archive built for the other macOS architecture | discovery resolves, the link fails; the crate reads the archive's sidecar, never its architecture |
| wasm32 build missing its archive or the wasi-sdk toolchain | `beni-sys` build fails |
| The wasi-sdk root in effect (`WASI_SDK_PATH` when set, `/opt/wasi-sdk` otherwise) lacks the wasi-sdk toolchain | `beni-sys` build fails and names the root |
| The wasi-sdk root in effect differs from the one the archive's sidecar records, or the sidecar records none | `beni-sys` build fails and names the roots it has |
| A cargo target differing from the target the archive's sidecar records, or a wasm32 cargo target whose archive's sidecar records none | `beni-sys` build fails and names the targets it has |
| Bindings a `beni-sys` build uses that declare no integer width, no release, no float, a fixed-size GC arena, or NaN boxing | `beni-sys` build fails and names the bindings it read |
| A `beni-sys` build with the layout check on whose bindings lay a type out differently from its headers | `beni-sys` build fails to compile and names the type |
| A `beni` build that receives no integer-width metadata, no float-width metadata, or no release metadata | `beni` build fails and names the metadata it expected |
| A `beni` build that receives no debug-hook metadata or no bigint metadata | the build fails, naming the metadata it expected |
| `Mrb::open` failing to produce an interpreter | returns an error, never aborts |
| An exception raised by a raw binding inside a `sys::protect` body | returned as a Rust `Err` carrying the exception, the pending exception cleared from the handle; never unwinds past the caller |
| An allocation the interpreter cannot satisfy, inside a typed operation | mruby's out-of-memory raise, outside every total or never-raising statement. An operation that returns `Err` returns it as one carrying that exception; inside one that returns none — a conversion into a value, a read or render stated to never raise — it reaches the nearest mruby frame that rescues it, and ends the process where none does |
| A string or array past its length limit, or a hash capacity past mruby's table, built through the typed surface | a Rust `Err` carrying `ArgumentError`, never unwinding across FFI; from a method's or proc's return, raised to its caller |
| A typed array, hash, or string mutation, an instance-variable or constant assignment or removal, or a class-variable assignment that the running release's C function rejects, as for a frozen receiver, or a class-variable read resolving to no class variable | returned as a Rust `Err`, never unwinds across FFI |
| A Ruby method invoked through a value's dispatch, an object `dup` running `initialize_copy` or string coercion running `to_s`, an array join rendering an element via `to_s`, an instance construction running `initialize`, a constant fetch running a `const_missing` hook or resolving to no constant, a constant assignment running a `const_added` hook, a hash read / assignment / fetch / key test / deletion / merge running a key's `hash`/`eql?`, or a hash read running an absent-key `default` lookup, raising; a current-fiber read finding `Fiber` naming no class, or `Fiber.current` raising or returning anything but a Fiber | returned as a Rust `Err`, never unwinds across FFI |
| A numeric conversion of a non-numeric value, or of an infinite / NaN float to integer, or a String-tag coercion of a value carrying no String tag | returned as a Rust `Err`, never unwinds across FFI |
| A name of `UINT16_MAX` bytes or more given to a creating intern, to a string's coercion to a symbol, or as an operation's name | returned as a Rust `Err` carrying the `ArgumentError`, never unwinds across FFI; an operation that reports no failure behaves instead as it does for a name nothing is bound under — a predicate `false`, a read `nil`, a removal a no-op |
| From mruby 4.1, a new name given to a creating intern other than the static one, or carried by a program being compiled, while a sweep leaves the interpreter at its limit of dynamic symbols | returned as a Rust `Err` carrying the `RuntimeError` "symbol table overflow", never unwinds across FFI |
| A name the instance-variable, class-variable, or constant id type does not allow, given to an operation of that type | returned as a Rust `Err` carrying the id type's `NameError`, without acting; a total predicate returns `false` |
| A class whose instances are neither plain objects nor data objects — a singleton class, or a class whose instances have a built-in layout such as an exception, a string, or a number — made a data class | returned as a Rust `Err` carrying a `TypeError`; the class stays as it was |
| A `TypedData` value wrapped as an instance of a class that is no data class, breaking the `TypedData` contract | the payload not yet handed to a data object is reclaimed, never leaked, and the wrap panics; nothing unwinds across FFI |
| A `TypedData` type's classes registered with an interpreter where a path resolves to no class, resolves to a value that is not a class, or names a class that cannot be a data class | returned as a Rust `Err`; whichever classes it registered before the failure stay registered |
| An `InlineStruct` type's class registered with an interpreter where the path resolves to no class or to a value that is not a class, or names a class whose instances are not plain objects and that does not belong to the same type | returned as a Rust `Err`; the class stays as it was |
| An `InlineStruct` value wrapped as an instance of a class whose instances are not inline structs, breaking the `InlineStruct` contract | the wrap panics; nothing unwinds across FFI |
| A value converted to an inline struct of a type it is not, or an inline struct's payload replaced while it is frozen | returned as a Rust `Err` carrying the `TypeError` or `FrozenError`, never unwinds across FFI |
| A macro-implemented `TypedData` type naming a class — through a wrap or `TypedData::class` — before that class is registered with the interpreter, or a macro-implemented `InlineStruct` type naming its class before it is registered | panics, naming the `register_classes` call that registers it; a value being wrapped is dropped, never leaked, and nothing unwinds across FFI |
| Ruby's `new` or `allocate` on a class whose default allocator is undefined | raises mruby's `TypeError` "allocator undefined for *class*"; reached through the typed surface, returned as a Rust `Err` |
| A bare allocation of a singleton class, of a class whose default allocator is undefined, or of a class whose instances are of an immediate or C-pointer type | returned as a Rust `Err` carrying mruby's `TypeError`; nothing is allocated |
| A `wrap` or `TypedData` derive missing `class`, given an attribute the macros do not accept, a value holding a NUL byte, or a `class` path holding an empty segment, or applied to a type with generic parameters or lifetimes | a compile error naming the offending attribute, value, or generics; nothing is generated |
| An `InlineStruct` derive or `wrap(inline)` applied to an enum, a union, or a type with generic parameters or lifetimes, given an attribute it does not accept, or applied to a type that is not `bytemuck::Pod` or exceeds three pointer widths in size or a pointer's alignment | a compile error; nothing usable is generated |
| Installing user data into an interpreter whose slot already holds a value | rejected; the offered value handed back and the held value unchanged |
| Installing a payload into a data object that already holds one | rejected; the offered payload handed back and the held payload unchanged |
| A hash iteration the running release ends because a visit changed its pairs — by its iterate closure or by a pair's conversion re-entering the VM | returned as a Rust `Err` carrying the error mruby raises, never unwinds across FFI; the iteration hands over only pairs the hash held during the iteration |
| Dumping a Proc backed by a C function, or a dump mruby cannot complete | returned as a Rust `Err` carrying an exception, no bytes produced |
| A precompiled bytecode blob the interpreter cannot read as a program | returned as a Rust `Err` carrying a `ScriptError` whose message names which structural check failed; nothing runs |
| A precompiled bytecode program raising while it runs | returned as a Rust `Err` carrying the exception, the pending exception cleared from the handle |
| A block invoked through `Proc::call` exiting via a non-local `break` or `return` | the escaping mruby break object is returned as a Rust `Err`, inspectable as a typed break view; beni does not classify the exit into an outcome |
| Creating a compiler context against a live interpreter failing | returns no context, never aborts |
| A codegen step failing, or the program raising while it runs, under a compiler context | returned as a Rust `Err` carrying the exception, the pending exception cleared from the handle, never unwinds across FFI |
| A load or compile under a compiler context whose filename is `UINT16_MAX` bytes or more | returned as a Rust `Err` carrying the `ArgumentError`, the pending exception cleared from the handle, never a parse message; setting the filename succeeds |
| Source that does not parse | returned as a Rust `Err` carrying a parse message with the first recorded diagnostic's line, column, and text; nothing written to standard error |
| Source that does not parse, the compiler having recorded no diagnostic | returned as a Rust `Err` carrying a parse message with zero line, zero column, and empty text |
| Allocating the context a load borrows failing | the load returns a Rust `Err` carrying a parse message with zero line, zero column, and empty text, never aborts |
| A load under a caller's compiler context producing compiler warnings | the load's outcome is unchanged; the context returns the warnings as parse messages |
| A load under a borrowed compiler context producing compiler warnings | the load's outcome is unchanged; the warnings reach no caller, and none are written to standard error |
| Compiling source without running it, where the source does not parse or a codegen step fails | the same `Err` a load that runs returns, and no compiled program is produced |
| A consumer whose code calls an operation the `compiler` or `fiber` feature carries, against an archive built without that feature's gem | both crates build, and the consumer's own link fails on the symbols the archive does not carry |
| A fiber created from a `Proc` backed by a C function; resumed when finished, running, already resumed, transferred to, or never initialized; or tested for liveness when never initialized | returned as a Rust `Err` carrying mruby's `FiberError`, never unwinds across FFI |
| A fiber's block raising while a resume runs it | returned as a Rust `Err` carrying the exception; the resumer's fiber is current again and the interpreter stays usable |
| A registered method returning a fiber yield outside a resumed fiber, or with a call from C or Rust code into Ruby between the fiber's block and the method | mruby's `FiberError` raised to the method's Ruby caller; no fiber switches |
| A class defined under a name bound to anything but an ordinary class with the given superclass, or mruby raising during class or module definition, method registration, method aliasing, method undefinition or removal, or module inclusion or prepend (including a cyclic include or prepend) | returned as a Rust `Err`, never unwinds across FFI |
| Rust panic raised inside any closure the safe wrapper invokes (`Gem::init` body, registered method, Rust-defined proc body, virtual global getter or setter, hash iterate closure, a closure run through `sys::catch_unwind`) | caught at the FFI boundary; returned as a Rust `Err` to the Rust caller (`Gem::init` body, hash iterate closure, `sys::catch_unwind`) or as an mruby exception to the caller (registered method, Rust-defined proc body, virtual global getter or setter); never unwinds into mruby's C frames |
| A code fetch hook returning `Err` or panicking | an exception raised in place of the next instruction, rescuable there |
| A Rust-defined proc's closure called again, through its proc or a copy of it, while it is already running | `RuntimeError` raised to the second caller; the running call is unaffected |
| An exception beni builds on its own whose class constant is missing or names no exception class | the `Exception` mruby raises for that constant, reported where the original exception would have been — a Rust `Err` or a raise to the Ruby caller; no `const_missing` runs and nothing unwinds across FFI |
| A warning message longer than the longest string the interpreter holds, in an archive built with standard I/O | returned as a Rust `Err` carrying mruby's `ArgumentError`; nothing is written |
| Rust panic raised inside a `sys::protect` body | the process aborts at the FFI boundary; never unwinds into mruby's C frames |
| Registered method whose receiver or argument fails `TryConvert` conversion | the exception the conversion's `Err` carries raised to the Ruby caller, the closure body never runs |
| A registered method body's scan, single-argument, named keyword, or block read that the call does not fit — a wrong positional count, an argument or keyword value of the wrong type, a missing required block, a missing required keyword, or an unnamed keyword with no rest to collect it | returned to the body as a Rust `Err` carrying the exception raised for the mismatch; nothing raises past the body |
| A heap region buffer too small to hold one heap page | no pages are added and the count is zero; the interpreter keeps allocating as before |
| `Gem::init` returns `Err` | interpreter setup aborts, the error returns to the embedder |

## Terminology

| Term | Meaning |
|---|---|
| string length limit | the longest string mruby builds: `MRB_STR_LENGTH_MAX`, by default 1 MiB off Linux, Apple, and the BSDs and unbounded on them; always below the configured integer width's maximum |
| array length limit | the longest array mruby builds: `MRB_ARY_LENGTH_MAX`, by default 131072 elements |
| argument list | the positional arguments a Ruby call is handed: a slice or fixed-length array of value handles, or a tuple of up to twelve Rust values each through `TryIntoValue`, whose `Err` cancels the call — beni's mirror of `magnus`'s `ArgList`. It carries no keywords, since mruby's C call passes none, so a trailing hash is a positional argument |
| dependency | a component the gem vendors to build mruby: the mruby source, wasi-sdk, or prism |
| compiler context | a top-level local variable scope, and a filename once one is set, shared by every load compiled through it; a program compiled under one with a filename raises exceptions carrying a source-line backtrace. A load given no context borrows one with no filename for its own duration |
| parse message | the line, column, and message text beni reports one compiler diagnostic in — an error or a warning; a failure the compiler recorded no diagnostic for is reported in the same shape |
| exception class | `Exception` itself or an ordinary class descending from it — never a singleton class — so every instance it allocates is an exception; the class an `ExceptionClass` handle names |
| data object | an mruby object in the `CDATA` layout, holding a Rust-owned payload of one data type or none |
| payload | the Rust value an object holds: a data object owns its own until the collector frees it, and an inline struct stores its own as plain data to copy out |
| data class | a class whose instances are data objects |
| registered class | the class one interpreter holds for a macro-implemented `TypedData` type, for one of its enum variants, or for an `InlineStruct` type; `register_classes` registers it, and every naming of the type's class reads it |
| object that can have instance variables | a plain object, a class or module (a singleton class included), a hash, a data object, or an exception; reached through `RObject`, `RClass`, `RModule`, `ClassOrModule`, `ExceptionClass`, `RHash`, `RTypedData`, `Obj<T>`, or `Exception` |
| inline struct | an object in mruby's `ISTRUCT` layout, holding up to three pointer widths of plain data inside the object itself — no heap payload, no release hook, no instance variables |
| hidden instance variable | an instance variable of a data object whose name does not begin with `@`, which no Ruby program can read, write, list, or remove; only a caller of the embedder API reaches it |
| plain object | an instance in the ordinary object layout `Object` and `BasicObject` give their instances, rather than a built-in type's own layout (an exception, a string, a number, …) or a data object's; a class allocates its instances in the layout its superclass allocated in when the class was defined |
| target declaration | a `target <name>` entry in the Rakefile block — names one build target to verify; its own block holds the target's toolchain references |
| toolchain reference | a block-less `toolchain <name>` inside a target declaration's block — requests the named toolchain for vendoring |
| toolchain definition | a top-level `toolchain <name>` block carrying `version` and `sha256` — one checksum, or a table of one per build platform — replaces the named toolchain's built-in pair; a `prism` one also selects `prism` |
| built-in pair | the version and checksum pair the installed beni release ships for a dependency, for `prism` one per release series; a dependency released as one tarball per build platform ships one checksum per tarball, the pair carrying the build platform's |
| build platform | the CPU architecture and operating system the Rake tasks run on, named `<arch>-<os>` as wasi-sdk names its tarballs (`arm64-macos`, `x86_64-linux`); it selects which of a dependency's per-platform tarballs is downloaded and which checksum verifies it |
| vendor tree | the directory tree the `vendor_dir` setting names |
| tarball cache | downloaded dependency tarballs, kept inside the vendor tree |
| archive | the built mruby static library for one target; its file name is the one the toolchain that built it gives, and its compile-flags sidecar names it by that name |
| discovered archive | the archive located by archive discovery for the active cargo target |
| archive discovery variable | `MRUBY_LIB_DIR` or `BENI_VENDOR_DIR`, the environment variables archive discovery consults |
| staged | present in the vendor tree and ready to consume — dependencies unpacked, archives built |
| staged path | `mruby/build/<name>/lib/` under the vendor tree, holding one target's archive and compile-flags sidecar |
| prism tree | `mrbgems/mruby-compiler/lib/prism` under the staged mruby source — the path mruby's compiler gem reads its Prism submodule from, holding the selected `prism` commit |
| wasi toolchain file | `tasks/toolchains/wasi.rake` under the staged mruby source — the wasm32 WASI cross-compile settings, one the staged source already holds that beni did not write or else beni's, activated by a build config via `conf.toolchain :wasi` |
| compile-flags sidecar | `libmruby.flags.mak`, the per-archive record of the archive's file name, the compiler that built it, the flags that compiler was given, and the libraries it needs linked |
| configured integer width | the bit width of mruby's integer the bindings a build uses declare — 32 or 64; mruby decides it from the archive's flags and the target, and the documentation bindings carry the 64-bit width of the upstream default configuration |
| integer-width metadata | the `links` metadata key `defines_mrb_int64` the `beni-sys` build publishes, reaching a direct dependent's build as `DEP_MRUBY_DEFINES_MRB_INT64` — `true` for a 64-bit configured integer width, `false` for a 32-bit one |
| configured float width | the bit width of mruby's float the bindings a build uses declare — 32 or 64; mruby decides it from the archive's flags, and the documentation bindings carry the 64-bit width of the upstream default configuration |
| float-width metadata | the `links` metadata key `defines_mrb_float32` the `beni-sys` build publishes, reaching a direct dependent's build as `DEP_MRUBY_DEFINES_MRB_FLOAT32` — `true` for a 32-bit configured float width, `false` for a 64-bit one |
| debug-hook metadata | `links` key `defines_mrb_debug_hook`, read as `DEP_MRUBY_DEFINES_MRB_DEBUG_HOOK` |
| bigint archive | an archive built with mruby's `mruby-bigint` gem, so an Integer beyond the configured integer width becomes one of the arbitrary-width tag rather than raising |
| bigint metadata | `links` key `defines_mrb_bigint`, read as `DEP_MRUBY_DEFINES_MRB_BIGINT` — `true` for a bigint archive |
| debug hooks | the per-instruction callbacks an archive built with `MRB_USE_DEBUG_HOOK` carries |
| code fetch hook | the debug hook mruby calls before each instruction it runs |
| release metadata | the `links` metadata key `release` the `beni-sys` build publishes, reaching a direct dependent's build as `DEP_MRUBY_RELEASE` — the release series the bindings declare |
| layout check | the compile-time comparison of each type the bindings declare — its size, alignment, and field offsets as Rust lays it out — against the layout binding generation read from the headers for the same target |
| release series | the major and minor number of an mruby release, written `major.minor`, such as `4.1`; the crates hold every patch release of one series to one contract, and "mruby 4.1" in this specification names that series |
| minimum supported mruby release | mruby 4.0 — the oldest release series the crates build against |
| documentation host | the service that renders a published crate's documentation from the registry, without network access or a place to stage an archive; it announces itself to a build script through the `DOCS_RS` environment variable and builds on one platform, `x86_64-unknown-linux-gnu` |
| documentation build | a build the documentation host runs, told by that variable alone: nothing else marks a build as one, and nothing else unmarks it. It renders documentation and never links, so declarations are the whole of what it needs from `beni-sys` |
| documentation bindings | `bindings_docs.rs`, the bindings a documentation build reads in place of a discovered archive's. Generated from an mruby built with the upstream default configuration, and carrying what the generating host decides alongside it — type widths, the form of `va_list`, the constants its headers define. Never hand-written and never tracked by the repository: the published package carries the copy a release generated, and every other copy is generated where it is read |
| lazy value | a value a `Lazy` names, which each interpreter computes once and holds for its own lifetime |
| native type | a Rust type whose values hold no `Value`, so a Rust heap structure of them converts into Ruby: Rust numbers, `bool`, `()`, `String`, `&str`, `CString`, `&CStr`, `char`, `PathBuf`, `&Path`, and an `Option`, `Vec`, map, tuple, or range of native types; a consumer marks its own type as one only when the type holds no `Value` |
| owned type | a type whose values hold nothing the collector can free, so a Rust heap structure may store them past the arena: Rust numbers, `bool`, `String`, `CString`, `char`, `PathBuf`, `Bytes`, a non-zero integer, the payload copy a macro-implemented inline struct converts to, the `Qnil` / `Qtrue` / `Qfalse` handles, whose values are immediate under every boxing, the `Flonum` handle, the `Symbol` handle, an immediate under every boxing that holds its symbol's id alone, and an `Option`, `Vec`, map, tuple, or fixed-length array of owned types; a consumer marks its own type as one only when the type holds no collectable `Value` |
| root | a registration that keeps a value reachable for the collector independently of the arena and of any Ruby reference to it — released when the guard owning it is dropped, or never when registered for the interpreter's lifetime |
| heap region | a caller-owned byte buffer handed to the collector to carve into heap pages, owned by the caller for the process's lifetime and never freed by mruby |
| capability feature | a cargo feature on the `beni` crate carrying a capability mruby keeps in a gem rather than its core — declared by the consumer rather than probed from the archive, enabled by default, and additive, so enabling one only adds surface |
| dependency feature | a cargo feature on the `beni` crate carrying the conversions to a third-party Rust crate's types, disabled by default and additive, so enabling one only adds surface |
| library-internal header | a header mruby stages beside an archive while marking it internal to the library; its declarations are not embedder API, and the typed surface reaches them only under the admission rule |
| admitted internal symbol | a library-internal header's symbol the typed surface carries because no published symbol delivers its capability — admitted one at a time, recorded with its reason, and never re-exported raw |
| declined symbol | public embedder API the typed surface deliberately does not carry, outside the coverage measure and recorded with its reason |
| flag-gated symbol | embedder API a build's ABI lacks because a compile-time flag gates it, outside the coverage measure and recorded with its reason — the gating flag |
