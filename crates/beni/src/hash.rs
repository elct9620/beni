//! Typed `RHash` newtype around a Hash-tagged `Value`.
//!
//! `RHash` is `#[repr(transparent)]` over `Value` (which is itself
//! `#[repr(transparent)]` over `mrb_value`). The two share their
//! in-memory layout — `RHash` is exactly an `mrb_value` known to carry
//! an mruby `Hash`. Construction is by explicit unchecked cast from
//! `Value`; element operations cluster on the resulting newtype.
//!
//! Mirrors magnus's `src/r_hash.rs`: factories live on `Ruby` /
//! `Mrb`, per-hash ops (`aset`, `aref`, `foreach`) live here.

use crate::{
    sys::AsRawValue, Error, IntoValue, Mrb, RArray, ReprValue, TryConvert, TryConvertOwned,
    TryIntoValue, Value,
};
use beni_sys as sys;

/// Signal an `RHash::foreach` closure returns to steer the iteration. Mirrors
/// magnus's `ForEach`, minus its CRuby-only `Delete` (mruby's
/// `mrb_hash_foreach` has no delete-and-continue path).
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum ForEach {
    /// Visit the remaining pairs.
    Continue,
    /// End the iteration before the remaining pairs.
    Stop,
}

/// Typed handle on an mruby `Hash`. `#[repr(transparent)]` over
/// `Value` so the C ABI is preserved.
///
/// Construct via `Mrb::hash_new` (fresh hash), the checked
/// `FromValue` downcast (`RHash::from_value`, tag-discriminated), or
/// `RHash::from_value_unchecked` (assert that a `Value` you
/// already hold is Hash-tagged). Round-trip back to a generic
/// `Value` via `ReprValue::as_value` for APIs that take any value.
#[repr(transparent)]
#[derive(Copy, Clone)]
pub struct RHash(pub(crate) Value);

impl RHash {
    /// Wrap a `Value` that the caller has already determined to be
    /// Hash-tagged (e.g. via a `classname` check or because it came
    /// straight from `mrb_hash_new` / a host hash decoder).
    ///
    /// # Safety
    ///
    /// `v` must be Hash-tagged. Operating on a non-Hash value
    /// through this newtype is undefined per mruby's macro contract.
    #[inline]
    pub unsafe fn from_value_unchecked(v: Value) -> Self {
        Self(v)
    }

    /// `mrb_hash_set(mrb, self, key, val)` — assign `key => val`. Assigning
    /// into a frozen hash raises `FrozenError`, and storing a key runs its
    /// Ruby `hash`/`eql?` which may raise; the call runs under exception
    /// protection, so either raise is returned as `Err` rather than
    /// long-jumping. Mirrors magnus's `RHash::aset`.
    #[inline]
    pub fn aset<K: TryIntoValue, V: TryIntoValue>(
        self,
        mrb: &Mrb,
        key: K,
        val: V,
    ) -> Result<(), Error> {
        let key = key.try_into_value(mrb)?;
        let val = val.try_into_value(mrb)?;
        mrb.protect_unit(|mrb| {
            // SAFETY: `mrb` is alive inside the protect frame; `self`
            // is Hash-tagged by the `from_value_unchecked` contract;
            // `key` and `val` originate from the same VM.
            // `mrb_hash_set` calls `hash_modify` (raises `FrozenError`
            // on a frozen hash) and may run the key's `hash`/`eql?` —
            // either caught by `protect` into `Err`.
            unsafe { sys::mrb_hash_set(mrb.as_ptr(), self.0.as_raw(), key.as_raw(), val.as_raw()) };
        })
    }

    /// `mrb_hash_get(mrb, self, key)` — the value for `key`, or the
    /// hash's default when absent, converted to `U`. The lookup runs the
    /// key's `hash`/`eql?`, and an absent key runs the hash's `default`;
    /// either may raise, so the call runs under exception protection and
    /// returns that as `Err`, as does a value `U` rejects. Mirrors
    /// magnus's `RHash::aref`.
    #[inline]
    pub fn aref<K: TryIntoValue, U: TryConvert>(self, mrb: &Mrb, key: K) -> Result<U, Error> {
        let key = key.try_into_value(mrb)?;
        let v = mrb.protect(|mrb| {
            // SAFETY: as `has_key`; `mrb_hash_get` runs the key's
            // `hash`/`eql?` and an absent-key `default` lookup, both of
            // which may raise — caught by `protect`.
            Value::from_raw_unchecked(unsafe {
                sys::mrb_hash_get(mrb.as_ptr(), self.0.as_raw(), key.as_raw())
            })
        })?;
        U::try_convert(v, mrb)
    }

