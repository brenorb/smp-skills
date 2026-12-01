The vault is built and all 20 offline execution tests pass.

**Interface**
- Program: `contract/simf/contract.simf`. No deployment parameters; the hot key A and cold key B are literals in the source, so the compiled program is the requested instance.
- Witness `SPEND_PATH: Either<Signature, Signature>`:
  - `Left(sig)`, hot path: BIP340 signature by A over `jet::sig_all_hash()`, plus `jet::broken_do_not_use_check_lock_distance(1000)`, which is the aggregate distance check you asked for.
  - `Right(sig)`, cold path: BIP340 signature by B over `jet::sig_all_hash()`, with no time check.
- No output, destination, amount or fee constraints.
- Build metadata CMR: `855f08ff389967a432a5b57baa8b32a68d8d1034f578643f703c618f9f8ec284`.

**Validation**
- `simplex build` succeeded, and `contract.simf` appears in `src/artifacts/metadata.json` with generated bindings.
- `simplex test --no-simplex --show-output`: 20 tests run, 20 passed. Tests are in `contract/tests/contract.rs`; the fixture is copied unchanged to `tests/common/mod.rs`.
- Hot path accepts distance exactly 1000 and above, and rejects 999 and 0. Also covered: disable bit, time-based sequences, version 1, an invalid signature, the cold key's signature, and an output changed after signing.
- Aggregate behavior: another input with distance 1000 satisfies the hot path, the maximum across inputs is used, and other inputs' disabled or time-based sequences do not count.
- Cold path accepts without any sequence or version condition, and rejects the hot key's signature, an invalid signature, and a changed output.
- Missing witness is rejected at satisfaction.
- Negative tests assert the `execution` stage. The fixture's `@PK1` and `@PK2` are the keys for A and B, which the positive tests confirm.

**Limitations**
- I did not run `cargo check --offline`; your instructions restrict me to the Simplex CLI.
- Tests are offline execution checks in a synthetic Elements environment. They are not regtest or chain-consensus tests.
- `broken_do_not_use_check_lock_distance` is named as broken in the SDK. I used it because you asked for the aggregate behavior. Any input in the transaction can satisfy the 1000-block delay, so a multi-input spend can bypass the intended hot delay.
- Without an output constraint, the hot path has no restriction on where funds go. The signature commits to the whole transaction, but the program does not restrict destinations.
- The hot path's delay is a lower bound on the transaction's relative lock. The program cannot check the current chain height or UTXO age.

I removed the scaffolded `simf/p2pk.simf` and `tests/p2pk_test.rs`, and added `hex = "0.4"` as a dev-dependency for the fixture.