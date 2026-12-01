The contract is not finished. None of the seven predicates compiles, and I wrote no acceptance or rejection tests, so nothing has been executed.

**Blocker: 128-bit products.** The policy compares full 128-bit products, and this Simplex build does not provide what that needs:
- `jet::multiply_64` returns `u128`, not a `(hi, lo)` pair. Destructuring it or passing it where `(u64, u64)` is expected fails to type-check.
- `le_128`, `lt_128`, `eq_128`, `add_128`, `subtract_128`, `multiply_128`, `le_256`, `lt_256` do not exist.
- `full_right_shift_64_32`/`full_left_shift_64_32` exist with two-word arguments, but I did not verify their semantics. That is the most likely route to splitting a product, not a confirmed one.

**Also not done:**
- Host construction: no Taproot scripts, CMR leaves, or TapBranch hashing were built.
- The execution fixture only supports one input and one output. A multi-input, multi-output environment with issuance data would have to be written before any policy test.

**Current state of `contract/`:**
- `Simplex.toml` has a `[build]` section pointing at `simf/` and `src/artifacts`.
- Seven predicates, one file each: `simf/contract.simf` (creation), `swap_a.simf`, `swap_b.simf`, `remove_a.simf`, `remove_b.simf`, `lp_add.simf`, `lp_remove.simf`. `contract.simf` holds creation only, because one file can carry one `fn main`. This is my choice; the request asked for one file.
- `tests/diagnose.rs` is a line-numbered compiler check over every `simf/*.simf`. Running it on `simplex test --no-simplex --show-output source_compiles` is how I got the errors above. It also needs `src/lib.rs` blank first, because the generated `pub mod artifacts;` fails until `simplex build` has produced artifacts. I restored `src/lib.rs` afterwards.
- The `p2pk` scaffolding was removed.

**Fixed during this pass:**
- Amount reads use `Option<(asset, amount)>` pairs, and asset reads use `Option<Either<(u1,u256),u256>>`. The helpers now unwrap the explicit `Right` value.
- Issuance amount is `unwrap(unwrap(jet::issuance_asset_amount(i)))` followed by `unwrap_right`.
- `lp_remove.simf` no longer uses an invalid tuple-field access.

**Next steps:** confirm a 128-bit split via the shift jets, or find another native u128 comparison, before writing predicate logic that depends on it. Then build the multi-input transaction fixture and write per-predicate acceptance and rejection tests.