    /// `mrb_hash_keys(mrb, self)` — the keys as a typed `RArray`, Ruby's
    /// `Hash#keys`. It dispatches nothing; a hash holding more pairs than
    /// the archive's array length limit admits returns an `Err` carrying
    /// mruby's `ArgumentError`.
    #[inline]
    pub fn keys(self, mrb: &Mrb) -> Result<RArray, Error> {
        mrb.protect(|mrb| {
            // SAFETY: `mrb` is alive inside the protect frame and `self`
            // is Hash-tagged by the newtype contract; `mrb_hash_keys`
            // raises past the length limit, caught by `protect`, and
            // otherwise returns an Array-tagged value.
            unsafe {
                RArray::from_value_unchecked(Value::from_raw_unchecked(sys::mrb_hash_keys(
                    mrb.as_ptr(),
                    self.0.as_raw(),
                )))
            }
        })
    }

    /// `mrb_hash_values(mrb, self)` — the values as a typed `RArray`,
    /// Ruby's `Hash#values`, failing as `keys` does.
    #[inline]
    pub fn values(self, mrb: &Mrb) -> Result<RArray, Error> {
        mrb.protect(|mrb| {
            // SAFETY: as `keys`, for `mrb_hash_values`.
            unsafe {
                RArray::from_value_unchecked(Value::from_raw_unchecked(sys::mrb_hash_values(
                    mrb.as_ptr(),
                    self.0.as_raw(),
                )))
            }
        })
    }

    /// `mrb_hash_size` — the number of entries, Ruby's `Hash#size`.
    /// Mirrors magnus's `RHash::len`. A pure read that never fails.
    #[inline]
    pub fn len(self) -> usize {
        // SAFETY: `self` is Hash-tagged by the contract; the shim reads
        // only the entry count.
        (unsafe { sys::mrb_rhash_size_func(self.0.as_raw()) }) as usize
    }

    /// `mrb_hash_empty_p` — whether the hash holds no entries, Ruby's
    /// `Hash#empty?`. Mirrors magnus's `RHash::is_empty`.
    #[inline]
    pub fn is_empty(self) -> bool {
        self.len() == 0
    }

    /// `mrb_hash_key_p(mrb, self, key)` — whether `key` is present,
    /// Ruby's `Hash#has_key?`, the method `mrb_hash_has_key` implements.
    /// Testing a key runs its `hash`/`eql?`, which may raise; the call runs
    /// under exception protection, so that raise is returned as `Err`.
    #[inline]
    pub fn has_key<K: TryIntoValue>(self, mrb: &Mrb, key: K) -> Result<bool, Error> {
        let key = key.try_into_value(mrb)?;
        mrb.protect(|mrb| {
            // SAFETY: `mrb` is alive in the protect frame; `self` is
            // Hash-tagged and `key` shares the VM. `mrb_hash_key_p`
            // runs the key's `hash`/`eql?` and may raise — caught by
            // `protect`.
            let present =
                unsafe { sys::mrb_hash_key_p(mrb.as_ptr(), self.0.as_raw(), key.as_raw()) };
            present.into_value(mrb)
        })
        .map(|v| v.to_bool())
    }

    /// `mrb_hash_fetch(mrb, self, key, default)` — the value for `key`, or
    /// `default` when absent, converted to `V`, without running the hash's
    /// own default. The lookup runs the key's `hash`/`eql?`, which may raise;
    /// the call runs under exception protection, so that raise is returned as
    /// `Err`, as is a value `V` rejects. Mirrors magnus's `RHash::lookup2`.
    #[inline]
    pub fn lookup2<K: TryIntoValue, D: TryIntoValue, V: TryConvert>(
        self,
        mrb: &Mrb,
        key: K,
        default: D,
    ) -> Result<V, Error> {
        let key = key.try_into_value(mrb)?;
        let default = default.try_into_value(mrb)?;
        let v = mrb.protect(|mrb| {
            // SAFETY: as `has_key`; `mrb_hash_fetch` runs the key's
            // `hash`/`eql?` and may raise — caught by `protect`.
            Value::from_raw_unchecked(unsafe {
                sys::mrb_hash_fetch(
                    mrb.as_ptr(),
                    self.0.as_raw(),
                    key.as_raw(),
                    default.as_raw(),
                )
            })
        })?;
        V::try_convert(v, mrb)
    }

