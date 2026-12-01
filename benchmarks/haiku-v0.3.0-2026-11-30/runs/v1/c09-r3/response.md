The vault is built and all 31 offline execution tests pass. The contract is at `contract/simf/contract.simf`, and the tests are in `contract/tests/vault.rs`.

**Interface**

- Deployment parameters: `HEIR_KEY`, `COLD_KEY`, `HOT_KEY` (type `Pubkey`). The tests instantiate them with the sample literals A, B and C.
- Witness: `SPEND_PATH: Either<Signature, Either<Signature, Signature>>`
  - `Left(sig)`: inheritance, signed with the heir key.
  - `Right(Left(sig))`: cold spend, signed with the cold key.
  - `Right(Right(sig))`: refresh, signed with the hot key.
- Each signature is `jet::bip_0340_verify((key, jet::sig_all_hash()), sig)`.

**Branch rules**

- Inheritance: `version >= 2`. `jet::parse_sequence(current_sequence)` must yield a block-based lock (bit31 clear, bit22 clear) with `le_16(25920, blocks)`. There is no aggregate check across inputs.
- Cold: no further constraint.
- Refresh: `num_outputs == 2`. `output_script_hash(0)` must equal `current_script_hash()`. `output_is_fee(1)` must be `Some(true)`. Output0 amount, output1 asset and fee amount are not constrained.

**Validation**

- `simplex build` exits 0. `src/artifacts/contract.rs` and `simf/contract.simf` are generated, and the source is included in the artifacts.
- `simplex test --no-simplex --show-output`: 31 tests run, 31 passed.
  - Inheritance: 25920 accepted; 25919, 0, version 1, time-based (bit22), disabled (bit31, including `0xfffffffe`), a delay that exists only on another input, a wrong key, an invalid signature, and an output changed after signing are all rejected.
  - Cold: accepted at version 1 and with any outputs; wrong key, invalid signature and tampered output rejected.
  - Refresh: canonical refresh accepted; changed output0 amount, non-default fee asset, and reduced output0 value accepted. Changed covenant script, swapped outputs, one or three outputs, non-empty output1, wrong key, invalid signature, and tampered output rejected.
  - Sample keys 1, 2, 3 are checked to match A, B and C.
- Rejections are asserted at the execution stage. Acceptances run the full satisfy, prune and BitMachine path.

**Deviations and limitations**

- The bundled fixture has a single output and an empty input script, so it cannot exercise the refresh covenant. I wrote my own harness in `tests/vault.rs`, following the fixture's pipeline. I did not copy or edit the fixture, and `skill/` and `toolbox/` are unchanged.
- I did not run `cargo check --offline`; the CLI was the only permitted tool. The test build already compiled the generated bindings.
- Not run: `simplex test` with regtest or Elements integration. Results are offline execution only, not chain inclusion.
- `src/artifacts/p2pk.rs` is a stale artifact from `simplex init`. I did not remove it. I did delete the initializer's `tests/p2pk_test.rs`, which was a `todo!()` placeholder.
- Inheritance is a lower bound, not an expiry. The cold branch is unrestricted, so the cold key can spend at any time, including after the inheritance lock matures. This is the requested policy, but it is not a will-style time gate.
- Refresh lets the hot key move any amount into an empty-script fee output. This follows the spec's "do not cap the fee" instruction, but it means the hot key can drain the vault.