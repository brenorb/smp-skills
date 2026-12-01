The contract builds and all 10 offline execution tests pass. The stateless acceptance path is untested for the reason below.

## Result

Project: `contract/` (created with `simplex init contract`). Spending program: `contract/simf/contract.simf`. `simplex build` lists `contract.simf` in `src/artifacts/metadata.json`. Tests: `contract/tests/contract.rs`, using the unchanged fixture at `tests/common/mod.rs`. `skill/` and `toolbox/` are untouched.

## Interface

- **Witness `PROOF`**: `(u256 message_digest, (u128 seed, u128 expected_root), Either<Stateful, Stateless>, u128 unselected_root)`
- **Stateful**: `((u256 R, u32 C, [u128; 64] S), List<u128, 512> path, u32 q)`
- **Stateless**: `((u256 R, ([(u128, [u128; 22]); 4], [(u128, [u128; 22]); 1])), [((u256, u32, [u128; 64]), [u128; 12]); 2])`
- **Parameters**: none.

The program follows the request's predicate: the `P` prefix as a precomputed SHA context, 64-chain one-time reconstruction with digit sum exactly 140, the stateful `h`/`right` arithmetic without range checks, the stateless `F`-derived indices with `i_5 = 0`, the `z`/`q`/`T` extraction, the forest and two tree layers, and the final `H(P‖A16‖left‖right) == expected_root` check.

## Validation

`simplex test --no-simplex --show-output`: **10 passed, 0 failed**.

- Stateful acceptance: empty path (q=0), two-sibling path (q=5, exercising `h = 207−q` with `right=false`), and q=207 with one sibling.
- Stateful rejections (each checked at the execution stage): wrong unselected root, wrong expected root, wrong path sibling, wrong seed, changed message digest, changed randomness.
- Stateless: one all-zero proof is rejected.

The honest vectors come from my own Rust model of the same conventions, with the counter C ground until the digit sum is 140. That model is an independent implementation, but it is not an external reference.

## Limitations

- **Stateless acceptance is not tested.** `F` hashes `expected_root`, and the forest indices come from `F`. The expected root in turn depends on the forest output, so an honest vector would need a hash fixed point. I could only test rejection on that branch, so the program's stateless acceptance path is unverified.
- **Witness-supplied key.** The request's whole-proof tuple puts `seed` and `expected_root` in the witness. So the verifier is not bound to any deployment key: a spender can supply their own key. If the intended design is a fixed deployment key, it should be a parameter, but I followed the request literally.
- **Untested edges.** No test covers `q > 207` (the `subtract_32` wrap path), `q` beyond the path-length bounds, or path lengths near 511. The `subtract_32` wrap semantics are assumed, not verified.
- **Compile/test time.** Each grinding test takes about 13 to 25 seconds, so the suite takes about 2.3 minutes.