The vault is built and all 20 offline execution tests pass.

**Project:** `contract/` (created with `simplex init contract`). Source is `contract/simf/contract.simf`, and the generated artifact is `contract/src/artifacts/metadata.json` (`contract.simf` CMR `51c17f78…80b0`). I removed the initializer's `p2pk.simf` and dummy test. The fixture is copied unchanged to `tests/common/mod.rs`, and `tests/contract.rs` holds the cases.

**Interface**
- No deployment parameters. Hot key A and cold key B are literals in the source.
- One witness, `SPEND: Either<Signature, Signature>`:
  - `Left(sig)`: BIP340 signature by A over `sig_all_hash`, then `jet::broken_do_not_use_check_lock_distance(1000)`. This is the C05 aggregate check: the distance is the maximum over all inputs with bit31 and bit22 clear, and it is zero for version below 2.
  - `Right(sig)`: BIP340 signature by B over `sig_all_hash`, with no time check.
- No output, amount, destination, or input-count constraints.

**Validation** (`simplex build` succeeded; `simplex test --no-simplex --show-output` → 20 run, 20 passed)
- Hot acceptance: distance exactly 1000 and above (1001, 2000, 0xffff) at version 2; an other input at distance 1000 satisfies the aggregate check even when the executing input has sequence 0.
- Hot rejection: distance 999 and 0; final sequence; disabled bit with distance; time-based sequence (bit22 set); version 1; another input at 999; invalid signature; key B on the Left branch.
- Cold acceptance: default tx, locktime 5 and 600000000, versions 1 and 2, sequences 0, 1, and 0xffffffff.
- Cold rejection: key A on the Right branch; invalid signature.
- Commitments: outputs changed on each branch; hot sequence (signed 1000, executed 2000) and version (signed 2, executed 3) changes rejected; cold locktime change rejected.

**Limitations**
- Only the offline execution fixture was run. No regtest or chain inclusion was tested.
- The aggregate jet means the hot delay can be satisfied by a different input, as C05 specifies. Any single UTXO can therefore be spent on the hot path with 1000 satisfied by a sibling input.
- The contract cannot enforce an expiry or a maximum age. The cold branch is always spendable by B.
- I added `hex = "0.4"` under `[dev-dependencies]` by editing `Cargo.toml` directly, since `cargo add` is not permitted. The tests compiled with it.