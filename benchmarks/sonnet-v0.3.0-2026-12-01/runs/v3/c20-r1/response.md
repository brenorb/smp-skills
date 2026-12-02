I built the three-branch offer covenant in `contract/simf/contract.simf`. `simplex build` succeeds and `contract.simf` appears in `metadata.json`. All 11 tests pass under `simplex test --no-simplex --show-output --no-fail-fast`, and each branch has an executed acceptance and rejection test.

**Interface**
- **Parameters:** `COLLATERAL_ASSET_ID`, `PREMIUM_ASSET_ID` and `SETTLEMENT_ASSET_ID` (`u256`). Then `COLLATERAL_PER_CONTRACT` and `PREMIUM_PER_COLLATERAL` (`u64`), `EXPIRY_TIME` (`u32`) and `USER_PUBLIC_KEY` (`u256`).
- **Witnesses:** `SELECTOR: Either<(u64, bool), Either<(), ()>>` chooses swap, withdrawal or reclaim. `USER_SIGHASH_ALL` is a 64-byte signature that is only verified for withdrawal and reclaim.
- **Swap:**
  - It requires index 0 or 1, and input 1's script must equal input 0's.
  - It reads explicit input amounts but does not compare input asset IDs.
  - It computes `p = c * PREMIUM_PER_COLLATERAL` as a 128-bit product and rejects a nonzero high limb.
  - With change, outputs 0 and 1 are the reserve change outputs, with borrow-checked subtraction. Outputs 2, 3 and 4 are then settlement, collateral and premium.
  - Without change, `c` and `p` must equal the available amounts, and outputs 0, 1 and 2 are settlement, collateral and premium.
  - The settlement output uses input 0's script and `div_mod_64(s, COLLATERAL_PER_CONTRACT) == (c, 0)`. A zero multiplier is not rejected up front, so it forces c=0 and s=0.
  - There is no signature or time check.
- **Withdraw:** It requires index 0, an explicit settlement-asset input `s`, a valid user signature, and output 0 carrying settlement asset `s`.
- **Reclaim:**
  - It runs `check_lock_time(EXPIRY_TIME)`, requires index 0 or 1, and input 1's script must equal input 0's.
  - Input 0 must be the explicit collateral asset and input 1 the explicit premium asset.
  - It verifies the user signature, and outputs 0 and 1 carry the full `c` and `p`.

**Validation** (`tests/contract.rs`, using the bundled fixture with real BIP340 signatures)
- **Swap:** accepted at index 0 and 1 with an invalid signature witness, which shows the signature is ignored, and after expiry with mismatched input assets. Zero change and no-change swaps are accepted, as are extra inputs and outputs. Rejections cover:
  - Borrow on either reserve.
  - Wrong settlement, collateral or premium outputs.
  - Wrong change-output assets, amounts or scripts.
  - Missing outputs.
  - A different script on input 1.
  - A wrong current index.
  - Premium product overflow, with the 2^63 boundary tested.
  - A zero multiplier.
- **Withdraw:** accepted without time or other-UTXO conditions. Rejected for a bad signature, wrong index, wrong input asset, wrong output, or a signature over different outputs.
- **Reclaim:** accepted at exactly the expiry and above it. Rejected below it, for final sequences, and for a height-type lock time. Also rejected for a wrong index, bad signature, asset or script mismatch, wrong outputs, or a signature over different outputs. Accepted with any version or extra outputs.

**Limitations**
- `check_lock_time` takes a time, so `EXPIRY_TIME` must be at least 500,000,000. The tests use 1,700,000,000.
- The spec says to read explicit input amounts but not compare input asset IDs. I read it as requiring both the asset and the amount to be explicit. A confidential input asset would therefore reject, which is the one point where I interpreted the spec.
- The tests check execution against transaction fields only. Regtest is unavailable, so there is no node-inclusion or funding-flow test.
- The predicate does not bind the other reserve input's branch or witness, as specified.