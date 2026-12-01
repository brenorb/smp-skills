# Hash-based signature verifier: status notes

Status: NOT IMPLEMENTED. `simf/contract.simf` has not been written. No acceptance or rejection tests exist.

Verified with `simplex build` / `simplex` diagnostics (Simplex 0.3.0, Simplex.toml default settings):

- SHA-256 ctx jets exist for `sha_256_ctx_8_init`, `_add_1`, `_add_2`, `_add_4`, `_add_8`, `_add_16`, `_add_32`, `_add_64`, `_add_512`, `_finalize`. The add width is in bytes: `_add_16` takes `u128`, `_add_32` takes `u256`, `_add_64` takes `[u8; 64]`, `_add_512` takes `[u8; 512]`. `_add_48` and `_add_128` (as a `u128` argument) do not match. Notes: `_add_128` expects `[u8; 128]`.
- Equality jets `eq_16`, `eq_32`, `eq_64` exist. `eq_128` does not.
- Blocker 1: no `u256` to `u128` truncation was found. Destructuring `let (hi, lo): (u128, u128) = x;` with `x: u256` fails. The jet names tried (`high_128`, `low_128`, `split_256`, `truncate_256`, `msb_128`, `high_half_256`, `low_128_256`, `high_128_256`, `right_shift_256`, `right_shift_128`, `full_right_shift_256_128`, `left_pad_low_128_256`, `left_extend_128_256`, `right_pad_low_128_256`, `right_extend_128_256`) do not exist. The `as` cast is a grammar error. Every `H(...)` in the spec is a 16-byte truncation, so this blocks the whole predicate.
- Blocker 2: the stateful path has a variable length of up to 511 entries. A bounded-list fold was not verified; only the `List<T, N>` type name appeared in diagnostics.
- Size: the stateless branch needs roughly 110 forest hashes plus two layers of one-time reconstruction (64 chains, each up to 3 conditional hashes, plus the leaf and 12 Merkle steps), and the stateful branch needs about 200 chain hashes plus up to 511 path steps. Unrolling these by hand is very large.

Next steps: find the truncation primitive in SimplicityHL 0.9 (or a standard library revision that provides it), confirm list fold syntax, then implement and test the predicate.