    /// `mrb_hash_delete_key(mrb, self, key)` — remove `key` and return
    /// its former value, or `nil` when absent, Ruby's `Hash#delete`.
    /// Deletion mutates the hash and runs the key's `hash`/`eql?`; a
    /// frozen receiver or a raising key returns an `Err`, as does a
    /// former value `U` rejects. Mirrors magnus's `RHash::delete`.
    #[inline]
    pub fn delete<K: TryIntoValue, U: TryConvert>(self, mrb: &Mrb, key: K) -> Result<U, Error> {
        let key = key.try_into_value(mrb)?;
        let v = mrb.protect(|mrb| {
            // SAFETY: as `aset`; `mrb_hash_delete_key` modifies the hash
            // (raises `FrozenError` when frozen) and runs the key's
            // `hash`/`eql?` — caught by `protect`.
            Value::from_raw_unchecked(unsafe {
                sys::mrb_hash_delete_key(mrb.as_ptr(), self.0.as_raw(), key.as_raw())
            })
        })?;
        U::try_convert(v, mrb)
    }

    /// `mrb_hash_merge(mrb, self, other)` — fold `other`'s entries into
    /// this hash, Ruby's `Hash#update`. Merging mutates the receiver and
    /// runs each key's `hash`/`eql?`; a frozen receiver or a raising key
    /// returns an `Err`.
    #[inline]
    pub fn update(self, mrb: &Mrb, other: RHash) -> Result<(), Error> {
        mrb.protect_unit(|mrb| {
            // SAFETY: as `aset`; `self` and `other` are Hash-tagged and
            // share the VM. `mrb_hash_merge` modifies `self` (raises
            // `FrozenError` when frozen) and runs each key's
            // `hash`/`eql?` — caught by `protect`.
            unsafe { sys::mrb_hash_merge(mrb.as_ptr(), self.0.as_raw(), other.0.as_raw()) };
        })
    }

    /// `mrb_hash_clear(mrb, self)` — remove all entries, Ruby's
    /// `Hash#clear`. Clearing a frozen hash raises `FrozenError`,
    /// returned here as `Err`.
    #[inline]
    pub fn clear(self, mrb: &Mrb) -> Result<(), Error> {
        mrb.protect_unit(|mrb| {
            // SAFETY: `mrb` is alive inside the protect frame; `self` is
            // Hash-tagged by the `from_value_unchecked` contract.
            // `mrb_hash_clear` calls `hash_modify`, which raises
            // `FrozenError` on a frozen hash — caught by `protect` into
            // `Err`.
            unsafe { sys::mrb_hash_clear(mrb.as_ptr(), self.0.as_raw()) };
        })
    }

    /// `mrb_hash_dup(mrb, self)` — a shallow copy, Ruby's `Hash#dup`. It
    /// does not mutate the receiver, so it never fails.
    #[inline]
    pub fn dup(self, mrb: &Mrb) -> RHash {
        // SAFETY: `self` is Hash-tagged by the contract; `mrb_hash_dup`
        // returns a fresh Hash-tagged value, so the unchecked wrap is
        // sound.
        unsafe {
            RHash::from_value_unchecked(Value::from_raw_unchecked(sys::mrb_hash_dup(
                mrb.as_ptr(),
                self.0.as_raw(),
            )))
        }
    }

    /// `mrb_hash_foreach(mrb, self, …)` — visit each pair in insertion order,
    /// converted through `TryConvert` into the types `func` takes. `func`
    /// returns `ForEach::Continue` to proceed, `ForEach::Stop` to end the
    /// iteration, or an `Err`, which ends it and is returned here. Mirrors
    /// magnus's `RHash::foreach`, without its `Delete`: `mrb_hash_foreach`
    /// has no path to delete the pair it stands on.
    ///
    /// A pair that fails its conversion ends the iteration with that `Err`,
    /// and a panic in `func` or a conversion ends it with an `Err` carrying
    /// the panic's message, never unwinding into mruby's frames. The
    /// iteration dispatches no Ruby of its own. A visit — a pair's conversion
    /// and the `func` call on it — that changes the hash's pairs ends the
    /// iteration with the `Err` `mrb_hash_foreach` raises for it, unless
    /// `func` returned an `Err` or panicked on that visit; where the
    /// iteration goes on, it visits unspecified pairs, each one the hash held
    /// during the iteration. Each pair handed to `func` stays reachable as
    /// every value handed to Rust does, even once this hash lets it go.
    #[inline]
    pub fn foreach<F, K, V>(self, mrb: &Mrb, mut func: F) -> Result<(), Error>
    where
        F: FnMut(K, V) -> Result<ForEach, Error>,
        K: TryConvert,
        V: TryConvert,
    {
        self.foreach_values(mrb, Some(self.pair_buffer(mrb)?), |key, val| {
            func(K::try_convert(key, mrb)?, V::try_convert(val, mrb)?)
        })
    }

