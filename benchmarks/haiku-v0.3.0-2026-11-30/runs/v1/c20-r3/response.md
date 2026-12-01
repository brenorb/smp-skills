The covenant is built as a Simplex project at `contract/`. `simplex build` generates artifacts for `contract.simf`, and `simplex test --no-simplex --show-output` passes all 48 execution tests. These are my own offline execution tests, not a chain test.

**Project:** `contract/simf/contract.simf` (the initializer's `p2pk.simf` and dummy test are removed).

**Interface**
- Deployment parameters, fixed at instantiation:
  - `COLLATERAL_ASSET`, `PREMIUM_ASSET`, `SETTLEMENT_ASSET`: `u256`
  - `COLLATERAL_PER_CONTRACT`, `PREMIUM_PER_COLLATERAL`: `u64`
  - `EXPIRY_TIME`: `u32`
  - `USER_PUBLIC_KEY`: `Pubkey`
- Spend witnesses:
  - `PATH: Either<(u64, bool), Either<(), ()>>`. `Left((c, change))` is swap, `Right(Left(()))` is settlement withdrawal, `Right(Right(()))` is expiry reclaim.
  - `USER_SIG: Signature`, which is verified only for withdrawal and reclaim.

**Branches**
- **Swap:** the current index must be 0 or 1, and inputs 0 and 1 must share a script. Input amounts are read explicitly without comparing their asset IDs. The premium is checked against `c * PREMIUM_PER_COLLATERAL`. With change, outputs 0–4 are change, change, settlement, collateral, premium. Without change, outputs 0–2 are settlement, collateral, premium. The settlement output must match the input 0 script and the settlement asset, and `div_mod_64(s, M) == (c, 0)`. No signature or time check.
- **Withdrawal:** the current index must be 0, and input 0 must be explicit settlement amount `s`. The user signature is verified. Output 0 must be explicit settlement amount `s` at any script. No other inputs are required.
- **Reclaim:** `check_lock_time(EXPIRY_TIME)`, index 0 or 1, and inputs 0 and 1 share a script. Input 0 must be explicit collateral `c` and input 1 explicit premium `p`. The user signature is verified. Outputs 0 and 1 must carry `c` and `p` in those assets.

**Validation:** 48 tests in `tests/contract.rs` cover all three branches, using real BIP340 signatures over the transaction digest. Rejections are asserted to come from execution, not from compile or parse errors. The tests cover:
- Swap: change and no-change paths, zero reserve change, index 1 and index 2, premium and settlement mismatches, non-multiple settlement, borrow on either reserve, mismatched reserve scripts, input asset IDs ignored, wrapping product, zero multipliers.
- Withdrawal: a second settlement UTXO left unspent, wrong-key and invalid signatures, amount and asset mismatches, index 1, post-signing tampering.
- Reclaim: the expiry boundary, a height locktime, a final sequence, wrong-key and invalid signatures, script and amount mismatches, index 2, and no ratio check.

Test parameters were `M=10`, `P=3`, `EXPIRY=1700000000`, and user key `PK1` (a test-only key).

**Deviations and limitations**
- **No 128-bit jet.** `multiply_64` returns a `u128` that could not be split, and the split names I tried do not exist. Instead, `p` is read from the premium output and accepted only if `div_mod_64(p, P) == (c, 0)`, or `p == 0` when `P == 0`. This accepts exactly the same transactions as the high-limb-zero rule.
- **Settlement asset.** The swap settlement output is also checked to carry `SETTLEMENT_ASSET`. The request says "settlement quantity" but does not state the asset explicitly; this is my reading.
- **Not run:** `cargo check --offline` (the session allows only the Simplex CLI). `simplex test` compiles the generated bindings, but I did not run a separate check.
- **Untested:** confidential inputs and outputs. The code rejects them (the explicit-value unwrap fails), but the harness only builds explicit values.
- **Not verified:** no regtest or chain inclusion. The harness is my adaptation of the bundled fixture to multiple inputs and outputs, with synthetic scripts and assets.
- **Lock time:** `check_lock_time` is a native Simplicity jet. I used it without verifying its exact name against documentation; the build accepted it.