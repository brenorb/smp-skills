The vault is built and all 25 offline execution tests pass.

**Project:** `contract/` (created with `simplex init contract`). The spending program is `contract/simf/contract.simf`. `simplex build` lists it in `src/artifacts/metadata.json` (CMR `7ae8d805…cb9b1`, default arguments) and generates `ContractProgram` in `src/artifacts/contract.rs`.

**Interface**
- Parameters (deployment, fixed at instantiation): `HOT: Pubkey` = A, `COLD: Pubkey` = B.
- Witness `SPEND: Either<Signature, Signature>`:
  - `Left(sig)`, hot: `bip_0340_verify` of `sig` over `sig_all_hash()` with key A, and `jet::le_16(1000, jet::broken_do_not_use_tx_lock_distance())`.
  - `Right(sig)`, cold: `bip_0340_verify` of `sig` over `sig_all_hash()` with key B. No time check.
- No output, destination, amount, or fee constraints.

**Validation** (`simplex test --no-simplex --show-output`: 25 run, 25 passed)
- Hot accepts at distance 1000, above it (1001, 65535), and when another input carries distance ≥ 1000 (the C05 aggregate).
- Hot rejects distance 999, 1 and 0; final sequence; version 0 and 1; disabled-bit or time-bit sequences carrying a 1000 value; no input qualifying; a signature by B; an invalid signature; a signature that does not cover sequence, version or outputs.
- Cold accepts final, zero, and time/disabled sequences, and any version. It rejects a signature by A, an invalid signature, and a tampered output set or input set.
- Hot and cold signatures cover the full transaction, and changing locktime alone or adding an output alone (which is unrestricted) is accepted.

**Limitations**
- The aggregate distance behaves as C05 specifies and as the `broken_do_not_use_` jet warns: any input in the transaction can satisfy the hot delay. This is deliberate per the request, but it means a hot spend of this input can be funded by another input's sequence.
- The contract cannot check chain height or UTXO age. The 1000 requirement is a lower bound on transaction sequence fields only; consensus enforces the actual relative lock.
- No output, amount, or destination restriction exists by design, so a hot-key holder can send to any address.
- Testing is offline execution only. I did not run regtest, so consensus inclusion was not exercised.
- The `missing_witness_is_a_satisfaction_failure` test only asserts that execution fails; it does not check the failure stage.
- I edited `Cargo.toml` by hand to add `hex = "0.4"` as a dev-dependency, since the Cargo CLI was not permitted.
- I removed the scaffold `simf/p2pk.simf` and `tests/p2pk_test.rs`, and wrote the minimal `Simplex.toml` from the skill.