    /// The pairs, each key and value converted through `TryConvert`, as a
    /// Rust hash map, or the first `Err`. Mirrors magnus's
    /// `RHash::to_hash_map`.
    pub fn to_hash_map<K, V>(self, mrb: &Mrb) -> Result<std::collections::HashMap<K, V>, Error>
    where
        K: TryConvertOwned + Eq + core::hash::Hash,
        V: TryConvertOwned,
    {
        self.converted_pairs(mrb)
    }

    /// The pairs, each key and value converted through `TryConvert`, as a
    /// Rust ordered map, or the first `Err`. Mirrors magnus's
    /// `RHash::to_btree_map`.
    pub fn to_btree_map<K, V>(self, mrb: &Mrb) -> Result<std::collections::BTreeMap<K, V>, Error>
    where
        K: TryConvertOwned + Ord,
        V: TryConvertOwned,
    {
        self.converted_pairs(mrb)
    }

    /// Convert each pair as the iteration visits it. The converted pair holds
    /// no `Value`, so the pair holds the arena only while it converts.
    fn converted_pairs<K, V, C>(self, mrb: &Mrb) -> Result<C, Error>
    where
        K: TryConvertOwned,
        V: TryConvertOwned,
        C: Default + Extend<(K, V)>,
    {
        let mut pairs = C::default();
        self.foreach_values(mrb, None, |key, val| {
            let scope = mrb.arena_scope();
            let converted = K::try_convert(mrb.gc_protect(key), mrb).and_then(|key| {
                let val = V::try_convert(mrb.gc_protect(val), mrb)?;
                pairs.extend(core::iter::once((key, val)));
                Ok(())
            });
            scope.escape(converted).map(|()| ForEach::Continue)
        })?;
        Ok(pairs)
    }

    /// An empty Array with room for every pair, key then value, hidden
    /// from Ruby so no visit can take back what it holds.
    fn pair_buffer(self, mrb: &Mrb) -> Result<RArray, Error> {
        mrb.ary_hidden_new_capa(2 * self.len())
    }

    /// Run `func` over each pair, pushing each pair into `buffer` first when
    /// one is given. A `func` `Err` or panic stops the iteration and outranks
    /// the error `mrb_hash_foreach` raises.
    fn foreach_values<F>(self, mrb: &Mrb, buffer: Option<RArray>, func: F) -> Result<(), Error>
    where
        F: FnMut(Value, Value) -> Result<ForEach, Error>,
    {
        #[cfg(mruby_lt_4_1)]
        let result = match buffer {
            Some(buffer) => Ok(buffer),
            None => self.pair_buffer(mrb),
        }
        .and_then(|snapshot| self.foreach_snapshot(mrb, snapshot, func));
        #[cfg(mruby_gte_4_1)]
        let result = self.foreach_live(mrb, buffer, func);
        result
    }

    /// Iterate over a copy of the pairs. mruby before 4.1 counts its
    /// iteration down from the size it read at the start, so a visit that
    /// deletes a pair ahead of it would send the live iteration past the
    /// hash's entries. The copy lands in `snapshot`, which keeps every pair
    /// reachable. The arena the visits grow is released when the iteration
    /// returns, as the protect frame around `mrb_hash_foreach` releases it.
    #[cfg(mruby_lt_4_1)]
    fn foreach_snapshot<F>(self, mrb: &Mrb, snapshot: RArray, func: F) -> Result<(), Error>
    where
        F: FnMut(Value, Value) -> Result<ForEach, Error>,
    {
        let scope = mrb.arena_scope();
        scope.escape(self.iter_snapshot(mrb, snapshot, func))
    }

    /// Run `func` over the copy of the pairs `snapshot` takes.
    #[cfg(mruby_lt_4_1)]
    fn iter_snapshot<F>(self, mrb: &Mrb, snapshot: RArray, mut func: F) -> Result<(), Error>
    where
        F: FnMut(Value, Value) -> Result<ForEach, Error>,
    {
        self.foreach_live(mrb, Some(snapshot), |_, _| Ok(ForEach::Continue))?;
        for pair in 0..snapshot.len() / 2 {
            // SAFETY: the copy holds two entries per pair and nothing else
            // reaches it, so both indices are in bounds; `snapshot` sits in
            // the caller's arena, keeping both entries reachable.
            let (key, val) = unsafe {
                (
                    snapshot.entry_unprotected(2 * pair),
                    snapshot.entry_unprotected(2 * pair + 1),
                )
            };
            if call_func(&mut func, key, val)? == ForEach::Stop {
                break;
            }
        }
        Ok(())
    }

