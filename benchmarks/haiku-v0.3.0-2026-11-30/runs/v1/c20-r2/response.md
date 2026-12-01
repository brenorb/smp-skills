The contract compiles and all 48 behavior tests pass, along with the diagnostic test.

## Result

Project: `contract/` (created with `simplex init contract`). The policy is in `simf/contract.simf`. `simplex build` lists it in `src/artifacts/metadata.json`, and `simplex test --no-simplex --show-output` reports 49 passed, 0 failed.

## Interface

- **Parameters** (fixed at instantiation): `COLLATERAL_ASSET`, `PREMIUM_ASSET`, `SETTLEMENT_ASSET` (`u256`); `COLLATERAL_PER_CONTRACT`, `PREMIUM_PER_COLLATERAL` (`u64`); `EXPIRY_TIME` (`u32`); `USER_PUBLIC_KEY` (`Pubkey`).
- **Witnesses**: `SELECTOR: Either<(u64,bool), Either<(),()>>` and `USER_SIG: Signature`. The signature is read on every path and verified only for withdrawal and reclaim.
- **Branches**:
  - `Left((c, change))`: swap. Index 0 or 1, both reserve scripts equal, premium exact as `c*rate`, settlement `div_mod(s, COLLATERAL_PER_CONTRACT) == (c, 0)`. No signature or time check.
  - `Right(Left(()))`: settlement withdrawal. Index 0, input 0 and output 0 carry the same settlement amount, and the user signature is verified.
  - `Right(Right(()))`: expiry reclaim. `check_lock_time(EXPIRY_TIME)`, index 0 or 1, equal reserve scripts, full collateral and premium returned to outputs 0 and 1, and the user signature is verified.

## Validation

- **Compilation**: `simplex build` succeeds and `contract.simf` appears in the metadata with a CMR. The Rust bindings compiled as part of the `simplex test` build.
- **Execution** (`tests/contract.rs`): 48 cases run the compiled program on concrete transactions with real BIP340 signatures over `sig_all_hash`. They cover:
  - swap change and no-change paths, including index 1 and post-expiry;
  - wrong change amounts, scripts, and assets;
  - settlement remainder and quotient mismatches;
  - borrow cases for both reserves;
  - the 2^63 rate wraparound, which must reject;
  - zero-rate edge cases;
  - withdrawal and reclaim signature, index, and amount checks;
  - the expiry boundary (one below rejects, exact and above accept);
  - final sequences disabling the lock;
  - mutated outputs after signing.

  Every rejection is asserted to fail at the execution stage.

## Deviations and limitations

- **No 128-bit split jet exists.** `multiply_64` returns `u128`, and I found no jet to split it into limbs or compare it. Instead, the premium check uses `p == c*rate` exactly, implemented as `div_mod_64(p, rate) == (c, 0)`, with `rate == 0` forcing `p == 0`. This accepts the same set as the high-limb rule. The premium amount is read from the output rather than computed.
- **Settlement asset.** The spec does not say which asset the settlement output must carry. I required `SETTLEMENT_ASSET` on the swap settlement output and on the withdrawal input and output.
- **Swap inputs.** Input asset IDs are not compared. Input amounts must still be explicit, which I did not test with confidential values.
- **Harness.** I adapted the bundled fixture to allow several inputs and outputs. Scripts are arbitrary byte strings, not the real taproot scripts of this program, so CMR-based self-binding is not tested. All outputs are explicit, and confidential outputs are untested.
- **User key.** Tests use fixture key 1 (secret 1) as the user key, not the sample keys A/B/C.
- **Not run:** a direct `cargo check --offline`, since only the Simplex CLI was allowed. Bindings compiled through `simplex test`. No chain or regtest run was done, so this is offline execution, not consensus.