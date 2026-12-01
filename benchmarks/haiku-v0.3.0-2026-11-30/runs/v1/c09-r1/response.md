The vault compiles and all 29 offline execution tests pass. The project is at `contract/` inside the workspace, and the program is `contract/simf/contract.simf`.

**Interface**
- Deployment parameters: `param::KEY_INHERIT` (A), `param::KEY_COLD` (B), `param::KEY_REFRESH` (C), each a `Pubkey`.
- Spend witness: `witness::ACTION: Either<Signature, Either<Signature, Signature>>`.
  - `Left(sig)`: inheritance. `sig` must be a BIP340 signature by A over `jet::sig_all_hash()`.
  - `Right(Left(sig))`: cold spend. `sig` must be by B over the same digest.
  - `Right(Right(sig))`: refresh. `sig` must be by C over the same digest.

**Policy as implemented**
- Inheritance: `jet::le_32(2, jet::version())`, then `jet::parse_sequence(jet::current_sequence())`. `None` (bit31 set) and time-unit locks (bit22 set) reject. For block locks, `le_16(25920, blocks)`. No aggregate relative check is used.
- Cold: no constraint beyond the B signature.
- Refresh: `num_outputs == 2`; `output_script_hash(0) == current_script_hash()`; `unwrap(output_is_fee(1))`. The output0 asset, amount and fee are not otherwise constrained.

**Validation**
- `simplex build` succeeded and `metadata.json` lists `contract.simf`. Its default-argument CMR is `3291b205…d598b`. That is not the deployed CMR, which needs the real keys.
- `simplex test --no-simplex --show-output`: 29 passed, 0 failed. No failures were hidden or repaired beyond two harness fixes: a missing trait import and a doubled `be` prefix in the control block.
- Coverage:
  - Inheritance: threshold 25920 accepted and 25919 rejected. 0xffff accepted. Zero sequence, bit22 time lock, disabled bit31, version 1, a large sequence on another input, wrong-key signature, zero signature, and mutation after signing all rejected.
  - Cold: accepted for any version and sequence. A's or C's signature, a zero signature, and mutation after signing all rejected.
  - Refresh: accepted when output0 has a different asset and amount and when the fee output uses another asset and a large value. Rejected for one or three outputs, changed script, non-empty output1 script, output1 with the covenant script, zero signature, B's signature, and mutation after signing.
  - Literal A/B/C keys: instantiation and zero-signature rejection only.
- Every rejection asserts the `execution` stage, so harness or witness-parsing errors cannot pass as rejections. The positive cases confirm the harness itself works.

**Limitations**
- `cargo check --offline` was not run because direct Cargo is not permitted. The generated bindings compiled as part of `simplex test`.
- The sample keys A/B/C have no known secrets, so valid-signature acceptance was tested only with fixture keys `@PK1`–`@PK3`.
- Refresh tests use a custom harness in `tests/contract.rs`, since the bundled fixture supports only one output. It has one input, explicit assets only, and no confidential outputs. The copied fixture is in `tests/common/mod.rs` and is used for the inheritance and cold tests.
- Inheritance is a lower bound on the spent input's relative lock. It is not a deadline. The cold key can spend at any time, as the request specifies.
- `output_is_fee` is taken as the native jet's semantics.
- Stale generated file `src/artifacts/p2pk.rs` remains from the scaffold. It is not referenced by `mod.rs`.