    /// Run `func` over each pair through `mrb_hash_foreach` under exception
    /// protection, pushing each pair into `buffer` first when one is given. A
    /// `func` `Err` or panic is kept and stops the iteration, then is
    /// returned once the iteration returns, ahead of whatever mruby's guard
    /// raised.
    fn foreach_live<F>(self, mrb: &Mrb, buffer: Option<RArray>, func: F) -> Result<(), Error>
    where
        F: FnMut(Value, Value) -> Result<ForEach, Error>,
    {
        struct Iteration<F> {
            func: F,
            buffer: Option<RArray>,
            error: Option<Error>,
        }

        // A raise long-jumps across this frame only from the pushes, so it
        // holds no value that needs dropping; the visit runs one frame up.
        unsafe extern "C" fn trampoline<F>(
            mrb: *mut sys::mrb_state,
            key: sys::mrb_value,
            val: sys::mrb_value,
            data: *mut core::ffi::c_void,
        ) -> core::ffi::c_int
        where
            F: FnMut(Value, Value) -> Result<ForEach, Error>,
        {
            // SAFETY: `data` is the `&mut Iteration<F>` handed to
            // `mrb_hash_foreach` below, borrowed for the iteration on this
            // thread.
            let iteration: &mut Iteration<F> = unsafe { &mut *(data as *mut Iteration<F>) };
            if let Some(buffer) = iteration.buffer {
                // SAFETY: `mrb` is the live state driving the iteration and
                // `buffer` an Array from it; a push that raises long-jumps to
                // the iteration's protect frame across no value needing a
                // drop.
                unsafe {
                    sys::mrb_ary_push(mrb, buffer.as_raw(), key);
                    sys::mrb_ary_push(mrb, buffer.as_raw(), val);
                }
            }
            iter_pair(
                iteration,
                Value::from_raw_unchecked(key),
                Value::from_raw_unchecked(val),
            )
        }

        fn iter_pair<F>(iteration: &mut Iteration<F>, key: Value, val: Value) -> core::ffi::c_int
        where
            F: FnMut(Value, Value) -> Result<ForEach, Error>,
        {
            match call_func(&mut iteration.func, key, val) {
                Ok(ForEach::Continue) => 0,
                Ok(ForEach::Stop) => 1,
                Err(err) => {
                    iteration.error = Some(err);
                    1
                }
            }
        }

        let mut iteration = Iteration {
            func,
            buffer,
            error: None,
        };
        let data = &mut iteration as *mut Iteration<F> as *mut core::ffi::c_void;
        // `H_CHECK_MODIFIED` raises "hash modified" when a visit moves this
        // hash's table, and from mruby 4.1 when it changes the pair count;
        // the protect frame catches that raise into `Err`.
        let result = mrb.protect_unit(|mrb| {
            // SAFETY: `self` is Hash-tagged, so its object pointer is an
            // `RHash`; `mrb` is alive inside the protect frame;
            // `trampoline::<F>` upholds the `mrb_hash_foreach_func` ABI;
            // `data` points to `iteration` on this frame, which outlives the
            // call. bindgen wraps the callback parameter in `Option`.
            unsafe {
                let hash = sys::mrb_obj_ptr_func(self.0.as_raw()) as *mut sys::RHash;
                sys::mrb_hash_foreach(mrb.as_ptr(), hash, Some(trampoline::<F>), data);
            }
        });
        match iteration.error {
            Some(err) => {
                // The protect frame released the arena the visit held this
                // exception in; protect it again as it is returned.
                if let Error::Exception(exc) = err {
                    mrb.gc_protect(exc);
                }
                Err(err)
            }
            None => result,
        }
    }
}

/// Run `func` on one pair, a panic in it returned as an `Err`.
fn call_func<F>(func: &mut F, key: Value, val: Value) -> Result<ForEach, Error>
where
    F: FnMut(Value, Value) -> Result<ForEach, Error>,
{
    crate::sys::catch_unwind_result(|| func(key, val))
}

crate::value::value_backed_repr!(RHash);

crate::try_convert::tagged_conversions!(RHash, sys::MRB_TT_HASH => "Hash");
