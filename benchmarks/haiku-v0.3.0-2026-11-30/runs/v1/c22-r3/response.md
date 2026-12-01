I did not build the covenant. The contract is not written, compiled, or tested. I hit a blocker that every slot script depends on, and I'm stopping here rather than shipping a stub or a non-canonical version.

## Blocker: canonical `build_tapbranch`

Slot scripts `S(s)` are computed from `build_tapbranch(slot_leaf, current_tapleaf)`. The spec requires lexicographic ordering of the two 32-byte hashes first. I found no way to do that in the toolset:

- No 256-bit ordering jet: `jet::lt_256` and `jet::le_256` do not exist.
- No 256-bit arithmetic: `jet::add_256` and `jet::subtract_256` do not exist.
- No u256 split: `jet::low_128` does not exist, and I did not find any split jet for u256.
- The `high_64`, `low_64`, `high_32` and `low_32` names exist but reject one argument (they report "Expected 0 arguments"), so I could not use them.

Without ordering, `S(s)` would not match real scripts. The fix is either a u256 comparison or split jet, or a SimplicityHL std comparison function if the environment has one provisioned. I could not verify the latter offline.

## Other findings from probing `simplex build`

These are the jet types the compiler reported. They are usable for the remaining work.

- `output_asset(i)` and `input_asset(i)`: `Option<Either<(u1,u256),u256>>`, where Left is the commitment `(parity, x)` and Right is an explicit asset.
- `output_amount(i)` and `input_amount(i)`: `Option<(asset Either, amount Either<(u1,u256),u64>)>`.
- `output_script_hash(i)`: `Option<u256>`. `output_is_fee(i)`: `Option<bool>`.
- `tap_env_hash()`, `tapleaf_hash()`, `current_script_hash()`, `genesis_block_hash()`: `u256`.
- `current_index()`: `u32`. `tx_lock_height()`, `num_outputs()`, `version()`: `u32`. `check_lock_height(u32)`: `()`.
- `generate(...)` and `gej_add`/`gej_ge_add`: `((u256,u256),u256)`. `hash_to_curve(...)`: `(u256,u256)`.
- `gej_normalize(...)`: `Option<(u256,u256)>`. `fe_square_root(...)`: `Option<u256>`. `jet::is_none` does not exist, so use `match`.
- `multiply_64(u64,u64)`: `u128`. `multiply_32`: `u64`. `divide_64`, `modulo_64`: `u64`. `le_64`: `bool`. `add_64`: `(bool,u64)`.
- `sha_256_ctx_8_add_2` takes a u16.

There is no u128 split jet. A safe multiply could instead be built from `divide_64` for the overflow check and a bit-serial product over `modulo_64`/`divide_64`, but I did not write it.

## Not done

- `contract/simf/contract.simf` does not exist. I removed my probe file rather than leave a misleading program. `simplex build` will fail until a real source is added.
- No acceptance or rejection tests were run. `tests/diagnose.rs` is only the compiler-diagnostic helper from the skill.
- `contract/Simplex.toml` has the build section (`src_dir = "./simf"`, `out_dir = "./src/artifacts"`), and `simplex init contract` created the project.

## What would unblock it

One of these:
1. A jet or std function for lexicographic comparison of u256 values, or a jet that splits u256 into 64-bit words.
2. Confirmation that a SimplicityHL std revision is provisioned locally, and its module name.

With either one, the remaining work is writing the 17 branches and an offline execution harness. The RT commitment branches also need valid confidential commitments in tests. I did not confirm that `hash_to_curve` matches Elements' asset generator, so those acceptance tests may not be buildable here.