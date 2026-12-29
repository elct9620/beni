# Changelog

## [0.34.0](https://github.com/elct9620/beni/compare/v0.33.0...v0.34.0) (2026-12-29)


### Features

* **beni:** test whether a call still runs a registered method ([489a20f](https://github.com/elct9620/beni/commit/489a20f916c4a4b53413ba51d529e0a35f3c83f3))

## [0.33.0](https://github.com/elct9620/beni/compare/v0.32.0...v0.33.0) (2026-12-27)


### ⚠ BREAKING CHANGES

* **beni:** `RArray::entries` is now `RArray::iter`, and `beni::array::Entries` is now `beni::array::Iter`.
* **vendor:** `Beni::Vendor::UnvendoredChecksum` is now `Beni::Vendor::MissingChecksum`, `MRUBY_SOURCE_PARTS` is now `MRUBY_SUBMODULES`, `MRUBY_SOURCE_PAIRS` is now `MRUBY_SUBMODULE_PAIRS`, and `source_part_pair` is now `submodule_pair`. The Rakefile's `toolchain` declarations are unchanged.

### Features

* **beni:** collect when a Rust allocation finds no memory ([992669e](https://github.com/elct9620/beni/commit/992669e57940a1c6fda9b3f811e7083aa6156fd4))
* **beni:** keep a payload dropped by a failed allocation until its interpreter is used ([8e76b74](https://github.com/elct9620/beni/commit/8e76b7484427002f8f23c9ea81ce0ec051f40b55))
* **beni:** let an error escape an arena scope ([320f9c0](https://github.com/elct9620/beni/commit/320f9c09112498d3270d30a99148d2fdde0893cc))


### Bug Fixes

* **beni:** keep a pair's conversion error past the walk that ends on it ([0eff7ff](https://github.com/elct9620/beni/commit/0eff7ff3cdec53e14218c00c6e6eb7d5db99514c))
* **beni:** keep a payload's Drop from disturbing its collection ([2428c1b](https://github.com/elct9620/beni/commit/2428c1b86a73e66e99b360573574bce0564052d7))
* **beni:** keep the exception of a failed conversion alive ([ce1d9e8](https://github.com/elct9620/beni/commit/ce1d9e84f1fa2e47cbf8c0e29c5875276b5b3a6b))


### Code Refactoring

* **beni:** name the array iterator as Rust collections do ([0230017](https://github.com/elct9620/beni/commit/0230017359ff2f1d03b45ec3be4a4d8536fd8d18))

## [0.32.0](https://github.com/elct9620/beni/compare/v0.31.0...v0.32.0) (2026-12-25)


### ⚠ BREAKING CHANGES

* **vendor:** `Beni::Vendor::Toolchain` is now `Beni::Vendor::Dependency`, and `Beni::Vendor::TOOLCHAIN_FACTORIES` is now `Beni::Vendor::DEPENDENCY_FACTORIES`. The Rakefile's `toolchain "wasi-sdk"` is unchanged.
* **beni:** `TypedData::mark_carriers` and `InlineStruct::mark_carriers` are now `register_classes`.
* **beni:** `ArenaScope::keep` is now `ArenaScope::escape`.

### Features

* **beni:** let a value escape an arena scope by that name ([68c2c45](https://github.com/elct9620/beni/commit/68c2c456c1400015463b2519de723ffda3b73724))
* **beni:** register a type's classes and call its instances data objects ([c8ca3e9](https://github.com/elct9620/beni/commit/c8ca3e906a4d2b1b5ceadfe7aa28c3ac96447765))
* **vendor:** declare vendored components as dependencies ([a628558](https://github.com/elct9620/beni/commit/a6285588c769abbc75ef467599ca2e6ace535823))


### Bug Fixes

* **beni:** root any number of BoxValue guards before mruby 4.1 ([efcb3ef](https://github.com/elct9620/beni/commit/efcb3ef73a2b0581a5f9f4d15c00525e52b9143e))


### Performance Improvements

* **beni:** rewrite the root table's slots without a protect frame ([314210e](https://github.com/elct9620/beni/commit/314210efcc754203ea36c617b42763e01d33d4fb))

## [0.31.0](https://github.com/elct9620/beni/compare/v0.30.0...v0.31.0) (2026-12-19)


### Features

* **dsl:** take one checksum per build platform in a toolchain definition ([e6c5956](https://github.com/elct9620/beni/commit/e6c5956f5a7382e8f0d85e4743da1e240acb03d5))


### Bug Fixes

* **vendor:** stage prism for every release of a series it vendors ([7313244](https://github.com/elct9620/beni/commit/73132442e40f9dd78a4421d25fa9ef097ca27d1e))

## [0.30.0](https://github.com/elct9620/beni/compare/v0.29.0...v0.30.0) (2026-12-09)


### Features

* **beni:** read whether exit raised an exception and its status ([f389848](https://github.com/elct9620/beni/commit/f38984838cd47285dfc6bace02db535e2a2fdf50))


### Bug Fixes

* **beni-sys:** read an exit status against any archive's symbol table ([250d668](https://github.com/elct9620/beni/commit/250d6685165f6021679426ca9a82c446cd1f9e1a))
* **beni-sys:** refuse a native build against another target's archive ([f1ab1b1](https://github.com/elct9620/beni/commit/f1ab1b1168230e725c9082cb0f42bc147f310fb2))

## [0.29.0](https://github.com/elct9620/beni/compare/v0.28.0...v0.29.0) (2026-12-06)


### ⚠ BREAKING CHANGES

* **beni:** Mrb::class_defined(name) becomes mrb.class_object().const_defined(&mrb, name), and
* **beni:** ReprValue::any_to_s returns Result<RString, Error>.
* **beni:** Numeric::add, sub, and mul take T: Numeric and answer Result<U, Error> with U: TryConvert; pass a numeric handle and name the result type (Value for the previous answer).
* **beni:** on mruby 4.0, Mrb::gc_register_mark_object returns Result<(), Error>; handle or propagate it.
* **beni:** Mrb::intern_static takes &'static CStr instead of &'static [u8]; write c"name" where b"name" was passed.
* **beni:** RString::cmp(other) is replaced by Ord. Compare with a < b or Ord::cmp(&a, &b); a.cmp(&b) resolves to ReprValue::cmp, Ruby's <=>, when the prelude is imported.
* **beni:** RString::cmp and Range::excl no longer take &Mrb, and
* **beni:** RHash::contains_key is renamed RHash::has_key.
* **beni:** add, sub, and mul moved from ReprValue to Numeric. Convert the receiver to a numeric handle (Integer, Float, NumericValue) before calling them.
* **beni:** define_module_function is no longer on the Module trait. Call it on an RModule; a class registers a singleton method instead.
* **beni:** Mrb::clear_error is removed. After a raw beni::sys call that leaves an exception pending, call beni::sys::mrb_clear_error.
* **beni:** Mrb::pending_exc is no longer public. Use the Err a typed operation answers, or read (*mrb.as_ptr()).exc through beni::sys.
* **beni:** Mrb::set_pending_exc is removed. Return the exception as Err(Error::Exception(..)) from a method body, or write the slot through beni::sys where a raw bridge must.
* **beni:** take a string parse's badcheck as mruby's signature does
* **beni:** ivar_remove names the type it converts into (ivar_remove::<_, Value> keeps the old answer), and splice no longer returns the receiver.
* **beni:** Ccontext::compile is now Ccontext::generate_code, the name mrb_generate_code gives it.
* **beni:** method!(f, req, opt) and method!(f, req, &) are gone, along with MethodDef::new_with_opt and new_with_block. Register at arity -1 and read optionals or the block through scan_args, or read the block through Mrb::block_proc. MethodAny is now MethodCAry, magnus's name.
* **beni:** the Rust scalars, String, Vec<u8>, and Option no longer implement FromValue. Convert them through TryConvert (`i32::try_convert(value, &mrb)`); read a String's owned bytes through RString::to_bytes (the `bytes` feature) or a copy of as_slice, as in magnus.
* **beni:** Range::beg_len takes no truncation flag and returns Result<(usize, usize), Error>; RangeBegLen is gone. load_nstring and load_irep are generic over the result type: annotate `::<Value>` where inference has nothing to go on.
* **beni:** str_new, str_from_c_str, str_buf_new, ary_new_capa, ary_new_from_values, hash_new_capa, assoc_new, RString::plus, and RHash::keys/values return Result. Text, paths, Bytes, Option, tuples, Vec, and maps implement TryIntoValue instead of IntoValue; bound a generic on TryIntoValue and call try_into_value. ArgList:: into_arg_list_with, IntoRString::into_r_string, and Mrb::fiber_yield return Result. RHash::foreach refuses a hash of more than 65536 pairs.
* **vendor:** the default mruby version is 4.0.0. Declare `version "4.1.0"` to keep building 4.1.
* **beni:** name string parses after their C functions and answer Integer
* **beni:** rename Mrb::clear_exc to clear_error after mrb_clear_error
* **beni:** intern a C string or a String value through its own key
* **beni:** release a root through BoxValue, mruby 4.1's counted registry
* **vendor:** the default mruby version is 4.1.0. Declare `version "4.0.0"` to keep building 4.0.

### Features

* **beni:** add function! and give method! magnus's arities ([a192635](https://github.com/elct9620/beni/commit/a192635b2dc769d1f8be40ebf390103a0c0be1e8))
* **beni:** add magnus's typed_data helpers, IntoError, and check_arity ([7a00fc7](https://github.com/elct9620/beni/commit/7a00fc76c73ef2919438df959058f29c4a476d98))
* **beni:** align beg_len, inspect, and the loads with magnus ([a5ad715](https://github.com/elct9620/beni/commit/a5ad7150cb71fd313cb78bd5eb29dd5620ea31f1))
* **beni:** answer a default render past the string length limit as Err ([7e50bc4](https://github.com/elct9620/beni/commit/7e50bc47248b0c5db3907076aa283122dfa08e84))
* **beni:** answer a refused root from gc_register_mark_object on mruby 4.0 ([7954d47](https://github.com/elct9620/beni/commit/7954d4711befdf3383e46d316f28b822d0ff524d))
* **beni:** carry the arithmetic on a Numeric trait ([81eb6c0](https://github.com/elct9620/beni/commit/81eb6c0f66cd7bb0380cc7208d87393905e1e609))
* **beni:** convert ivar_remove and splice as their siblings do ([70a725d](https://github.com/elct9620/beni/commit/70a725dcb3fd2564aaa77576bc32fce1c453b46a))
* **beni:** define a virtual global on mruby 4.1 ([500c6ab](https://github.com/elct9620/beni/commit/500c6ab77d346be9058d43df23c96927d46a76f4))
* **beni:** give define_module_function to modules alone ([2fcf380](https://github.com/elct9620/beni/commit/2fcf380a9cf59953c2c601a25fbe103d14bab04d))
* **beni:** hand mruby 4.1's collector to the embedder's steps ([501d179](https://github.com/elct9620/beni/commit/501d179bb16506e93ebd976f09704c96318d4a3b))
* **beni:** intern a C string or a String value through its own key ([23c5886](https://github.com/elct9620/beni/commit/23c588619df6cdc564ce7e3f80255114568c535b))
* **beni:** keep FromValue to the handle downcasts ([a6c2896](https://github.com/elct9620/beni/commit/a6c28961ff6904ba13799b69931ac603a2e34cd8))
* **beni:** keep the pending-exception read inside the crate ([5a0de41](https://github.com/elct9620/beni/commit/5a0de41b2b700228e68e4b48fab085d82499beaa))
* **beni:** leave clearing the pending exception to the raw bindings ([9db143b](https://github.com/elct9620/beni/commit/9db143b60ef31aa4e76a5632f7fb9f309f236e06))
* **beni:** let is_equal take any handle as its siblings do ([33ecf5c](https://github.com/elct9620/beni/commit/33ecf5ccf4bf34ac00b07b5930a95074e545941c))
* **beni:** name string parses after their C functions and answer Integer ([b5c4ea6](https://github.com/elct9620/beni/commit/b5c4ea6d437b7d89f717e74bd3c8276ba3f494f9))
* **beni:** name the hash key test has_key after Ruby's Hash#has_key? ([60df36c](https://github.com/elct9620/beni/commit/60df36c9f54678a47f97fe2749e090dc2c7a250e))
* **beni:** order strings through Ord ([546bc00](https://github.com/elct9620/beni/commit/546bc005b86cc74a58e8fcb07822452849adfeaa))
* **beni:** read string order, string equality, and excl without an interpreter ([a8f8269](https://github.com/elct9620/beni/commit/a8f8269c1490b4d048ad244a910a8fa59c2b08a7))
* **beni:** release a root through BoxValue, mruby 4.1's counted registry ([ea09382](https://github.com/elct9620/beni/commit/ea09382dc3f6ffca769f0f1fd911ca8e7cba2765))
* **beni:** rename Mrb::clear_exc to clear_error after mrb_clear_error ([5490dc2](https://github.com/elct9620/beni/commit/5490dc27c71584f49966fdcafe99d75fb953316c))
* **beni:** stop writing the pending exception from the typed surface ([a9378dc](https://github.com/elct9620/beni/commit/a9378dc6a1c9a851f27217d4d858e563f30e6eba))
* **beni:** surface mruby's length limits as Err ([7697e01](https://github.com/elct9620/beni/commit/7697e01fea2d790ef56a287fd44989faa66d52b2))
* **beni:** take a Numeric and answer a TryConvert from Numeric arithmetic ([db8914d](https://github.com/elct9620/beni/commit/db8914df58da841cb50d87137ccb47ff42c44f85))
* **beni:** take a static C string in Mrb::intern_static ([ca5a426](https://github.com/elct9620/beni/commit/ca5a426e971420c4ff190e50c5b6b622f9feee04))
* **beni:** take a string parse's badcheck as mruby's signature does ([b6be7fa](https://github.com/elct9620/beni/commit/b6be7fa4c74fd9ee5f7205f664e2b8a8ae00a7a3))
* **beni:** take mruby 4.1's scheduler step through Mrb::gc_step ([2ebfa50](https://github.com/elct9620/beni/commit/2ebfa50f7d6e6e14d11f6bb64a988204847c33e6))
* **beni:** test constant presence through const_defined alone ([31669bc](https://github.com/elct9620/beni/commit/31669bc4a3fda6f30c06c3fd908d7a24a6164153))
* **beni:** yield to the current call's block from Mrb ([733fafc](https://github.com/elct9620/beni/commit/733fafcf09dbb61f7f5a4c2340a206b6c763c73b))
* **vendor:** default to mruby 4.0.0 until 4.1 settles ([fdd08b2](https://github.com/elct9620/beni/commit/fdd08b216e42296fcc52983d569108c16b119a85))
* **vendor:** default to mruby 4.1.0 with its Prism source built in ([e23e11c](https://github.com/elct9620/beni/commit/e23e11c9592b9462a088762fdba2d904f8d0dd69))


### Bug Fixes

* **beni:** answer a number against NaN as unordered on mruby 4.0 ([a22d6be](https://github.com/elct9620/beni/commit/a22d6bea6487ba1d8d5b7a538c6c75d6e5d62db1))
* **beni:** answer an overflowed resize length in mruby's own words ([6defa47](https://github.com/elct9620/beni/commit/6defa477e8e3bcdc159aafd0f1432f3a0707ca7f))
* **beni:** answer as mruby 4.0's own C functions on mruby 4.0 ([f7c2e4d](https://github.com/elct9620/beni/commit/f7c2e4d6c062302f00675f9323ff4a6d6e4ef065))
* **beni:** build to_c_string's CString from a copy of the bytes ([4472666](https://github.com/elct9620/beni/commit/447266618a4b26450c35f70e742aca9cb00ade3e))
* **beni:** catch a virtual global getter's raise on read ([7d0195f](https://github.com/elct9620/beni/commit/7d0195f6a273548457c009855a447eea66252d3a))
* **beni:** catch the raises mruby 4.1 adds to gv_set and compile ([ecf0110](https://github.com/elct9620/beni/commit/ecf0110c0b49e03f7e52ecffb7de380870705c24))
* **beni:** copy a frame's file name out instead of lending it ([cec4f73](https://github.com/elct9620/beni/commit/cec4f73fb348995893eea4c5080dbeeee892bad8))
* **beni:** hold each array RArray::join enters on mruby 4.1 ([095d767](https://github.com/elct9620/beni/commit/095d76750f91811494e8fefe042ba2c0648a2ae3))
* **beni:** refuse a cat length mruby 4.0's integer cannot hold ([a0e454a](https://github.com/elct9620/beni/commit/a0e454a0879c1bdecd81a6be215005b85b7955ba))
* **beni:** refuse a frozen receiver's no-op writes before mruby 4.1 ([842230b](https://github.com/elct9620/beni/commit/842230be435d2680a9655da96fc1c38640846045))
* **beni:** refuse a hash capacity whose entry table would wrap size_t ([9a7619c](https://github.com/elct9620/beni/commit/9a7619c64c096bc393cb94bed0ba36d990e2f34b))
* **beni:** refuse a String sum past mruby's integer before mrb_str_plus ([5743ca2](https://github.com/elct9620/beni/commit/5743ca240bdee8973b849ab18c338115f0d0d4bb))
* **beni:** refuse an empty concat to a frozen string on mruby 4.0 ([476e754](https://github.com/elct9620/beni/commit/476e754157226ed3e9b755d90e58cff9c979b435))
* **beni:** refuse the most negative parse base before mruby 4.0 negates it ([6537ee6](https://github.com/elct9620/beni/commit/6537ee63c87cf3043b466ec02c6710ce5384c900))
* **beni:** state how long a symbol lives on each mruby release ([e08e410](https://github.com/elct9620/beni/commit/e08e410f7953322f7c4126c74327f1b30b376fdb))
* **beni:** step the collector on mruby 4.1 whoever drives collection ([4f43f3c](https://github.com/elct9620/beni/commit/4f43f3cc3a79c0532fd4eefab38d6227d62d3e5c))
* **beni:** zero-fill the bytes RString::resize grows ([6d36119](https://github.com/elct9620/beni/commit/6d36119b5eff032567183bc00bd4512802f759a8))


### Performance Improvements

* **beni:** protect gv_set and compile only where mruby 4.1 raises ([8760146](https://github.com/elct9620/beni/commit/8760146327703fdbaf46c1645e055212ace36968))

## [0.28.0](https://github.com/elct9620/beni/compare/v0.27.0...v0.28.0) (2026-11-29)


### ⚠ BREAKING CHANGES

* **beni:** `Ccontext::new` takes only the interpreter. A caller that passed a filename sets it on the context: `let mut cxt = Ccontext::new(&mrb)?; cxt.filename(c"main.rb");`

### Features

* **beni:** create a compile context without a filename, set through Ccontext::filename ([ceb4317](https://github.com/elct9620/beni/commit/ceb4317e959a999ff01f3fefc807be6666273a39))
* **beni:** identify a frame's code through DebugInspector::frame_iseq_get ([91ede11](https://github.com/elct9620/beni/commit/91ede11292bd75e07c5a6edd2cf05af17850dd27))
* **beni:** tell the root fiber apart through DebugInspector::is_root_fiber ([f7adfd2](https://github.com/elct9620/beni/commit/f7adfd2c3adb148b3b02fbb1f27336cb0be9f977))


### Bug Fixes

* **beni:** keep the hook trampoline free of cleanup pads on MSVC ([3d47749](https://github.com/elct9620/beni/commit/3d477496ee37d626b67bd88f3fd9aee4d2864b63))
* **beni:** parse inside a protected frame so a too-long filename is an Err ([258fe0c](https://github.com/elct9620/beni/commit/258fe0c4f4858e8e5f65d466558591ab35d1bc19))


### Performance Improvements

* **beni:** lend a debug read the file names the symbol table keeps ([e3a8a87](https://github.com/elct9620/beni/commit/e3a8a8773847a598c8e6fc917b4f9668a1d21ba6))
* **beni:** step a hook's frame into its instruction only to raise ([edb105c](https://github.com/elct9620/beni/commit/edb105cba147dc30a4d998bfdef43bb824753117))

## [0.27.0](https://github.com/elct9620/beni/compare/v0.26.0...v0.27.0) (2026-11-11)


### Features

* **beni-sys:** link a wasm32 archive for the WASI target it was built for ([8fca530](https://github.com/elct9620/beni/commit/8fca5307a20e68bf2f484522c6c09f2c104a05eb))
* **wasi:** take the WASI target and keep mruby's own wasi toolchain ([fde5584](https://github.com/elct9620/beni/commit/fde5584ff9a6f88190e4f549c1a1e62927733796))


### Bug Fixes

* **tasks:** hand the ABI legs' wasi builds the wasi-sdk root beni:build does ([77a628d](https://github.com/elct9620/beni/commit/77a628d3699759d619944fa04ff56267912d0a00))


### Performance Improvements

* **build:** run mruby's rake with parallel compiles ([0089cee](https://github.com/elct9620/beni/commit/0089ceeab292fc9a7b77854559f3397ad061a3ac))


### Reverts

* run mruby's rake without parallel compiles ([dce48d5](https://github.com/elct9620/beni/commit/dce48d5615b8823f0af4075065eae208ddf74c68))

## [0.26.0](https://github.com/elct9620/beni/compare/v0.25.0...v0.26.0) (2026-11-06)


### ⚠ BREAKING CHANGES

* **beni:** `RString::as_bytes` is renamed `as_slice`; `ReprValue::freeze` returns `()` instead of the receiver; `RArray::join` takes an `IntoRString` separator, so `Some(sep)` becomes `sep` and `None` becomes `""`.

### Features

* **beni:** read frames in every build, as magnus's DebugInspector does ([7a3b01d](https://github.com/elct9620/beni/commit/7a3b01d6b44ee3cf861d3282f5c2aad1097b9c77))
* **beni:** take a join separator through IntoRString and read string bytes as as_slice ([0c2f6bd](https://github.com/elct9620/beni/commit/0c2f6bd540d1782af15e0e8a906401acb450b685))


### Bug Fixes

* **beni:** accept only an initialized Range into the Range handle ([85a3005](https://github.com/elct9620/beni/commit/85a3005107f8a0fd9a53401afdd36ddde5dc2445))
* **beni:** copy a file name out before the next name read rewrites it ([aadf0b0](https://github.com/elct9620/beni/commit/aadf0b01a3d7ae8a9d54051885fe6fd4363b854e))
* **beni:** find no frames when the inspector opens with no Ruby call running ([11b6f87](https://github.com/elct9620/beni/commit/11b6f8708b0007cc64c7faf5a3a6a26ca0113f65))
* **beni:** read a String allocated without content as no bytes ([822a9f1](https://github.com/elct9620/beni/commit/822a9f17423e1cb340cd8ed090c6e12394f037b5))
* **gemspec:** leave the cloud bootstrap and the steep patch out of the package ([c6b5a12](https://github.com/elct9620/beni/commit/c6b5a12d2d40a050831d3cdd0a5d6edc10a4836d))
* **tasks:** clean every build tree and staged toolchain, not only the declared ones ([ca0b8d6](https://github.com/elct9620/beni/commit/ca0b8d62ec86caf19d4ed9234a9eb2cc56956894))
* **tasks:** stage and read the archive from one vendor tree ([5346e9c](https://github.com/elct9620/beni/commit/5346e9cfec90405f1391a9ac2ca44a03f2c91b49))
* **vendor:** leave no partial download behind when a fetch fails ([4bf2af3](https://github.com/elct9620/beni/commit/4bf2af3cdcb85b798d23dfa1e5e50613d8e9dc39))
* **vendor:** refuse a missing platform checksum at setup and drop a tarball that fails verification ([e3ca724](https://github.com/elct9620/beni/commit/e3ca724128f172ab607e0f9b3d5ffb95f45c6c22))

## [0.25.0](https://github.com/elct9620/beni/compare/v0.24.0...v0.25.0) (2026-10-22)


### ⚠ BREAKING CHANGES

* **beni:** Symbol::to_str is removed; call to_r_string, which answers a Result.
* **beni:** the calls take an ArgList and name their result type. &[] becomes (), &[a, b] becomes [a, b] or (a, b), &vec becomes vec.as_slice(), and funcall::<_, _, Value> keeps the untyped result.
* **beni:** RArray::entry / pop / shift, RHash::delete, and Mrb::gv_get name their result type (entry::<Value> to keep the untyped read; entry and gv_get now return Result); Symbol::new takes AsRef<str> instead of &CStr.
* **beni:** Id::name / name_bytes / dump and Symbol::name / name_bytes / dump return Result instead of Option.
* **beni:** Mrb::load_string(bytes) is now Mrb::eval::<T>(str); name Value as T to keep the untyped result.
* **beni:** Mrb::sym_name(id), sym_name_len(id), and sym_dump(id) are now id.name(mrb), id.name_bytes(mrb), and id.dump(mrb).
* **beni:** Range::begin is now beg and Range::is_exclusive is now excl; beg and end take a TryConvert target and return a Result.
* **beni:** RString::cat_str is now RString::buf_append.
* **beni:** Module::alias_method is now Module::define_alias.
* **beni:** Mrb::str_new_capa is now Mrb::str_buf_new.
* **beni:** Mrb::full_gc is now Mrb::gc_start.
* **beni:** RHash::set, get, and fetch are now aset, aref, and lookup2; aref and lookup2 name their result type.
* **beni:** Mrb::object_class is now Mrb::class_object.

### Features

* **beni-sys:** publish whether the archive is a bigint archive ([661f79f](https://github.com/elct9620/beni/commit/661f79f819b00a6bbc8f7bab3c4148194578cf88))
* **beni:** alias a method through magnus's define_alias ([2d1711a](https://github.com/elct9620/beni/commit/2d1711ab5464b00e321990613f4041228216e752))
* **beni:** answer a typed payload as a raw pointer through as_ptr ([d79dc03](https://github.com/elct9620/beni/commit/d79dc03d5d1bbde8ca28d912c42a4423271beebf))
* **beni:** append one string to another through magnus's buf_append ([3cb74d0](https://github.com/elct9620/beni/commit/3cb74d078518bc8e689350f350bfdb82ab804082))
* **beni:** build a string with capacity through magnus's str_buf_new ([b2010ec](https://github.com/elct9620/beni/commit/b2010ecab203698dbd89ee40c12a2567b3fbac19))
* **beni:** build an Integer from every Rust integer a bigint archive holds ([9d99fee](https://github.com/elct9620/beni/commit/9d99fee2478daf754b4879e83788d2f9207b158a))
* **beni:** convert any Numeric through magnus's NumericValue ([de4d310](https://github.com/elct9620/beni/commit/de4d310ba51a9b565789ad27a7a665622a3df599))
* **beni:** convert nil, true, false, and Symbol handles into heap collections ([6b7cdd9](https://github.com/elct9620/beni/commit/6b7cdd9268711fae3368e2ffbc28907f3b891a68))
* **beni:** convert Rust text, paths, and collections into Ruby values ([de4a50c](https://github.com/elct9620/beni/commit/de4a50c29e925f4e9349144af007c1e951264a8b))
* **beni:** convert Time, IO, and Enumerator instances as magnus does ([550a918](https://github.com/elct9620/beni/commit/550a918592923a877255fd80a1c48de442dd23a2))
* **beni:** evaluate Ruby source through magnus's eval ([7b3c1ad](https://github.com/elct9620/beni/commit/7b3c1ad85e08abcb74f08f600c95c67733984946))
* **beni:** pass call arguments through magnus's ArgList ([cad0366](https://github.com/elct9620/beni/commit/cad0366b7655347b8bc50d22e571bede07467de1))
* **beni:** read a range's bounds through magnus's beg, end, and excl ([3a9d0d5](https://github.com/elct9620/beni/commit/3a9d0d5ed3fc738e178066127bfa5caa9c0ce53f))
* **beni:** read an id's name on the Id, as magnus places it ([17f02ce](https://github.com/elct9620/beni/commit/17f02cec134acf5faacd9e6f921fc763634cf626))
* **beni:** read an Integer into every Rust integer its range holds ([500aad5](https://github.com/elct9620/beni/commit/500aad51f09b4d31d05818bd49f996551b00819b))
* **beni:** read and assign hash entries through magnus's names ([f10988a](https://github.com/elct9620/beni/commit/f10988a24182b1dd750fb21b55d250ee4f35636f))
* **beni:** read symbol names fallibly, as magnus's Id::name does ([d518990](https://github.com/elct9620/beni/commit/d51899043bd09a42037579aef69345ca9054a7d2))
* **beni:** read the core classes and define global functions as magnus does ([ba02a08](https://github.com/elct9620/beni/commit/ba02a08391035f411ede26f65de0a006ed3790e5))
* **beni:** render a symbol's name through ReprValue::to_r_string ([657aa6e](https://github.com/elct9620/beni/commit/657aa6ec61de77a57de13344c757ed6c1bd55a68))
* **beni:** run a full collection through magnus's gc_start ([5fc51c9](https://github.com/elct9620/beni/commit/5fc51c9cc7d26a3c9ecdd1e650472a70d0aa6675))
* **beni:** tell a Fixnum from an RBignum, as magnus does ([ec6c247](https://github.com/elct9620/beni/commit/ec6c247bf1ac133e49bd7a9c6d81711e5a52e2d9))
* **beni:** tell a word-carried Float from an allocated one, as magnus does ([0008c9a](https://github.com/elct9620/beni/commit/0008c9a27b0d2adb9a389d14c9965c0c0b551cc2))
* **beni:** type container and global access through magnus's signatures ([c2f62fd](https://github.com/elct9620/beni/commit/c2f62fd9073720f546df0207780e8e3bec40a3e1))


### Bug Fixes

* **beni:** name a non-UTF-8 class lossily when refusing its redefinition ([534368e](https://github.com/elct9620/beni/commit/534368ee0fa4137f528fc05b2a9e154da4aa5ef7))
* **beni:** read a parsed integer through its tag ([320ee04](https://github.com/elct9620/beni/commit/320ee0443bf27dd0889e9b2b8042df7744b7d087))
* **beni:** read class names and renders lossily, as magnus does ([b73b4d5](https://github.com/elct9620/beni/commit/b73b4d50dd98fb4ef615a40df795636a3191cdd4))

## [0.24.0](https://github.com/elct9620/beni/compare/v0.23.1...v0.24.0) (2026-10-22)


### ⚠ BREAKING CHANGES

* **beni:** an instance-variable key without `@` on a plain object now surfaces a NameError, its presence test answers false, and the iteration no longer visits it. Keep such state in a TypedData payload, or reach it through `beni::sys`.
* **beni:** a class-variable or constant key Ruby could not write there — no `@@`, a lowercase or `__x__` constant — now surfaces a NameError, and its predicate answers false. A global key without `$` now names the `$`-prefixed global; reach a `$`-less global through
* **beni:** `Mrb::gc_register_forever(v)` is now
* **beni:** `Value` and every typed handle are no longer `Send` or `Sync`; a handle held across threads, such as in user data or a `TypedData` payload, is stored as an `Opaque` and unwrapped with

### Features

* **beni-sys:** bind debug.h and publish whether the archive carries the debug hooks ([610384a](https://github.com/elct9620/beni/commit/610384a2c531ba95ff4731ca6c5ca55034295f8a))
* **beni-sys:** check the bindings' layouts behind bindgen-layout-tests ([a753565](https://github.com/elct9620/beni/commit/a7535658b53228fd0fb781193215a8844e10c847))
* **beni-sys:** make the all-zero mrb_value nil under either admitted boxing ([843da49](https://github.com/elct9620/beni/commit/843da49009091b92fb9a0e6d0039b400e69fcf8e))
* **beni-sys:** read the type tag and the integer through boxing-agnostic shims ([125ad6e](https://github.com/elct9620/beni/commit/125ad6e5f949cca76b720fd392878b107fb0f22a))
* **beni-sys:** refuse an archive boxed other than word or no boxing ([5590d33](https://github.com/elct9620/beni/commit/5590d33a8fc5da5f93c32321b93d6aba7e5ad477))
* **beni-sys:** step out of a proc's scope and read an environment's length ([4d07150](https://github.com/elct9620/beni/commit/4d07150822f09ed45f982c42e7ba9ae53d3a1e66))
* **beni:** add debug hooks a debugger drives breakpoints from ([0f05132](https://github.com/elct9620/beni/commit/0f05132d39d79b7038d5737c879e0dbc5cb40bec))
* **beni:** copy the hook's views and read them by value, as magnus does ([f948a5e](https://github.com/elct9620/beni/commit/f948a5e19082486f33f8691f6da302b8687ac93e))
* **beni:** keep handles on their thread and carry them in an Opaque ([13b1952](https://github.com/elct9620/beni/commit/13b19525e4d9f9824439127db3f76d7eea4c896f))
* **beni:** name the never-released root gc_register_mark_object ([7df23d6](https://github.com/elct9620/beni/commit/7df23d6d7d7b9b71f9880f74d848efa24bea7581))
* **beni:** read a frame's self and defining class, and inspect from Rust ([c9c945e](https://github.com/elct9620/beni/commit/c9c945e0b0d6af1fbbaa42774138a0c0e13803e4))
* **beni:** read values under no boxing as under word boxing ([38be9e6](https://github.com/elct9620/beni/commit/38be9e6384934c0dea817c8d6bec226fd6d77f57))
* **beni:** refuse class-variable and constant names Ruby cannot write ([fe8a34e](https://github.com/elct9620/beni/commit/fe8a34ea72927aa8cbac9b3b79f5c7b602986513))
* **beni:** refuse instance-variable names Ruby cannot write, except on data carriers ([be8c040](https://github.com/elct9620/beni/commit/be8c040234c2156b02425ca91a497a30330856a2))
* **tasks:** expect archive-gated surface in its own drift net body ([97af298](https://github.com/elct9620/beni/commit/97af298b7f46342484c544a949b73f41693d4ed9))


### Bug Fixes

* **beni-macros:** fully qualify the panic a derived carrier read raises ([1355f22](https://github.com/elct9620/beni/commit/1355f228560dc49cf0da14992c5b4bf7cfd15b1e))
* **beni-macros:** leave the fallback arm out when every variant names a class ([52de4e2](https://github.com/elct9620/beni/commit/52de4e2a6b5b90fd3c53a07f58bda6181aa0e0fd))
* **beni-sys:** fence a header example past any fence it holds ([5455f52](https://github.com/elct9620/beni/commit/5455f523e7e2ee190f2672d4e8a8fac13b3b3d91))
* **beni:** bound an enclosing scope's locals by its environment less self ([b7bc20a](https://github.com/elct9620/beni/commit/b7bc20a416de61a858a3f12fab8f6ef76d970e91))
* **beni:** end arena scopes in any order without re-protecting released slots ([d44b921](https://github.com/elct9620/beni/commit/d44b9216541babb93e2a40776fa419f8a40dd923))
* **beni:** hand every beni:build to mruby's rake ([06c274f](https://github.com/elct9620/beni/commit/06c274f98c01463e62fe4997e5dabb681965a812))
* **beni:** hide the typed surface's own arrays from ObjectSpace ([076779f](https://github.com/elct9620/beni/commit/076779fc649d7f1f917c75fb29689e1e3b2b7486))
* **beni:** hold what an inspector opened from Rust reads ([5afd1e0](https://github.com/elct9620/beni/commit/5afd1e047c25e907a8386c0781936429af4a4f34))
* **beni:** list a frame's local variables as mruby's local_variables does ([ebb1c26](https://github.com/elct9620/beni/commit/ebb1c26267d77b13ac42ca727c0673d79f1ee43d))
* **beni:** raise from the code fetch hook through the method bridges' path ([4ec8586](https://github.com/elct9620/beni/commit/4ec8586e39151df778a59c6869c8e6308ef65aa8))
* **beni:** read the running frame's line at the instruction the hook runs before ([ca20bed](https://github.com/elct9620/beni/commit/ca20bedf5d3047d549ff4758ceb98e7c030da6b3))
* **beni:** refuse a carrier path segment Ruby could not write as a constant ([df16fa3](https://github.com/elct9620/beni/commit/df16fa3cd0d0d1ead797deb742fcab3f05576c8b))
* **tasks:** clear a shell's MRUBY_LIB_DIR for the host legs ([89d2958](https://github.com/elct9620/beni/commit/89d2958568f8cf7f8de0eb62613cf8122360c96c))
* **tasks:** hand the float32 leg its build env as a hash ([50819dd](https://github.com/elct9620/beni/commit/50819ddd6718ec9b05c4f02cbfbe690e93d58089))
* **tasks:** read every gate axis and leave build-specific net bodies unread ([bfb6d00](https://github.com/elct9620/beni/commit/bfb6d000c27e6a5a574248d6168bb0ec6349c468))


### Performance Improvements

* **beni:** end an arena scope in one crossing ([7ace894](https://github.com/elct9620/beni/commit/7ace89469360abac032797f5c70973e922b9bd54))
* **beni:** read the lazy-value record through the interpreter's slot ([f1135b0](https://github.com/elct9620/beni/commit/f1135b024c79a3e6af9f6172090b2ceafdb239b0))

## [0.23.1](https://github.com/elct9620/beni/compare/v0.23.0...v0.23.1) (2026-10-13)


### Bug Fixes

* **beni-sys:** declare mruby's functions to unwind under the unwind strategy ([b42faee](https://github.com/elct9620/beni/commit/b42faee83bd95733864512efcd74fac848993bdb))

## [0.23.0](https://github.com/elct9620/beni/compare/v0.22.1...v0.23.0) (2026-10-12)


### ⚠ BREAKING CHANGES

* **beni:** Mrb::load_bytecode is renamed Mrb::load_irep and is now an unsafe fn; callers wrap it in unsafe and vouch that the blob is the unmodified output of Proc::dump or mruby's compiler from the same mruby release.
* **beni:** ReprValue::to_r_string returns Result<RString, Error>; call .as_value() where a Value is still wanted.

### Features

* **beni:** answer ReprValue::to_r_string with an RString ([d4703cc](https://github.com/elct9620/beni/commit/d4703cc7b6bf2f2377e51ff4cf700e3faf374452))
* **beni:** read bytecode without running it, behind an unsafe trust contract ([d1e2e36](https://github.com/elct9620/beni/commit/d1e2e36c3c6bf364aa848f704a27667c3d8c2570))


### Bug Fixes

* **beni:** run loaded and compiled programs at the top level from inside a method ([c4cb50a](https://github.com/elct9620/beni/commit/c4cb50a186f14c477aabf26145fc9a5c520f58cb))

## [0.22.1](https://github.com/elct9620/beni/compare/v0.22.0...v0.22.1) (2026-10-09)


### Bug Fixes

* **beni:** name a mismatched value by mruby's own immediate test ([a86dd77](https://github.com/elct9620/beni/commit/a86dd77ec29fce3b70ff95cab7b32ef7e9dc8a75))

## [0.22.0](https://github.com/elct9620/beni/compare/v0.21.0...v0.22.0) (2026-10-08)


### ⚠ BREAKING CHANGES

* **beni:** `Mrb::class_new` is `Class::new(mrb, superclass)`; `RClass::new_instance`, `RClass::undef_default_alloc_func`, and `ExceptionClass::as_r_class` move onto the `Class` trait, in the prelude; `Module::name` becomes `Class::name`, so a module handle reads its path instead.

### Features

* **beni-sys:** publish the mruby release the bindings declare ([66c6abc](https://github.com/elct9620/beni/commit/66c6abc997d6c6770ccb7ab8ce320b2610482332))
* **beni-sys:** read the keyword flag mruby 4.1 keeps in call info ([1c7244b](https://github.com/elct9620/beni/commit/1c7244b1eb93e69832a7afb673e42db4d670a6ee))
* **beni-sys:** read whether a class's default allocator is undefined ([420bebe](https://github.com/elct9620/beni/commit/420bebe3893336c120c87c5165a2ba6289e0b7b4))
* **beni:** allocate a class's instance without running initialize ([8f094bc](https://github.com/elct9620/beni/commit/8f094bc2b549b44c3b240f457d175a828234fd51))
* **beni:** carry class-only operations on a Class trait ([2a3077e](https://github.com/elct9620/beni/commit/2a3077e15801c75562ebffb8dd4599f49c863e95))
* **beni:** derive release cfgs from the published mruby release ([0333594](https://github.com/elct9620/beni/commit/033359457c6691f81e05b1c69248ae80896a6676))
* **beni:** read a class's superclass ([104404d](https://github.com/elct9620/beni/commit/104404df0414496822452f5454b627e022e788f7))
* **vendor:** stage Prism into the mruby source from a prism definition ([e7ccace](https://github.com/elct9620/beni/commit/e7ccace631a836d40d5a3fa2977d6cb57eb3cb42))


### Bug Fixes

* **beni:** end a hash walk whose visit changes the pair count ([90c5034](https://github.com/elct9620/beni/commit/90c5034053f41f6002a1e12cf71b98e17331ddf6))
* **beni:** release a hash walk's visit values when the walk returns ([4742bcf](https://github.com/elct9620/beni/commit/4742bcff1576bbf09eb202a06772d4dbf9e3ced8))
* **tasks:** rebuild the per-ABI mruby trees when the staged release changes ([cbb505d](https://github.com/elct9620/beni/commit/cbb505d84b361f014536a9afc9f2e79c0d4fcd3a))
* **tasks:** stage the whole vendor tree before a per-ABI or documentation leg ([c00e1c1](https://github.com/elct9620/beni/commit/c00e1c19f08b6c1e379a65cca7ec15a52229e1c2))
* **vendor:** name a missing built-in checksum without calling it a pin ([000a3a6](https://github.com/elct9620/beni/commit/000a3a60de2639f623349af11a0cfbb6307ffc3f))
* **vendor:** tell a platform without a built-in checksum how to supply one ([73941cf](https://github.com/elct9620/beni/commit/73941cffb583661b4849a90f37797b69e8422e93))

## [0.21.0](https://github.com/elct9620/beni/compare/v0.20.0...v0.21.0) (2026-10-07)


### ⚠ BREAKING CHANGES

* **beni:** Value::zeroed is removed; return () or
* **beni:** Mrb::mark_carrier, Mrb::carrier, Mrb::mark_inline_carrier, and Mrb::inline_carrier are removed. A type's class is read through its own TypedData::class or InlineStruct::class; a hand-written implementation holds its class in a Lazy of its own.
* **beni:** RHash::each is now RHash::foreach; its closure takes the pair as TryConvert types and returns Result<ForEach, Error>, and a closure panic surfaces as Err(Error::Panic) instead of resuming.
* **beni:** Vec<T>, HashMap<K, V>, BTreeMap<K, V>, RArray::to_vec, RHash::to_hash_map, RHash::to_btree_map, and a scan_args splat Vec<T> require TryConvertOwned element types; read Values or handles through

### Features

* **beni:** convert into heap collections only what holds no Value ([569428f](https://github.com/elct9620/beni/commit/569428ff948f55ba795ce79c49a356c3bb200ebc))
* **beni:** convert the unit value into nil ([a3e3e5f](https://github.com/elct9620/beni/commit/a3e3e5f45b84dd9c60fbcc41e11196efa3ec9752))
* **beni:** drop Value::zeroed ([5c2abff](https://github.com/elct9620/beni/commit/5c2abff4c092c95bd70fb88b140f17c9376683bb))
* **beni:** hand out the undefined value and read it back unsafely ([43757cd](https://github.com/elct9620/beni/commit/43757cd3535a16ce10ce96eb2b835cba3a603b02))
* **beni:** hold carrier classes in per-interpreter Lazy statics ([a5964e2](https://github.com/elct9620/beni/commit/a5964e2813397fb864e841916396d9349171f954))
* **beni:** hold each inline struct type's class for one-lookup naming ([ee3afcb](https://github.com/elct9620/beni/commit/ee3afcbc0d72077f5e70217f25d098980b567d40))
* **beni:** install a payload into a data carrier holding none ([394b072](https://github.com/elct9620/beni/commit/394b07283918548d2aa61f4a47f4873c7aa729f5))
* **beni:** name an accessor for each core exception class ([150ed72](https://github.com/elct9620/beni/commit/150ed72cd1bdc88e9f7311a6f0b323c7d9cc747c))
* **beni:** read the name a method's call reached it by ([df1bde3](https://github.com/elct9620/beni/commit/df1bde3e71a043fcd954d059aadc6fb36851b164))
* **beni:** walk a hash's pairs through magnus's foreach ([34b856f](https://github.com/elct9620/beni/commit/34b856ffb626b851887eb2be533ac48cece72e9a))


### Bug Fixes

* **beni-tests:** count each lazy test's drops apart and keep the README diagram out of doctests ([32f7649](https://github.com/elct9620/beni/commit/32f76490c1b35740b9bb87619d154e44924d9810))
* **beni-tests:** force an uncounted lazy value in the one-global test ([e85cf2d](https://github.com/elct9620/beni/commit/e85cf2d2624dce182c091617917b65e114e924a2))
* **beni:** name the classes of beni's own exceptions as mruby's raises do ([228e201](https://github.com/elct9620/beni/commit/228e201592651e50ea7e449d7184213d36f9de02))


### Performance Improvements

* **beni:** read a fixed-arity call of exactly its arity without a format parse ([754d0af](https://github.com/elct9620/beni/commit/754d0af4c0bb241e081245f7c260a4dc67688bf1))
* **beni:** read an optional-arity call within its range without a format parse ([118b3fd](https://github.com/elct9620/beni/commit/118b3fd12219fb3cbae02601c6847a563a8645ed))
* **beni:** read scan_args parts without allocating on the heap ([28517a8](https://github.com/elct9620/beni/commit/28517a81c8ae5f326a1ff50aa174f38cd487d211))
* **beni:** refuse a wrap's class from its flags instead of a protect frame ([5e343ab](https://github.com/elct9620/beni/commit/5e343abedba3085c34644f6f506901d35dbf9251))

## [0.20.0](https://github.com/elct9620/beni/compare/v0.19.0...v0.20.0) (2026-10-05)


### ⚠ BREAKING CHANGES

* **beni:** `beni::ReturnValue` and `beni::BlockReturn` are now
* **beni:** seal the method return seam as ReturnValue
* **beni:** `Mrb::intern_check` is renamed to `Mrb::check_id`.
* **beni:** a function registered through `method!(f, -1)` takes a trailing `&[Value]`, as does `Dup::clone`; `Mrb::argc` and `Mrb::argv` are removed — read the slice instead.

### Features

* **beni:** build a Proc whose body is a Rust function or closure ([a6c0655](https://github.com/elct9620/beni/commit/a6c06551814a3174e46a9f4b4360aaf8ae8f1037))
* **beni:** check a name's symbol as well as its id ([cc9fb59](https://github.com/elct9620/beni/commit/cc9fb59e2df22e4599c7c05532b1f0ab3750d407))
* **beni:** create, resume, and test fibers behind a fiber feature ([aaeb682](https://github.com/elct9620/beni/commit/aaeb682f5f88a19057dbdfa60e392b830357f92d))
* **beni:** read the current fiber on the Mrb handle ([fdc7e4c](https://github.com/elct9620/beni/commit/fdc7e4c186adfd7c91d8d1dd47b986a71acd1201))
* **beni:** suspend a fiber by returning a fiber yield ([f5ad4b6](https://github.com/elct9620/beni/commit/f5ad4b6ebb2181c579d675472c82665832b55bcb))
* **beni:** take a frozen copy of a string ([a1bcb4d](https://github.com/elct9620/beni/commit/a1bcb4d4f3f90aa4ae376f14a5036b75ca942bf8))
* **beni:** view an array's elements in place as a borrowed slice ([1b6c00a](https://github.com/elct9620/beni/commit/1b6c00a84b1e0bcaaccf14e771bffd52ee00c661))
* **beni:** write a warning or report a bug to standard error ([6025d1a](https://github.com/elct9620/beni/commit/6025d1afb6acb7a2b1fc923ed1415545faf5b7b2))


### Bug Fixes

* **beni:** read the carrier record without dispatch or protect frames ([da3edb5](https://github.com/elct9620/beni/commit/da3edb5b34287c3465e387e9a998e2813959fca0))


### Performance Improvements

* **beni:** hold a short fiber yield's arguments without a heap allocation ([30a93f3](https://github.com/elct9620/beni/commit/30a93f3d073a2f1f6b07eb4c13f4d3e285694c3e))
* **beni:** read a keyword-less any-arity call's arguments without a format parse ([010c706](https://github.com/elct9620/beni/commit/010c706b880ff656f9ba5d27c6a7854a740c6f08))
* **beni:** read an any-arity call's keywords only when it passed some ([c49d321](https://github.com/elct9620/beni/commit/c49d32166defd87234028caf732074803a16bb34))


### Code Refactoring

* **beni:** hand an any-arity method its arguments as a slice ([ffffb11](https://github.com/elct9620/beni/commit/ffffb11ee113302c4fa7e84f5f98cdb5f2bce9e1))
* **beni:** keep the return seams under beni::method as magnus does ([3f34ca2](https://github.com/elct9620/beni/commit/3f34ca2ea717b663131435d8a5a2203c37e1cd7e))
* **beni:** name the id existence check check_id ([a125459](https://github.com/elct9620/beni/commit/a12545958cea38b050f35d90a5b33bf5026b3ce2))
* **beni:** seal the method return seam as ReturnValue ([b40ba88](https://github.com/elct9620/beni/commit/b40ba8886d128f5db13d7c9425146ed29948a8b7))

## [0.19.0](https://github.com/elct9620/beni/compare/v0.18.0...v0.19.0) (2026-10-03)


### ⚠ BREAKING CHANGES

* **beni:** `Module::define_const` is removed; call `const_set`. `Mrb::define_global_const` runs `Object`'s `const_added` hook and takes `(name: impl IntoId, val: impl IntoValue)`.
* **beni:** `beni::class::Module` and `beni::class::Object` move to
* **beni:** `Value::nil()`, `Value::true_()`, and `Value::false_()` are removed; call `beni::value::qnil()` (and `qtrue` / `qfalse`), passing the handle where an `IntoValue` or `ReprValue` is taken and `.as_value()` where a `Value` is.
* **beni:** bring the traits into scope with `use beni::prelude::*`. `ivar_*` and `singleton_class` need an instance-variable holder handle (`RObject::from_value(v)` and the like) and `const_*` / `cvar_*` a class or module handle. `ivar_get`, `const_get`, and `cvar_get` take a target type (`ivar_get::<_, Value>`), and `ivar_get` surfaces a key that cannot be interned as an `Err` rather than reading `nil`.
* **beni:** `beni::cstr!` and `beni::cstr_ptr` are removed; write a `c"..."` literal and call `.as_ptr()` on it.
* **beni:** renamed — `Value::obj_as_string` to `to_r_string`; `iv_get` / `iv_set` / `iv_defined` / `iv_remove` / `each_iv` to `ivar_get` / `ivar_set` / `ivar_defined` / `ivar_remove` / `ivar_foreach`; `cv_get` / `cv_set` / `cv_defined` to `cvar_get` / `cvar_set` / `cvar_defined`; `obj_dup` to `dup`; `obj_equal` to `is_equal`; `RClass::obj_new` to `new_instance`; `Value::to_ary` to the associated `RArray::to_ary(value, mrb)`; `ExceptionClass::exc_new_str` to `new_str`, now answering an `Exception`. Removed from the public surface — `ExceptionClass::exc_new`, built through `Error::new` instead, and `Value::obj_clone`, dispatched as `clone` through `Value::funcall`.
* **beni:** `Value::ary_entry` is removed — downcast with
* **beni:** `Value::unbox_integer` and `Value::unbox_float` are no longer public — read through `Integer::from_value(v)?.to_i64(mrb)` or
* **beni:** `Value::ensure_string`, `ensure_array`, `ensure_hash`, `ensure_int`, and `ensure_float` are removed — convert through `RString::try_convert(v, mrb)` and its siblings, `Integer::try_convert`, or `Float::try_convert`. `Value::int_to_str` is now
* **beni:** `Value::is_true`, `is_false`, `is_integer`, `is_float`, `is_array`, `is_hash`, `is_class`, `is_sclass`, `is_module`, `is_proc`, `is_data`, `is_istruct`, `is_cptr`, `is_string`, `is_symbol`, `is_range` and `is_exception` are removed. Convert into the matching handle instead — `Qtrue::from_value(v)`, `Integer::from_value(v)`, `RArray::from_value(v)`, … — and read a singleton class through `RClass::is_singleton`.
* **beni:** `beni::Array` is now `beni::RArray` and `beni::Hash` is now `beni::RHash`; their methods and conversions are unchanged.

### Features

* **beni-macros:** derive InlineStruct and wrap a struct inline ([72c8abb](https://github.com/elct9620/beni/commit/72c8abb143ff577d46eede6864d0a20912b9e8b4))
* **beni-sys:** bind mruby's inline-struct header ([293271c](https://github.com/elct9620/beni/commit/293271cf4d91c31c802c686dc1e5a706065f54df))
* **beni:** convert a value into a handle for every tag it can carry ([ddccea7](https://github.com/elct9620/beni/commit/ddccea7af2729b6d6fce6281a253081756f0c164))
* **beni:** read an Integer or Float handle out as a Rust number ([8514850](https://github.com/elct9620/beni/commit/8514850fe646660a38e2e500cdf79a4e725e33d8))
* **beni:** store plain Rust data inside mruby objects as inline structs ([2cbfb91](https://github.com/elct9620/beni/commit/2cbfb91e2229861f719035b8c8a57a24b88cc8a5))
* **beni:** take a method argument as any tagged handle ([29d87f8](https://github.com/elct9620/beni/commit/29d87f89afaff29b219d7c0715101fe45947e7d2))


### Bug Fixes

* **beni:** answer the C-pointer and inline-struct tags with predicates ([db5362c](https://github.com/elct9620/beni/commit/db5362cfedb1dd7ffd7576fa7d79311e86154150))


### Code Refactoring

* **beni:** answer nil, true, and false through value::qnil and its kin ([5919ae0](https://github.com/elct9620/beni/commit/5919ae0aa2a6cbeb7847860114258d67e3bbfddc))
* **beni:** bind a constant through const_set alone ([738997e](https://github.com/elct9620/beni/commit/738997e7f081b9dcbc65d52393988353b8241ffd))
* **beni:** coerce a value's type through TryConvert alone ([eecd272](https://github.com/elct9620/beni/commit/eecd272472358153504b5cf30eaab0e102048da1))
* **beni:** discriminate types only through handle downcasts ([d2615d3](https://github.com/elct9620/beni/commit/d2615d34f85a4d97380417388f7b693697e4871f))
* **beni:** give the Module and Object traits their own modules ([ab75ec0](https://github.com/elct9620/beni/commit/ab75ec001f58656b1e3201cc1e5b1a861f8f7e14))
* **beni:** name the array and hash handles RArray and RHash ([70fbca4](https://github.com/elct9620/beni/commit/70fbca43a005fe108a36b637a5b3afd811d980f8))
* **beni:** name value operations as magnus names them ([f6717a6](https://github.com/elct9620/beni/commit/f6717a658833fb4b3a868ee479fc6bf19ae5d359))
* **beni:** place value operations on the traits magnus places them on ([1b9ee3f](https://github.com/elct9620/beni/commit/1b9ee3fc1f1d0eccc014a70bea52631bf17c14ba))
* **beni:** read an array element through the array handle alone ([2329fe2](https://github.com/elct9620/beni/commit/2329fe22ad90ecee25df5bbfe453a9c4e6fc3591))
* **beni:** remove the cstr! macro and cstr_ptr ([c4cf56e](https://github.com/elct9620/beni/commit/c4cf56e654a3e2b7d4157fbe669d8b9250aae420))

## [0.18.0](https://github.com/elct9620/beni/compare/v0.17.0...v0.18.0) (2026-09-20)


### ⚠ BREAKING CHANGES

* **beni-macros:** a type implemented by `#[beni::wrap]` or `#[derive(TypedData)]` names no class until `TypedData::mark_carriers` has run for it in that interpreter. Embedders call it while their gems install; naming a class before that panics and says so.

### Features

* **beni-macros:** resolve a wrapped type's class when its carriers are marked ([260ffe4](https://github.com/elct9620/beni/commit/260ffe4edb432e0545b55a572e45db484a4f0125))
* **beni:** hold a TypedData type's carrier classes in the interpreter ([a491a68](https://github.com/elct9620/beni/commit/a491a683b92a0066f97b1f54804ee491451c7ec0))

## [0.17.0](https://github.com/elct9620/beni/compare/v0.16.0...v0.17.0) (2026-09-19)


### ⚠ BREAKING CHANGES

* **beni:** RString::to_bytes() -> Vec<u8> is gone. Read an owned Vec<u8> with Vec::<u8>::from_value(s.as_value()), or enable the bytes feature, where s.to_bytes() answers a bytes::Bytes.
* **beni:** RClass::data_wrap(mrb, value, &TYPE) becomes an unsafe impl TypedData for the payload type plus Mrb::wrap_as(value, class) (or wrap / obj_wrap); Value::data_get(mrb, &TYPE) becomes <&T>::try_convert or RTypedData::get::<T>; Value::data_reinit has no replacement beyond typed_data::Dup's clone.
* **beni:** the Method0 … Method2Block and MethodAny traits take the receiver type as a new leading type parameter, so a closure registered without an annotated receiver no longer infers.
* **beni:** method!, scan_args, and get_kwargs bound their parameters on TryConvert rather than FromValue; a Float argument now truncates into an integer parameter instead of being rejected, and a conversion failure's message is mruby's rather than "wrong argument type (expected <Rust type>)".
* **beni:** Array::entry(idx) is now entry(mrb, idx),
* **beni:** count a call's keyword hash as its last argument
* **beni:** read a call's arguments through scan_args alone
* **beni:** read any handle's raw value through sys::AsRawValue over ReprValue
* **beni:** reach a class pointer only through the class value
* **beni:** carry the interned id on its own Id beside the Symbol handle
* **beni-sys:** an archive configured with MRB_GC_FIXED_ARENA no longer builds.
* **beni:** Array::splice takes (isize, usize), RString::substr takes (isize, usize) and RString::index takes an isize offset.
* **beni:** cross into the typed domain only through unsafe
* **beni:** keep the configured-width float out of the typed signatures
* **beni:** key every named operation by a symbol-or-name key
* **beni:** resolve a symbol-or-name key to a typed symbol
* **beni:** keep the configured-width integer out of the typed signatures
* **beni:** take the argument count Error::argnum renders as usize

### Features

* **beni-sys:** publish the float width the bindings declare ([7e2759e](https://github.com/elct9620/beni/commit/7e2759ead998ce64540e5c115141a903743bfa1d))
* **beni-sys:** publish the integer width the bindings declare ([fd00fb0](https://github.com/elct9620/beni/commit/fd00fb0c8e0d069045b23e4d3bae0671e61316e0))
* **beni-sys:** refuse bindings of a fixed-size GC arena ([e958a33](https://github.com/elct9620/beni/commit/e958a3347181ece291b937a24fabceb09b72cffa))
* **beni:** carry Rust data through magnus's TypedData ([84c212c](https://github.com/elct9620/beni/commit/84c212c0d2bf2266a08429c530a3695c51ba4290))
* **beni:** carry the interned id on its own Id beside the Symbol handle ([0be46b4](https://github.com/elct9620/beni/commit/0be46b4a70fbce0a988b224ae4715e76ceaf4ad7))
* **beni:** convert a method's receiver through TryConvert ([933666e](https://github.com/elct9620/beni/commit/933666e3a67e96348fdf9ae2a7fb1c9661de0e5a))
* **beni:** convert arrays and hashes into Rust collections through TryConvert ([cba8b1d](https://github.com/elct9620/beni/commit/cba8b1db8a86cee74c96578b8c840246f11790cb))
* **beni:** convert bytes::Bytes behind a bytes feature ([f157771](https://github.com/elct9620/beni/commit/f1577718502d2b41e980db9ea63b22647ef5c006))
* **beni:** convert every Rust integer the configured width holds ([e8b990a](https://github.com/elct9620/beni/commit/e8b990a6c73253b5c2e8b6ad703dc2cc502c43be))
* **beni:** convert method arguments through TryConvert ([b33f907](https://github.com/elct9620/beni/commit/b33f907162e7c57592d1421076186194e0c5929c))
* **beni:** copy a TypedData payload through typed_data::Dup ([2a964a7](https://github.com/elct9620/beni/commit/2a964a7caf633a2bc7053788e12bb9ab6cc611a6))
* **beni:** count a call's keyword hash as its last argument ([95a7ec2](https://github.com/elct9620/beni/commit/95a7ec25cbffd30f0f8244f8ccf7e39214bf1a57))
* **beni:** cross into the typed domain only through unsafe ([9ab09ca](https://github.com/elct9620/beni/commit/9ab09ca714db4ad22a4e541ec0abecfbfb5ec63f))
* **beni:** keep the configured-width float out of the typed signatures ([515d527](https://github.com/elct9620/beni/commit/515d527c2985f6703907f732131e3f44a33de829))
* **beni:** keep the configured-width integer out of the typed signatures ([4a0d3b0](https://github.com/elct9620/beni/commit/4a0d3b06820c8704337da63e99619b47a2a1fa10))
* **beni:** key every named operation by a symbol-or-name key ([8bfbecc](https://github.com/elct9620/beni/commit/8bfbecc5cee087c0695d512293eae7422c6bbd82))
* **beni:** reach a class pointer only through the class value ([02bc3a7](https://github.com/elct9620/beni/commit/02bc3a7ccec6f2ee78d5f9e50e9f39b1b9769843))
* **beni:** reach Rust data only through TypedData ([e6577de](https://github.com/elct9620/beni/commit/e6577ded0b9a769193222d998970525a3202b785))
* **beni:** read a call's arguments through scan_args alone ([549c397](https://github.com/elct9620/beni/commit/549c397225bfa855bd31e5670523aed4ae771eb1))
* **beni:** read a string handle as bytes::Bytes through to_bytes ([c86d8b2](https://github.com/elct9620/beni/commit/c86d8b2f5dbd468e7d9c00099bd28bc4e99b63e2))
* **beni:** read any argument shape through scan_args ([f446f88](https://github.com/elct9620/beni/commit/f446f886c2b7ef073f54f3a69d3b284fa78e4a2f))
* **beni:** read any handle's raw value through sys::AsRawValue over ReprValue ([a838630](https://github.com/elct9620/beni/commit/a838630214142cbfceeb691292977ba718a2e81e))
* **beni:** resolve a symbol-or-name key to a typed symbol ([48943cc](https://github.com/elct9620/beni/commit/48943ccf949ca195fcfac18b4cd472949976e371))
* **beni:** take a keyword bucket apart by name through get_kwargs ([3cea138](https://github.com/elct9620/beni/commit/3cea138e9095125b731a19ab23167364361c6a85))
* **beni:** take splice and substring positions as isize and lengths as usize ([af0d505](https://github.com/elct9620/beni/commit/af0d505652f27068fdb2019bd68c5bf260b07680))
* **beni:** undefine a class's default allocator as magnus does ([08a93c8](https://github.com/elct9620/beni/commit/08a93c8b508f378c17dfa563d773b8da48acd6c5))
* **beni:** wrap Rust types through #[beni::wrap] and derive(TypedData) ([82b6803](https://github.com/elct9620/beni/commit/82b6803ae5bddd92c0c162d25a8be49b109a93b3))
* **surface:** hold the re-exported macros in the drift net ([99815e9](https://github.com/elct9620/beni/commit/99815e93910d4f517559dd8a8fd6a7e962bf8e5c))


### Bug Fixes

* **beni-sys:** keep the float-width refusals on one line ([cd76ec1](https://github.com/elct9620/beni/commit/cd76ec139463b0d38414081b45204ddc82ec86f6))
* **beni:** keep a value read out of a container reachable after it lets go ([366b1b1](https://github.com/elct9620/beni/commit/366b1b17e53e8fd4902622bc28d82cd7bcfdba51))
* **beni:** take the argument count Error::argnum renders as usize ([1dcc8de](https://github.com/elct9620/beni/commit/1dcc8dee51b936bf95e0a25c39b26ac4cabf6c06))

## [0.16.0](https://github.com/elct9620/beni/compare/v0.15.0...v0.16.0) (2026-09-14)


### ⚠ BREAKING CHANGES

* **beni:** `Mrb::intern_cstr`, `Mrb::intern_str`, and `Mrb::intern_static` return `Result<sys::mrb_sym, Error>`; `Mrb::intern`, `Symbol::new`, and `RString::intern` return `Result<Symbol, Error>`; and `IntoSym::into_sym` returns `Result<sys::mrb_sym, Error>`, so an implementation of `IntoSym` outside the crate changes its signature to match.
* **beni:** `Mrb::define_global_const` returns `Result<(), Error>` instead of `()`.
* **beni:** `Mrb::protect`, `Mrb::rescue`, and `Mrb::ensure` are gone. Wrap a raising raw call in `beni::sys::protect(&mrb, |mrb| ...)` instead; a panic inside that body aborts rather than returning `Err(Error::Panic)`. Rescue by matching on the `Err`, and run cleanup as the code after the operation.
* **beni:** `Mrb::argv` returns `Vec<Value>` instead of `&[Value]`; a body that needs the zero-copy view calls the unsafe
* **beni:** `Mrb::get_args` and `Format::read` return `Result<F::Output, Error>`, `Mrb::arg1` returns `Result<Value, Error>`, and `format::Str` reads as `Vec<u8>` rather than a borrowed slice. A method body adds `?` to each read; a custom `Format` implementation returns its output wrapped in `Ok`.

### Features

* **beni:** carry one slot of user data on the interpreter ([bffada5](https://github.com/elct9620/beni/commit/bffada5c386c3ae4f8adfe2207dccf1a417b7dad))
* **beni:** catch a C callback's panic with beni::sys::catch_unwind ([673d051](https://github.com/elct9620/beni/commit/673d051820c7aee07ee7b373dc6535c76369a5dd))
* **beni:** catch a raw binding's raise in beni::sys, without a panic boundary ([fe43ca1](https://github.com/elct9620/beni/commit/fe43ca12401d02a6148dbf6e0eefa9a3c57fc04a))
* **beni:** hand the argument-array read back as a copy ([6fb83dd](https://github.com/elct9620/beni/commit/6fb83ddf82131b4f13f2d000480766c759b6926d))
* **beni:** let a method parameter take any value, an i64, or nil ([a9f8588](https://github.com/elct9620/beni/commit/a9f8588b335a0696c68c0a69e24e5814dbbe0e8d))
* **beni:** let a value answer is_a? and instance_of? for a module ([04ada92](https://github.com/elct9620/beni/commit/04ada92c6ea221384b5fd26d6260e7dc729ecb1e))
* **beni:** let an argument read hand its failure back to the body ([0a9aebd](https://github.com/elct9620/beni/commit/0a9aebd7384eb54d8727f30787e75e8aa18d3ace))
* **beni:** let an Err answer is_a? for the exception it carries ([2b1509c](https://github.com/elct9620/beni/commit/2b1509cd0040bdbc1c42008ce47742cc85fd2d0a))


### Bug Fixes

* **beni:** hand a frozen Object's refusal back from define_global_const ([58d3261](https://github.com/elct9620/beni/commit/58d3261f960f03665605349ea5df9814c91e66de))
* **beni:** hand an over-long name's intern failure back as an Err ([851e908](https://github.com/elct9620/beni/commit/851e90815ecf8dfcfce32f988df4e3115db5c323))
* **beni:** keep a load's raise inside the method that ran it ([d938db5](https://github.com/elct9620/beni/commit/d938db5196e77d88779f75523773950f784bc913))
* **beni:** let a raise under protect reach its jump target on MSVC ([ae026be](https://github.com/elct9620/beni/commit/ae026bebe43cf6f1260fb6c5c94912bd10a1a0a8))
* **beni:** miss a name too long to intern instead of raising from intern_check ([88cac10](https://github.com/elct9620/beni/commit/88cac10b52625f458e7b3b501d002a9024b0144f))
* **beni:** read a typed method's arguments without jumping its panic boundary ([5401ba2](https://github.com/elct9620/beni/commit/5401ba2f9195b8c0b0ce158927cc34fa863826e9))
* **beni:** surface the raise a compile context's parser catches ([5bd19a1](https://github.com/elct9620/beni/commit/5bd19a11ddb3fefe1592f3144b6ceb945e45881e))

## [0.15.0](https://github.com/elct9620/beni/compare/v0.14.1...v0.15.0) (2026-09-13)


### ⚠ BREAKING CHANGES

* **beni:** build exceptions only from an exception class
* **beni:** refuse to mark a singleton or exception class as a carrier
* **beni:** let a value convert back to any class-family handle
* **beni:** let a class or module handle become a value safely

### Features

* **beni:** build exceptions only from an exception class ([40036fd](https://github.com/elct9620/beni/commit/40036fd21393d34574ad9aa9dd01883be6122a6d))
* **beni:** define a consumer's own exception class directly ([17edb88](https://github.com/elct9620/beni/commit/17edb882959527af535fb3cbea72c39f3520946f))
* **beni:** let a class or module handle become a value safely ([dcc3b4a](https://github.com/elct9620/beni/commit/dcc3b4ae43409f923b8cc940eeba384859a2d6be))
* **beni:** let a value convert back to any class-family handle ([685fc09](https://github.com/elct9620/beni/commit/685fc09d7a2e6d7c4a5c40bd57cf2ab33d0b6e78))
* **beni:** let every typed handle be returned from a method ([14c7f15](https://github.com/elct9620/beni/commit/14c7f158db19b8fd21e65ed70fb68e4f97f9c8e4))


### Bug Fixes

* **beni:** fetch a bound class as itself when defining one ([5844663](https://github.com/elct9620/beni/commit/58446635cfb0b28dab81a47c47d7cd130414d6a5))
* **beni:** refuse the carrier mark on every built-in layout ([cc1e8e8](https://github.com/elct9620/beni/commit/cc1e8e8eaaa54bd218a7fef86baacd87fe5fa0b2))
* **beni:** refuse to mark a singleton or exception class as a carrier ([e78551b](https://github.com/elct9620/beni/commit/e78551b8ba8c9553356dd86c38ae5a3f62a06641))

## [0.14.1](https://github.com/elct9620/beni/compare/v0.14.0...v0.14.1) (2026-09-10)


### Bug Fixes

* **beni:** keep the exception a load hands back reachable ([b2af967](https://github.com/elct9620/beni/commit/b2af96781bbd07ddada3767d9ab64c47c530a799))

## [0.14.0](https://github.com/elct9620/beni/compare/v0.13.0...v0.14.0) (2026-09-10)


### ⚠ BREAKING CHANGES

* **beni:** `Range::end_` is now `Range::end`.
* **beni:** `Mrb::load_bytecode` returns `Result<Value, Error>` instead of `c_int`, and `Mrb::load_irep_buf` is removed — call `load_bytecode`.

### Features

* **beni-sys:** build for the other macOS architecture ([61b1dc9](https://github.com/elct9620/beni/commit/61b1dc92b36ffd977db5a5a1cb8eb9694d1f8bbd))
* **beni-sys:** look the archive up under the name its sidecar gives ([135f2d1](https://github.com/elct9620/beni/commit/135f2d17aba19b91dd5b7dffd8874799104f8069))
* **beni-sys:** read a link set named in either toolchain's form ([c300b73](https://github.com/elct9620/beni/commit/c300b73b56e9924e7dc8654275178d26392872a7))
* **beni-sys:** read an archive's compile flags in MSVC's spelling ([901ccb3](https://github.com/elct9620/beni/commit/901ccb36f945224e1d8c85b2a8e8b404fd6141b0))
* **beni:** answer a bytecode load the way every other load does ([f2d5af2](https://github.com/elct9620/beni/commit/f2d5af2244447d43c611fabdaf43316e8cf228b5))
* **beni:** graduate the Mrb::ensure combinator ([47abf29](https://github.com/elct9620/beni/commit/47abf29d286303ccaab4bac85f29dd35d387fb92))


### Bug Fixes

* **beni-sys:** keep the POSIX pre-include off a platform without it ([0d8d50e](https://github.com/elct9620/beni/commit/0d8d50e8f789c3c20f6187cbd50017c188710c5e))
* **beni-sys:** parse under a standard the archive's own compiler kept ([e80507c](https://github.com/elct9620/beni/commit/e80507c6620643ffb54a1426639e3a5e14eae0ad))
* **beni:** verify the archive the sidecar names, not one file name ([d53d67c](https://github.com/elct9620/beni/commit/d53d67c48f1bc1d5e07ab87bc050bb48e9e387fa))
* **coverage:** mark every coverage state the same way ([2a5b19f](https://github.com/elct9620/beni/commit/2a5b19fc7bea2ca6d2a06f37d4c7b44e73b6572d))
* **rust:** probe for cargo without a lookup tool ([622dbb9](https://github.com/elct9620/beni/commit/622dbb9cbb2ec0354426a7939e0e5a9ccd987cd0))
* **scenarios:** probe for cargo the way every other harness does ([96d673b](https://github.com/elct9620/beni/commit/96d673bae074204617c8c0a84291d44133b71454))
* **vendor:** name a build platform beni pins no tarball for ([4dac535](https://github.com/elct9620/beni/commit/4dac53598c4e5d937ee1838eedb31af2e0cb1cd7))
* **vendor:** name the tarball from the directory it unpacks into ([e10f0c6](https://github.com/elct9620/beni/commit/e10f0c68fb540543feb8260508ac3eaab8f35536))


### Code Refactoring

* **beni:** name a range's end after what it reads ([fec0c2f](https://github.com/elct9620/beni/commit/fec0c2fe21f84ae9ff2e9c54e3194afbaa364476))

## [0.13.0](https://github.com/elct9620/beni/compare/v0.12.0...v0.13.0) (2026-09-08)


### ⚠ BREAKING CHANGES

* **beni:** `Ccontext` and `Mrb::load_string` now require the `compiler` feature. A consumer on default features is unaffected; one already passing `default-features = false` loses them.
* **beni:** give a context-free load the same compile-error contract
* **beni:** hand a parse failure back with the location it happened at
* **beni-sys:** a host build with no archive discovery variable set now fails instead of compiling a placeholder surface, and dependents no longer receive DEP_MRUBY_LINKED.

### Features

* **beni:** answer a Proc's compiled form as bytecode ([2e48579](https://github.com/elct9620/beni/commit/2e485795166bf41882611cb09ba07c5755ef4ba6))
* **beni:** give a context-free load the same compile-error contract ([e047c27](https://github.com/elct9620/beni/commit/e047c275c0a91d21b4baef8d713bc08265628e85))
* **beni:** hand a parse failure back with the location it happened at ([6738fda](https://github.com/elct9620/beni/commit/6738fda7035fabe06136036676bb7e0abe240fc0))
* **beni:** keep the warnings a load produced on its context ([c5bee4b](https://github.com/elct9620/beni/commit/c5bee4b061a7051828461722df1e70cf4a06cabf))
* **beni:** let a caller stop between the compile and the run ([247616d](https://github.com/elct9620/beni/commit/247616d99df5c57ec8e491bb2dc97b2c0055fcd4))
* **beni:** let a consumer decline the compiler ([bf1ae17](https://github.com/elct9620/beni/commit/bf1ae17ef79dc95c429650544b0631dfaad331fe))
* **beni:** read an error's backtrace frames in one call ([27d1d47](https://github.com/elct9620/beni/commit/27d1d473a4ed33da9624f269c75b1d3b52036ccd))
* **docs:** generate the bindings a documentation build reads ([63c5a27](https://github.com/elct9620/beni/commit/63c5a27a75bc805c92cd3c92364468931c4be6b4))
* **surface:** make a capability feature an axis of the drift net ([ff7026f](https://github.com/elct9620/beni/commit/ff7026fbc356b74c923ff706457c6b0158ac2134))


### Bug Fixes

* **docs:** carry the documentation host's own bindings ([5e0b3c5](https://github.com/elct9620/beni/commit/5e0b3c52e33b0a98575e55c996b11255bd0284d0))
* **docs:** generate the bindings where the documentation host builds ([f04a57b](https://github.com/elct9620/beni/commit/f04a57b6fb5940271cd570cbef2079ec50f96ee0))
* **docs:** generate the documentation bindings instead of pinning them ([dd07492](https://github.com/elct9620/beni/commit/dd07492bae642aa18089922517c0556289914154))
* **hooks:** fail the lint gate when the archive is missing ([2c036c9](https://github.com/elct9620/beni/commit/2c036c9167bd8bf066d5be991ad33153dd0791b4))
* **rust:** compile the documentation build before rendering it ([3b957df](https://github.com/elct9620/beni/commit/3b957df2f959f7f976622d812f2ead88d0aa1eaa))
* **tasks:** fail the wasm legs when the target is not installed ([a8826bd](https://github.com/elct9620/beni/commit/a8826bdcdec5d1ef10b419c8252bde68883e9de3))


### Code Refactoring

* **beni-sys:** build against an archive or not at all ([c7de9f6](https://github.com/elct9620/beni/commit/c7de9f685093d0e3b97a3b4094cad83666610fcf))

## [0.12.0](https://github.com/elct9620/beni/compare/v0.11.0...v0.12.0) (2026-09-07)


### ⚠ BREAKING CHANGES

* **beni-sys:** check the toolchain root against the one that built it
* **beni-sys:** link what the archive's sidecar names
* **beni:** require a carried payload to cross threads

### Features

* **beni-sys:** check the toolchain root against the one that built it ([c8799ae](https://github.com/elct9620/beni/commit/c8799aedff194819d1ef5b1e9ebbdefcc95344e7))
* **beni-sys:** link what the archive's sidecar names ([e694a2d](https://github.com/elct9620/beni/commit/e694a2d03199f86982e776e3c39dafb1c95bcaaa))
* **beni-sys:** refuse an archive older than the crates build against ([46d5830](https://github.com/elct9620/beni/commit/46d583041f3789a64e5e5cf4385e3666304caa8e))
* **beni:** carry an interpreter between threads ([e439835](https://github.com/elct9620/beni/commit/e4398358c25a2a167c4f90e6becd8da5260c9db7))
* **beni:** require a carried payload to cross threads ([ee8a0b7](https://github.com/elct9620/beni/commit/ee8a0b7303eb7c6ed651b26aad4c30b933661c3c))
* **beni:** state that a data-type descriptor crosses threads ([95b6d2f](https://github.com/elct9620/beni/commit/95b6d2f02c823b9b79cdfee449aad5f87f54ba99))
* **beni:** state that a typed handle crosses threads ([c75436a](https://github.com/elct9620/beni/commit/c75436a02db5ff6d23363b2e38499e93c8fb62e2))


### Bug Fixes

* **beni-sys:** compile the shims with the compiler their flags were written for ([bb3a3ea](https://github.com/elct9620/beni/commit/bb3a3ea57096c84d4a304cc16f469730191feb51))
* **beni-sys:** fail on a link set the sidecar states in another shape ([a68f3e9](https://github.com/elct9620/beni/commit/a68f3e919adc5c0cd944b9863677a126a7bd3ca0))
* **beni-sys:** hold binding generation to what the headers declare ([1829b20](https://github.com/elct9620/beni/commit/1829b20c959aa1875578589651730d8d94fc360d))

## [0.11.0](https://github.com/elct9620/beni/compare/v0.10.0...v0.11.0) (2026-09-04)


### Features

* **beni:** let the caller place the memory the collector carves ([737c09a](https://github.com/elct9620/beni/commit/737c09a8c78ae65aaa21ca32a9e8787e5b48c1c8))
* **beni:** release one root without releasing another's ([05d8b4b](https://github.com/elct9620/beni/commit/05d8b4b766f087a5c5dd09a983096d8e4fb11e40))
* **beni:** root a value for the interpreter's lifetime ([6a9777d](https://github.com/elct9620/beni/commit/6a9777d9ccc049c2a77588e217ee8822bc5775bb))
* **coverage:** derive alias coverage from the headers ([0b09e18](https://github.com/elct9620/beni/commit/0b09e18ab5702f3d48e74c2a78dc9f480c372d2a))
* **coverage:** rank the worklist by the consumers beni exists for ([5873287](https://github.com/elct9620/beni/commit/587328701fbac7ae3f010aaeb345065596a40485))
* **coverage:** record why a symbol sits outside the measure ([d950f62](https://github.com/elct9620/beni/commit/d950f62df87f63b714cf07096f5809b2b0e4f55a))


### Bug Fixes

* **api:** rank by the mrbgems the build activates ([bbed32d](https://github.com/elct9620/beni/commit/bbed32dd420beeeb2b4230aec846c4263117487d))
* **coverage:** hold the alias gate where its evidence is ([7cf2aa1](https://github.com/elct9620/beni/commit/7cf2aa1fc9d912f7e622689ba4a76acd8e51d402))
* **coverage:** reject a classification with nothing behind it ([2362939](https://github.com/elct9620/beni/commit/2362939397130d83bf942bd22a76e5cdd584c170))

## [0.10.0](https://github.com/elct9620/beni/compare/v0.9.0...v0.10.0) (2026-07-18)


### Features

* **beni:** measure the get_args specifier vocabulary as a coverage lens ([a1ea5df](https://github.com/elct9620/beni/commit/a1ea5df9ae53eafee8e44644c99522b76d115727))
* **beni:** read keyword arguments as a separate bucket ([a583b5e](https://github.com/elct9620/beni/commit/a583b5eb4dcb3b536aa08caf9a51248336067809))

## [0.9.0](https://github.com/elct9620/beni/compare/v0.8.1...v0.9.0) (2026-07-16)


### Features

* **beni:** add Array::entries index walk ([844ab18](https://github.com/elct9620/beni/commit/844ab18cf1ddd945856c693c6e9d3e80f1104ae6))
* **beni:** graduate owned rest-arg format projections ([b3063c2](https://github.com/elct9620/beni/commit/b3063c23bd8d710e4aea256c44996450c00a26ac))


### Reverts

* **beni:** withdraw owned rest-arg format projections ([d04fb52](https://github.com/elct9620/beni/commit/d04fb5241f072a19ef7e7fbd9fdd19a632211c4f))

## [0.8.1](https://github.com/elct9620/beni/compare/v0.8.0...v0.8.1) (2026-07-03)


### Bug Fixes

* **beni-sys:** reject flags.mak layouts the token scan cannot read ([bed80f1](https://github.com/elct9620/beni/commit/bed80f152a3f651a4d1df36813c9521110f9c566))
* **beni:** guard const and class-variable access on non-class receivers ([3e64ae8](https://github.com/elct9620/beni/commit/3e64ae820fd94accc48b35b111a2ab3a69a46c71))
* **beni:** mark set_pending_exc unsafe and pin the exception-slot contract ([d21ff98](https://github.com/elct9620/beni/commit/d21ff98dc1ec5daef6a2152dbda01a5cc4bfa589))
* **beni:** saturate out-of-width argc instead of truncating ([e30bede](https://github.com/elct9620/beni/commit/e30bede2426b45655e35213cb64db2f495d219eb))
* **beni:** walk instance variables against a protected snapshot ([3e38d4f](https://github.com/elct9620/beni/commit/3e38d4fd9065e1619699d1da5bd652c51e7823b9))

## [0.8.0](https://github.com/elct9620/beni/compare/v0.7.0...v0.8.0) (2026-06-21)


### ⚠ BREAKING CHANGES

* **beni:** the six symbol-name reads now return owned values — Mrb::sym_name / Symbol::name and Mrb::sym_dump / Symbol::dump return Option<String>, Mrb::sym_name_len / Symbol::name_bytes return Option<Vec<u8>>, where each previously returned a borrowed &'static str or &'static [u8].
* **beni:** `RClass::data_wrap` returns `Result<Value, Error>` instead of `Value`. Correct use against a marked class yields `Ok`; an unmarked class yields `Err` with the unwrapped value reclaimed.

### Features

* **api:** rank ungraduated C API by mrbgems usage ([81b2125](https://github.com/elct9620/beni/commit/81b21255f7e14d3f25c17a1ec0e79a00c08b85cb))
* **beni:** accept a symbol-or-name key for value dispatch ([e70eacb](https://github.com/elct9620/beni/commit/e70eacba390bd712d89e2f5f271e35114e478529))
* **beni:** graduate anonymous class and module creation ([2b49324](https://github.com/elct9620/beni/commit/2b493240d1954ff37c5deb40b3c7e65c612dc4ad))
* **beni:** graduate building an exception from a string value ([7b0a969](https://github.com/elct9620/beni/commit/7b0a96965e4f7b2a6e777a6f7c56b722bb496225))
* **beni:** graduate interning a runtime byte slice ([2be55ed](https://github.com/elct9620/beni/commit/2be55ed7dc57b3f89d5795b7e2b5fab379520120))
* **beni:** graduate iterating a value's instance variables ([8349ace](https://github.com/elct9620/beni/commit/8349acef3e9610f935c25befd5e07ce886b0ea5f))
* **beni:** graduate method removal ([721ca6d](https://github.com/elct9620/beni/commit/721ca6db03b43c2cdab47ef27bfe8ae7482f3d97))
* **beni:** graduate method undefinition ([ab429a0](https://github.com/elct9620/beni/commit/ab429a0aeb10d048a55e7fee6f82c89caee1b050))
* **beni:** graduate MRB_ARGS_NONE to the typed surface ([d442072](https://github.com/elct9620/beni/commit/d442072855e9fc1da13773f12e23b1fc838c42ce))
* **beni:** graduate no-copy static-buffer string construction ([c377e82](https://github.com/elct9620/beni/commit/c377e826dc7a630fa8d4c3f8bfc5393c3b188a8c))
* **beni:** graduate numeric conversion to the typed surface ([c7de524](https://github.com/elct9620/beni/commit/c7de5244e3375e8b838672687890a6991bd65755))
* **beni:** graduate optional method arity ([e469534](https://github.com/elct9620/beni/commit/e4695343f7796734544f8acec3834da257b1d37d))
* **beni:** graduate prepending a module ([50710ce](https://github.com/elct9620/beni/commit/50710ced88fcdfddd13c3741fcd7d85172360c96))
* **beni:** graduate string capacity construction and string append ([eca35bc](https://github.com/elct9620/beni/commit/eca35bcf93f1db3246d74ef75a196233563c43bd))
* **beni:** graduate string resize, concat, and substr ([3181343](https://github.com/elct9620/beni/commit/318134344cf35c5977f74311b9e3b4378b03859d))
* **beni:** graduate the argument-array read ([d439238](https://github.com/elct9620/beni/commit/d4392387b9d0c03af48dadbab4fd7c00ff2c7356))
* **beni:** graduate the argument-count error constructor ([dbb3711](https://github.com/elct9620/beni/commit/dbb3711e4737e7f1388d738aace593dd8f83e505))
* **beni:** graduate the array join ([2214780](https://github.com/elct9620/beni/commit/22147807d0b297d44e1b3cb9789eff36df41cd84))
* **beni:** graduate the array replace ([1996cc6](https://github.com/elct9620/beni/commit/1996cc6f2e714c1ab252428f38c5b1ba62f7d12a))
* **beni:** graduate the array resize and pair constructor ([a222f94](https://github.com/elct9620/beni/commit/a222f949e2f8cd89751b5e5cacbed5594813c4ac))
* **beni:** graduate the block method argument ([a570af0](https://github.com/elct9620/beni/commit/a570af023663c1a523e17b1ac51fa5494735df3e))
* **beni:** graduate the block-given predicate ([fbf9c5d](https://github.com/elct9620/beni/commit/fbf9c5de483d87de93cb5811e3fb2d5b8a57898f))
* **beni:** graduate the block-passing dispatch ([2c465de](https://github.com/elct9620/beni/commit/2c465de1764cc0b817fd3a68a7e840e65b803f03))
* **beni:** graduate the built-in exception-class lookup ([5181b46](https://github.com/elct9620/beni/commit/5181b4649245c2dbf8ecce3be5f5d75bf524e33a))
* **beni:** graduate the byte-equality test ([3dd0f72](https://github.com/elct9620/beni/commit/3dd0f726dc0f696a034c03a57ddfcff8805c9467))
* **beni:** graduate the C-string append ([85e517b](https://github.com/elct9620/beni/commit/85e517bd815acb615590fc739ec7f96601b011dd))
* **beni:** graduate the call-frame argument reads ([e3e5c1f](https://github.com/elct9620/beni/commit/e3e5c1faa43d4a392ea2992a9b0c3c262f4392e8))
* **beni:** graduate the class-handle real-class resolution ([2e00c8c](https://github.com/elct9620/beni/commit/2e00c8c08ed1634631e73b1ef0dcb252ea12449e))
* **beni:** graduate the class-variable presence test ([f47edbd](https://github.com/elct9620/beni/commit/f47edbd20f196ec72ea5e084b442e356f4ca2b2b))
* **beni:** graduate the class-variable read and instance-variable presence ([3b6997d](https://github.com/elct9620/beni/commit/3b6997d9f5273d2c3fc7ae300023b430f696fcb2))
* **beni:** graduate the class/module defined predicate ([17e71fd](https://github.com/elct9620/beni/commit/17e71fd16b883f4bc3327cefa07b49ef7d1f34c6))
* **beni:** graduate the constant removal ([41cf65a](https://github.com/elct9620/beni/commit/41cf65a8c77d877bba06c6eaec65aec0dea919c2))
* **beni:** graduate the context-free Ruby-source eval ([62c0d25](https://github.com/elct9620/beni/commit/62c0d25b32999fd8f1fdd78f9ae10b22b65ba6ca))
* **beni:** graduate the default to_s render ([61e7d72](https://github.com/elct9620/beni/commit/61e7d72d93e5625a0e0e081df5a479a52afd0a57))
* **beni:** graduate the direct constant presence test ([617c48b](https://github.com/elct9620/beni/commit/617c48b21904a01fd27de379c03fac3d806f9dfa))
* **beni:** graduate the float-to-integer conversion ([7880249](https://github.com/elct9620/beni/commit/7880249ea89393daeb0ee96a7b48cbc13a041427))
* **beni:** graduate the frozen-state precondition guard ([4cf74c4](https://github.com/elct9620/beni/commit/4cf74c4d24e868d521a016e1b9cc7b3d69e80ae9))
* **beni:** graduate the hash key-value iteration ([85d7dc9](https://github.com/elct9620/beni/commit/85d7dc908359b2e9e5a3e04daf834f9f470e08da))
* **beni:** graduate the in-place subsequence splice ([fe281cc](https://github.com/elct9620/beni/commit/fe281ccf666c434949aa0c7d39cc68ecbbe7d835))
* **beni:** graduate the instance-variable removal ([e9db9b8](https://github.com/elct9620/beni/commit/e9db9b8fe2a4c9a07761fb7feb568e6cdcd13b5e))
* **beni:** graduate the integer-to-string render ([153acfb](https://github.com/elct9620/beni/commit/153acfb614c3e5de5f8f9b2a074ae327b4879d7d))
* **beni:** graduate the intern presence test ([a6b76f9](https://github.com/elct9620/beni/commit/a6b76f962cd53d33fd69eb0e3174d7725198cfcb))
* **beni:** graduate the lenient integer parse ([92d58a3](https://github.com/elct9620/beni/commit/92d58a36d55ff94c8fa34b42f18358e50e63f91f))
* **beni:** graduate the module, range, and exception tag predicates ([9d8a46f](https://github.com/elct9620/beni/commit/9d8a46fa26ce6421c6ca39a64efe991c9d0bbbd7))
* **beni:** graduate the Mrb::rescue combinator ([2b2daab](https://github.com/elct9620/beni/commit/2b2daab9dcd893d55a83dd3374ba31d4ae48dd32))
* **beni:** graduate the namespaced module lookup ([aaade85](https://github.com/elct9620/beni/commit/aaade857940bb372c12d6e2084871ffdb03c6400))
* **beni:** graduate the no-arg GC triggers ([1b5e4c9](https://github.com/elct9620/beni/commit/1b5e4c99b5b7c7c97895c519977f959a4c128d05))
* **beni:** graduate the no-copy symbol intern ([80fcc90](https://github.com/elct9620/beni/commit/80fcc900f4b470f2eb285f047e792872c9edd526))
* **beni:** graduate the non-mutating string concatenation ([08b16f0](https://github.com/elct9620/beni/commit/08b16f0bb71fc6f16f24a197abbcb7f0d2e308dc))
* **beni:** graduate the numeric arithmetic family ([e55f378](https://github.com/elct9620/beni/commit/e55f3781bde8982ba0ac4264883d7a92411c6c7d))
* **beni:** graduate the numeric ensure-type coercions ([0b8303f](https://github.com/elct9620/beni/commit/0b8303fa126b0b5963270aded5428df72c4395a9))
* **beni:** graduate the preallocated-capacity hash construction ([7ef0852](https://github.com/elct9620/beni/commit/7ef08525d5922e7d988da4db7ff56942a166d6c6))
* **beni:** graduate the qualified class path read ([d3d0fd0](https://github.com/elct9620/beni/commit/d3d0fd0e4bd811b28513ddd412760fb8325a571d))
* **beni:** graduate the raising string-type coercion ([bd05c99](https://github.com/elct9620/beni/commit/bd05c9942d8fbcfb91a079a8ca13add89367140d))
* **beni:** graduate the Range slice computation ([e9be245](https://github.com/elct9620/beni/commit/e9be245b07b50a2584900ba10be555f068ac5b78))
* **beni:** graduate the singleton class read ([437304a](https://github.com/elct9620/beni/commit/437304a259901c2ca32cf8850cbce0900f997228))
* **beni:** graduate the splat coercion ([7bb6ec6](https://github.com/elct9620/beni/commit/7bb6ec6bc1ff2e24facd52479c7b151c83e9e1e4))
* **beni:** graduate the string C-string read ([bc8ba88](https://github.com/elct9620/beni/commit/bc8ba8815fccff7f17cb5eae3bdcda6258c903b6))
* **beni:** graduate the string float parse ([0603cc6](https://github.com/elct9620/beni/commit/0603cc68f03ce820ae7fd8ee1e940716b4c92bab))
* **beni:** graduate the string-intern read ([c03dead](https://github.com/elct9620/beni/commit/c03dead49b20bf5ceaf840b040313bedea3f93e8))
* **beni:** graduate the string-to-integer parse ([8770cb2](https://github.com/elct9620/beni/commit/8770cb26c42938d8c964cffa8dfe1cfdf4bf68ad))
* **beni:** graduate the substring search read ([3d4e6f4](https://github.com/elct9620/beni/commit/3d4e6f42a472037a1cdd9dd62feb379e118ce6d4))
* **beni:** graduate the symbol name and dump reads ([74e839a](https://github.com/elct9620/beni/commit/74e839a9866fd148e8938a9c156e346bd6ce8731))
* **beni:** graduate the symbol-keyed method alias ([5c535e4](https://github.com/elct9620/beni/commit/5c535e4c03de1bf7c8f0d84d6ff267ad8a5a76a4))
* **beni:** graduate the symbol-name string read ([c6f8e69](https://github.com/elct9620/beni/commit/c6f8e69b9e899aef8114f9188413e67fee4b40e8))
* **beni:** graduate the symbol-or-name define/get key ([95e9c56](https://github.com/elct9620/beni/commit/95e9c568d7381889b7a3284956d18e4511092a57))
* **beni:** graduate the top-level module lookup ([e05b4de](https://github.com/elct9620/beni/commit/e05b4de0af19c6d8c22f874a98a8827eab638d2a))
* **beni:** graduate the typed array and hash coercion ([bf218e0](https://github.com/elct9620/beni/commit/bf218e0fa7161158d755753dce8e80d6a31df51f))
* **beni:** graduate the typed comparison ([88f08d5](https://github.com/elct9620/beni/commit/88f08d587129714b81a293745b8ae2ac7ca6fd60))
* **beni:** graduate the typed range ([3000c85](https://github.com/elct9620/beni/commit/3000c854440477e65407f0466ca306330f97a319))
* **beni:** graduate the value object identity id ([3dcc1bc](https://github.com/elct9620/beni/commit/3dcc1bc4ab8c005be3f1db5dca960a8ce726c5f4))
* **beni:** graduate the value-to-symbol coercion ([4339d23](https://github.com/elct9620/beni/commit/4339d23487f92d18a188024b87d05d852516dae2))
* **beni:** graduate the variable write companions ([b5898a9](https://github.com/elct9620/beni/commit/b5898a9d013495a0329479a967bff95ba506376a))
* **beni:** record mrb_str_cat_lit on the typed surface ([fe602a0](https://github.com/elct9620/beni/commit/fe602a0e7132e39e7464980426a7cbd62776d932))


### Bug Fixes

* **beni:** contain a panicking payload drop in the GC release hook ([f9769dc](https://github.com/elct9620/beni/commit/f9769dccb9cdf42b0106ae889b3c3f6baf6ed21d))
* **beni:** copy class names out of mruby's GC-managed temporary ([0660194](https://github.com/elct9620/beni/commit/06601948059d9ae7774874b6ba459b254a1df03c))
* **beni:** copy symbol names out instead of borrowing the shared buffer ([91e5df9](https://github.com/elct9620/beni/commit/91e5df990ca64050168a67d81c38c837a2b344e1))
* **beni:** make data carrier wrapping fallible ([0b3ac32](https://github.com/elct9620/beni/commit/0b3ac32f8f0fcc2d3d4459d681d17f253afd2a1b))
* **beni:** protect Hash::each against the in-walk modify raise ([7b66c82](https://github.com/elct9620/beni/commit/7b66c82f791e6152d0e8338830e0f16b632ead90))
* **beni:** rank Value::cmp by the sign of &lt;=&gt;, not its magnitude ([a0deab4](https://github.com/elct9620/beni/commit/a0deab4936072b2f7bfe92535905e96f28ae9b04))
* **beni:** saturate out-of-width range length instead of wrapping ([4b58218](https://github.com/elct9620/beni/commit/4b582185eafdf0d09e6886d536231da4f8efe10b))
* **beni:** saturate out-of-width substr/index offsets instead of wrapping ([bdb1461](https://github.com/elct9620/beni/commit/bdb1461f40743e7b34420fa701a026a1393fbd61))

## [0.7.0](https://github.com/elct9620/beni/compare/v0.6.1...v0.7.0) (2026-06-14)


### Features

* **beni:** add Error::new for handler-authored exceptions ([4842496](https://github.com/elct9620/beni/commit/48424965e4c771c2b9097e63ce973c42799a79a7))
* **beni:** convert an mruby string to owned bytes ([ec5e175](https://github.com/elct9620/beni/commit/ec5e1756d1c6bb7620403c0cf38fe61ac13ad5e4))
* **beni:** graduate array index-write and capacity/slice construction ([68af55d](https://github.com/elct9620/beni/commit/68af55d3330020356aaaf3c202f7e85c251c1aa8))
* **beni:** graduate module functions; record class-method alignment ([c7c6c47](https://github.com/elct9620/beni/commit/c7c6c472c05a09830e7d022b4a1bc27c267e773b))
* **beni:** graduate module inclusion onto the Module trait ([c751c3f](https://github.com/elct9620/beni/commit/c751c3f152a9f8384788e6fb4467cb2bf44effab))
* **beni:** graduate string append and owned-String conversion ([6035360](https://github.com/elct9620/beni/commit/60353601fd04f5d94524b5bb73ce80a304107ad8))
* **beni:** graduate the typed array's remove/extend/clear/dup surface ([842d4f2](https://github.com/elct9620/beni/commit/842d4f227be6ea0f71c09691d5ef1b3e0e439165))
* **beni:** graduate the typed hash's clear onto the Hash surface ([a1ef297](https://github.com/elct9620/beni/commit/a1ef297dab8e0463462f78849b099a8dde78ba8c))
* **beni:** graduate the typed hash's read, fetch, delete, and merge surface ([4af31f1](https://github.com/elct9620/beni/commit/4af31f1d2589c334c3c7204f74907c44c86d0b85))
* **beni:** graduate the typed string's dup and byte compare ([05ea9ef](https://github.com/elct9620/beni/commit/05ea9ef4793411c4f7ace2352b3a17e38075bae1))
* **beni:** graduate the typed value's inspect render ([e6f7bb0](https://github.com/elct9620/beni/commit/e6f7bb042aee9869b94aa338ab7346bd61f13822))
* **beni:** graduate the value reflection surface (class, is_a?, freeze) ([66f4dfd](https://github.com/elct9620/beni/commit/66f4dfd24daeb4d060ddb492da6533f640ac1a6f))
* **beni:** graduate value comparison (==, eql?, identity) ([f12c645](https://github.com/elct9620/beni/commit/f12c6459929c053e80efc9333139f3688bed42ec))
* **beni:** introduce RString and graduate string ops onto it ([d71c093](https://github.com/elct9620/beni/commit/d71c0939e9e3d6bd9a7f7577765bc03095eef489))
* **beni:** report an RString's byte length on the typed surface ([47c4b48](https://github.com/elct9620/beni/commit/47c4b4830d2a6419cc9fa59fcab35606c9b7b2f8))
* **coverage:** drop non-embedder macros, credit tag predicates ([5c6b656](https://github.com/elct9620/beni/commit/5c6b65670412eb4d7bb3c8e67d9c46c4d39e604a))


### Bug Fixes

* **beni:** make data_reinit a safe no-op on a non-carrier value ([e5339f2](https://github.com/elct9620/beni/commit/e5339f22a0b8d253ff361a5764a51375f9edae2f))
* **beni:** normalize a symbol toolchain name like a target ([ff1beb7](https://github.com/elct9620/beni/commit/ff1beb746c44cf298a6c88e22b600b6a7a5774d9))
* **beni:** protect str_cat against a frozen receiver ([9b78cc3](https://github.com/elct9620/beni/commit/9b78cc3f51ae0f78115fd6b9285931d6e083c044))
* **beni:** protect the dispatching and mutating typed ops against raises ([8b83ab9](https://github.com/elct9620/beni/commit/8b83ab936d5f696e0fb58b343af7dedffd3776e0))
* **beni:** read a String subclass to_s result by tag ([66589b9](https://github.com/elct9620/beni/commit/66589b9ff21f57982250f9de5ec18ce3b13b534a))
* **beni:** route class obj_new through protect ([124cd29](https://github.com/elct9620/beni/commit/124cd29288ed4f5c42a151888350e248df48e58e))
* **beni:** route Hash::get through protect ([e0a9c92](https://github.com/elct9620/beni/commit/e0a9c92e42f06e9d09b977de4975c4c81dc4327e))
* **beni:** route value dup, clone, and string coercion through protect ([3ac8cc2](https://github.com/elct9620/beni/commit/3ac8cc2cb3bf8a4bc6a44d7ecad8b4f7cdcf9385))
* **beni:** route value iv_set and const_get through protect ([d46f18c](https://github.com/elct9620/beni/commit/d46f18cdcab51e8907123a405cf7225ee21f505c))
* **beni:** saturate the exception message length like the string factory ([11eb7b9](https://github.com/elct9620/beni/commit/11eb7b91bb7f3b935fbdd1e4ca5863b0d4ba8a8c))
* **coverage:** credit is_integer to integer_p, not fixnum_p ([32f064f](https://github.com/elct9620/beni/commit/32f064fe810b2181b826251b447dbfc16208cf31))
* **coverage:** label trait graduations by their trait ([be598c6](https://github.com/elct9620/beni/commit/be598c6b4e59a885a6eaae08ee64c3900c9cb198))

## [0.6.1](https://github.com/elct9620/beni/compare/v0.6.0...v0.6.1) (2026-06-11)


### Bug Fixes

* **wasi:** target wasm32-wasip1 instead of the deprecated wasi triple ([9603c38](https://github.com/elct9620/beni/commit/9603c385b77e2349400c459c5073cac73922a4af))

## [0.6.0](https://github.com/elct9620/beni/compare/v0.5.0...v0.6.0) (2026-06-09)


### Features

* **beni:** graduate object dup and clone onto Value ([fd5c9c7](https://github.com/elct9620/beni/commit/fd5c9c704af3d63bbdf6c583078f779ba1985a8d))
* **beni:** install a Rust payload into a bare data carrier ([d4c059d](https://github.com/elct9620/beni/commit/d4c059dd7d5c3190e93fef7e332ea7fc258f1e27))
* **beni:** read mruby booleans through the typed surface ([6b847fc](https://github.com/elct9620/beni/commit/6b847fce127bf244bb14867fa5ad95c4b47a21fb))
* **coverage:** track mruby C API binding coverage ([c71f832](https://github.com/elct9620/beni/commit/c71f832ed05616d8545076d143d7a27ac14bad08))

## [0.5.0](https://github.com/elct9620/beni/compare/v0.4.0...v0.5.0) (2026-06-08)


### Features

* **beni:** add a typed Symbol newtype ([d38d44c](https://github.com/elct9620/beni/commit/d38d44cc70e39046be87eec8ca3ced8b09da81af))
* **beni:** add Array::len and is_empty ([ad43e0b](https://github.com/elct9620/beni/commit/ad43e0bbaf346fbcad1af0ee6d7a7338ee2cf3a4))
* **beni:** add Module::alias_method ([8f0e176](https://github.com/elct9620/beni/commit/8f0e17693b7cb87f93dd21d5274dbcc360e3763a))
* **beni:** add String and block-rest get_args formats ([ac3272d](https://github.com/elct9620/beni/commit/ac3272da4ba76b12681b1de42648bc96349a881c))
* **beni:** expose string, constant, and exception seams ([a8b702f](https://github.com/elct9620/beni/commit/a8b702ff92549308c2f22d698d7976d85976cd85))
* **beni:** wrap Rust state behind a Ruby class via CDATA ([964fedf](https://github.com/elct9620/beni/commit/964fedf92880cef96a8f61b651b9a189fdccf69f))

## [0.4.0](https://github.com/elct9620/beni/compare/v0.3.0...v0.4.0) (2026-06-08)


### Features

* **beni:** add a typed Proc handle with a protected yield ([e69aee7](https://github.com/elct9620/beni/commit/e69aee7ca572c2aac1e8ec9c24912f854934f5ee))
* **beni:** expose the break view and current call-info index ([30161c6](https://github.com/elct9620/beni/commit/30161c6bf58d6bc277546ae8f39aa3dc299d8425))

## [0.3.0](https://github.com/elct9620/beni/compare/v0.2.0...v0.3.0) (2026-06-07)


### ⚠ BREAKING CHANGES

* **beni:** take Array::entry's index as isize

### Features

* **beni:** add checked FromValue downcast for RClass ([b21db5b](https://github.com/elct9620/beni/commit/b21db5b553f584ddd460733a2db37bb7e2fec8e2))
* **beni:** add checked FromValue downcasts for Array and Hash ([eb30b0a](https://github.com/elct9620/beni/commit/eb30b0ace3e821d0cf1a6071360958c76dbf616e))
* **beni:** take Array::entry's index as isize ([0c43f9c](https://github.com/elct9620/beni/commit/0c43f9c0282ec22b4646e20485a6f7f3fd7c76b1))

## [0.2.0](https://github.com/elct9620/beni/compare/v0.1.0...v0.2.0) (2026-06-07)


### Features

* **beni:** add ArenaScope for GC arena bracketing ([ec8e1e4](https://github.com/elct9620/beni/commit/ec8e1e416e3a4dc2433281dfe9945916fcf98081))
* **beni:** add Module::define_private_method ([86c5d24](https://github.com/elct9620/beni/commit/86c5d241aea6ecd27d73bcdcf37678d07fa054fc))
* **beni:** add Mrb::gv_get as the read counterpart of gv_set ([55f1bf0](https://github.com/elct9620/beni/commit/55f1bf024f1ab761450f602f9aa2f2f29932d25d))

## 0.1.0 (2026-06-06)


### ⚠ BREAKING CHANGES

* require Ruby >= 3.3
* **beni-sys:** align bindgen with the archive via libmruby.flags.mak
* **beni:** default the build to mruby's upstream config, not the repo's

### Features

* add Beni::Builder driving mruby's own rake ([2be29d3](https://github.com/elct9620/beni/commit/2be29d3d1fa353804413b92203758232796fad3b))
* add Beni::Tasks exposing the beni:* rake namespace ([2833c23](https://github.com/elct9620/beni/commit/2833c23a7a01efea185cfcd165f4499e5ffc0cf7))
* add RBS type checking and Claude Code quality hooks ([707e692](https://github.com/elct9620/beni/commit/707e6920f26b21ff4a67f8a31691fc21e1d5dd81))
* **beni-sys:** align bindgen with the archive via libmruby.flags.mak ([8d019dc](https://github.com/elct9620/beni/commit/8d019dc40fb0c6f7cf5b4139ac27b6a3b7d1459a))
* **beni:** compile the full wrapper API surface in placeholder mode ([00a429d](https://github.com/elct9620/beni/commit/00a429dfe524b7daaeb72765841136e2e92ed83a))
* **beni:** generate self-contained build configs via rake beni:config ([51c04c2](https://github.com/elct9620/beni/commit/51c04c214a1cc5b2766b68a1e54937cf00a5a69d))
* **beni:** register typed Rust functions with method! and seal the panic boundary ([b1706a2](https://github.com/elct9620/beni/commit/b1706a2aa2aa9c8550846ea2e4d139720ec1aa34))
* **beni:** ship Ruby surfaces as Gem implementations ([37b6260](https://github.com/elct9620/beni/commit/37b6260b235b4510d145ce8dd933e2f62bf265d8))
* **beni:** surface mruby rejections as Err through magnus-shaped handles ([ccd2809](https://github.com/elct9620/beni/commit/ccd280974700e3c3943e541c4bf72260eaad74be))
* **config:** generate the build config from the staged upstream default ([5429c54](https://github.com/elct9620/beni/commit/5429c542ceb58456be8b529c1422d4efe18ded07))
* **dsl:** add the declarative configuration vocabulary and resolution ([a8cbe48](https://github.com/elct9620/beni/commit/a8cbe483e7ea877ae59277056ffae6f282c5fe54))
* port kobako's rake chain as the compile-verification harness ([a0e69f2](https://github.com/elct9620/beni/commit/a0e69f20609fb293b317f4ee206169dd3f543f37))
* port the vendor pipeline into Beni::Vendor ([4387e6b](https://github.com/elct9620/beni/commit/4387e6be8432975ebf69cdcd2c35bd02d38060d4))
* ship the mruby build configs with the gem ([88d79d4](https://github.com/elct9620/beni/commit/88d79d4bbc4f28c12a767ae078d8ea6775e0fdc3))
* **sys:** make archive discovery env-driven with no vendor fallback ([389d608](https://github.com/elct9620/beni/commit/389d6088644559ac3f53505b4fe9bfcc5f25b298))
* **tasks:** switch Beni::Tasks to the declarative DSL ([7eaf07f](https://github.com/elct9620/beni/commit/7eaf07f8f2b6b57f6cb93aa37edebe680ee0b7b9))
* **test:** add default_host consumer-scenario harness ([9d7d6d3](https://github.com/elct9620/beni/commit/9d7d6d3b339bcda266643ce3535efeb9b720cf0d))
* **test:** exercise the generate-config chain as a consumer scenario ([2df1490](https://github.com/elct9620/beni/commit/2df1490ee19b161d9d8fb171d69669c7016c8fdd))
* **vendor:** stage the wasi toolchain file into the mruby tree ([e081b69](https://github.com/elct9620/beni/commit/e081b694dfbe45b35ac58e45eb22fd5fe2997447))
* **vendor:** vendor built-in version-checksum pairs and inject selection into toolchains ([b3edf10](https://github.com/elct9620/beni/commit/b3edf103351814f8e67d7d2a3f4fbf5fff6ec223))


### Bug Fixes

* **beni:** gate Mrb's repr(transparent) on mruby_linked, not wasm32 ([7d8c949](https://github.com/elct9620/beni/commit/7d8c9499e1365e6bb2c6551d1e918738163db1cb))
* **beni:** prefix the remaining runtime errors for CI log grepping ([ffd799a](https://github.com/elct9620/beni/commit/ffd799a67bcdc1ca9dbb92d106c14f333afe14b8))
* **beni:** treat init-failed mruby states and missing configs as errors ([e4c0bf5](https://github.com/elct9620/beni/commit/e4c0bf5c406717c7129901a11d5fb2791b33bf3e))
* **beni:** type mrb_get_args count out-params as mrb_int, not c_int ([b21ee22](https://github.com/elct9620/beni/commit/b21ee225577d6b2bba8176836e426e7e25611b93))
* **gemspec:** give source_code_uri its own URL ([3d3da60](https://github.com/elct9620/beni/commit/3d3da6092d0c7f222558a822f3b7c5c1660d0ff0))
* **gemspec:** ship only the consumer-facing files and link the changelog ([176f18a](https://github.com/elct9620/beni/commit/176f18a77fb01f18502a0e0b6c1b237470e0d0fc))
* **release:** pin the first release to 0.1.0 and drop the dead lock updaters ([5bd6106](https://github.com/elct9620/beni/commit/5bd61065d61f3e00cfbd6918d7dd803f2e9e11b4))


### Miscellaneous Chores

* require Ruby &gt;= 3.3 ([de636e8](https://github.com/elct9620/beni/commit/de636e87163474f84f19e7163f22c51a1ec9dc22))


### Code Refactoring

* **beni:** default the build to mruby's upstream config, not the repo's ([0cafae1](https://github.com/elct9620/beni/commit/0cafae18e17350c0cbbd5d0048c1131e450cd573))
