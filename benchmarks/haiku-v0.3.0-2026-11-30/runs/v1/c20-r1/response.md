The covenant is built and all 38 offline execution tests pass. Each test runs the compiled program against a real Elements transaction with real BIP340 signatures.

**Interface** (`contract/simf/contract.simf`)

- Deployment parameters: `COLLATERAL_ASSET`, `PREMIUM_ASSET`, `SETTLEMENT_ASSET` (u256), `COLLATERAL_PER_CONTRACT` and `PREMIUM_PER_COLLATERAL` (u64), `EXPIRY_TIME` (u32), `USER_PUBKEY` (Pubkey).
- Spender witnesses: `BRANCH: Either<(u64, bool), Either<(), ()>>` (swap as `Left((c, change))`, withdrawal as `Right(Left(()))`, reclaim as `Right(Right(()))`), and `USER_SIGHASH_ALL: Signature`. The user signature is verified only in withdrawal and reclaim.

**Validation**

- `simplex build` succeeds, and `src/artifacts/metadata.json` lists `contract.simf`.
- `simplex test --no-simplex --show-output`: 38 passed, 0 failed. The acceptance cases pass, so the harness produces valid spends and the rejections are real policy failures.
- Coverage: swap with and without change, swap from input index 1, swap after expiry, and swap ignoring input asset IDs. Also premium product mismatch, overflow, reserve and settlement mismatches, script and asset mismatches, missing input 1, index 2, change borrow, and zero multipliers for both settlement and premium.
- Withdrawal: accept with the user signature, and reject on an invalid or wrong-key signature, amount mismatch, non-zero input index, or non-settlement input. Other settlement UTXOs in the transaction are allowed.
- Reclaim: accept at expiry, and reject before expiry, with a final sequence, on a bad signature, on a script or asset mismatch, on output shortfall, or at index 2.

**Repairs during the build**

- `jet::multiply_64` returns `u128`, and no `high_64`/`low_64` split jet is available. `jet::eq_128` does not exist either. I replaced the 128-bit product with an exact check: `div_mod_64(p, P)` must give `(c, 0)`, and `p == 0` when `P == 0`. This accepts the same set as "high limb zero and low limb equals p".
- Asset and amount jets return `Either` wrappers (confidential versus explicit). The code reads only the explicit arm.

**Interpretations and choices**

- The swap settlement output must carry `SETTLEMENT_ASSET` as well as input 0's script and `s`.
- Swap reserve inputs need an explicit amount, but their asset ID is not compared.
- I removed the scaffold `simf/p2pk.simf` and `tests/p2pk_test.rs`.

**Limitations**

- The test harness is adapted from the bundled fixture. I copied it into `tests/common/mod.rs` and rewrote it to support multiple inputs and outputs with explicit assets, amounts, scripts and sequences. I did not edit the fixture under `skill/`.
- The overflow test is not isolated. Its settlement check also rejects, so the premium overflow path is covered only by the exact-equality check, not by a dedicated test.
- Confidential asset and amount positions are not tested. The code rejects them, but the harness builds only explicit outputs.
- Consensus inclusion and chain-height behaviour are not tested. `check_lock_time` is exercised only with a time-domain expiry.
- I did not run `cargo check --offline`, because direct Cargo commands are prohibited here. `simplex test` already compiled the generated bindings.
- The metadata CMR uses default arguments. The deployment CMR depends on the actual parameters.