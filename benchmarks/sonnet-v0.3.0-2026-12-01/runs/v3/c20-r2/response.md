The three-branch collateral-plus-premium offer covenant is built and working: `simplex build` succeeds, `contract.simf` shows up in `src/artifacts/metadata.json`, and all 16 offline execution tests pass (`simplex test --no-simplex --show-output`). These tests ran the real program against real transactions with real BIP340 signatures.

## Interface (`contract/simf/contract.simf`)

**Parameters:**
- `COLLATERAL_ASSET`, `PREMIUM_ASSET`, `SETTLEMENT_ASSET`: `u256`
- `COLLATERAL_PER_CONTRACT`, `PREMIUM_PER_COLLATERAL`: `u64`
- `EXPIRY_TIME`: `u32`
- `USER_PUBKEY`: `Pubkey`

**Witnesses:**
- `SELECTOR: Either<(u64, bool), Either<(), ()>>`
- `USER_SIGHASH_ALL: Signature`. It is always read, but only checked for withdrawal and reclaim.

**Branches:**
- **Swap** (`Left((c, change))`):
  - The current input must be 0 or 1, and input 1's script must match input 0's.
  - The two input amounts must be explicit. Their asset IDs are not compared to the configured assets.
  - `p = multiply_64(c, PREMIUM_PER_COLLATERAL)`; the high 64 bits must be zero.
  - **With change:** output 0 returns `c_available − c` of collateral and output 1 returns `p_available − p` of premium, each to its input's script. Either subtraction going negative rejects.
  - **Without change:** `c == c_available` and `p == p_available`.
  - The settlement output (index 2 with change, 0 without) must go to input 0's script, carry the settlement asset, and satisfy `div_mod_64(s, COLLATERAL_PER_CONTRACT) == (c, 0)`.
  - The next two outputs pay collateral `c` and premium `p` to any script.
  - No signature and no time check.
- **Withdrawal** (`Right(Left(()))`): the current input must be 0, and input 0 must be an explicit settlement amount `s`. The user signature is verified. Output 0 must carry explicit settlement asset amount `s`, to any script.
- **Reclaim** (`Right(Right(()))`):
  - `check_lock_time(EXPIRY_TIME)` must pass, and the current input must be 0 or 1.
  - Inputs 0 and 1 must share a script and hold explicit collateral `c` and premium `p`.
  - The user signature is verified. Outputs 0 and 1 must return the full `c` and `p` in those assets, to any scripts.

## What the tests cover (`contract/tests/contract.rs`)
- **Accepted spends:**
  - Each branch.
  - Swap and reclaim executed from input 1.
  - Change amounts of exactly zero, and `c = 0`.
  - A swap with a bad signature, after expiry, or with final sequences.
  - Input asset IDs that don't match the configured assets.
  - Recipient outputs at any script.
  - Extra inputs and outputs, and other transaction versions.
- **Rejected spends:**
  - Each wrong script, asset or amount on the change, settlement and recipient outputs.
  - A settlement amount with a remainder or the wrong quotient.
  - Missing outputs or inputs.
  - Current input index 2.
  - Inputs with different scripts.
  - Either reserve going negative.
  - A 128-bit premium overflow (with a test that a product exactly at the 64-bit limit is accepted).
  - A partial exchange without change.
  - A confidential amount where an explicit one is required.
  - A wrong or invalid signature, and an output changed after signing.
- **Zero multiplier:** with `COLLATERAL_PER_CONTRACT = 0`, `c = 0, s = 0` is accepted and `s = 5` is rejected.
- **Expiry:** reclaim at the expiry passes and one second before fails. A height-style lock time, a lock time of zero, or all-final sequences are rejected. With an expiry of 0, reclaim passes with no lock time.

## Limitations
- **Reclaim is time-based, not height-based.** `check_lock_time` only accepts the transaction's lock time when it is at least 500000000 (a timestamp). A small `EXPIRY_TIME` such as 1000 is therefore not a block height: a transaction with lock time 1000 can't reclaim, while any timestamp lock time can. I first wrote the tests assuming heights, they failed, and I fixed the tests. The contract itself is unchanged and uses the specified jet.
- **The lock is a lower bound only.** It does not read the chain tip, and there is no deadline for swaps.
- **Paired inputs are not cross-checked**, as specified. Nothing forces both reserve inputs to choose the same branch or witness. There are also no input/output count limits, fee rules or issuance checks, and withdrawal does not need to sweep other settlement UTXOs.
- **What was not tested:** regtest is unavailable, so nothing was broadcast on a chain. I also didn't test with the sample A/B/C keys; the user key is test key 1, which is the same value as sample key A.