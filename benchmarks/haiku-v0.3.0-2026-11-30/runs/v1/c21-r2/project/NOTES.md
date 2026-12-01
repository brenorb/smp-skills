# Lending predicate: build status and jet findings

Status: `simf/contract.simf` NOT written. The policy cannot be built yet (see blocker).

## Blocker
`M(x,y,z)` needs `floor(x*y/z)` with a u64 product check. Available jets:
- `jet::multiply_64(u64,u64) -> u128` (full product, no split available).
- `jet::divide_64(u64,u64) -> u64` (first argument must be u64; `u128` is rejected).

Names probed and absent: `divide_128_64`, `high_128`, `split_128`, `current_tapleaf_hash`,
`full_right_shift_64_128`, `full_left_shift_64_128`, `full_right_shift_32_64`, `full_right_shift_8_16`,
`full_divide_64`, `leftextend_32_64`, `truncate_64_32`, `low_32_64`.
Present but zero-argument (not usable as splitters): `high_32()`, `low_32()`, `high_64()`, `low_64()`, `low_16()`.
Note: `high_64(z)` / `low_64(z)` gave "Expected 0 arguments".

## Jet signatures confirmed by compiler diagnostics
- `jet::current_asset()`: `Either<(u1,u256),u256>`; `jet::output_asset(i)`, `jet::input_asset(i)`: `Option<Either<(u1,u256),u256>>`.
- `jet::output_amount(i)`, `jet::input_amount(i)`: `Option<(asset Either, Either<(u1,u256),u64>)>` (pair, not bare u64).
- `jet::output_script_hash(i)`, `jet::input_script_hash(i)`: `Option<u256>` (no diagnostic).
- `jet::tapdata_init()`: `Ctx8`; `jet::sha_256_ctx_8_add_{2,8,16,32}` and `finalize` exist.
- `jet::build_tapbranch(u256,u256) -> u256`, `jet::build_taptweak(u256,u256) -> u256`.
- `jet::tapleaf_hash()`, `jet::tap_env_hash()`: `u256` (zero-argument; semantics not verified).
- `jet::check_lock_height(u32) -> ()`: use as a statement.
- `jet::add_64`, `jet::subtract_64`: `(bool,u64)`.
- `jet::multiply_32(u32,u32) -> u64`.
- `jet::output_null_datum(i,k)`: type not verified.

## Next step
Find a u128-to-(hi,lo) or u128 division jet, then implement M with the required product-fit check.
