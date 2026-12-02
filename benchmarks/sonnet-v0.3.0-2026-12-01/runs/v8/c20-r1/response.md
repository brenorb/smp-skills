The contract is built at `contract/simf/contract.simf`, and all 16 tests pass with `simplex test --no-simplex`. I did not run the `--fuzz` mode, and there was no regtest.

**Layout**
- `contract.simf` holds only `main`.
- `simf/branches/` has one file per path: `swap.simf`, `withdraw.simf`, `reclaim.simf`.
- `simf/lib/common.simf` has the index checks, the shared-script check and the user signature check. `simf/lib/math.simf` has the checked premium product, subtraction without borrow, and the exact division check.

**Interface**
- **Parameters:**
  - `COLLATERAL_ASSET`, `PREMIUM_ASSET` and `SETTLEMENT_ASSET` are `u256`.
  - `COLLATERAL_PER_CONTRACT` and `PREMIUM_PER_COLLATERAL` are `u64`.
  - `EXPIRY_TIME` is `u32`.
  - `USER_PUBKEY` is a `u256` x-only key.
  - The sample keys A, B and C were not assigned to any parameter, so none is hard-coded. The tests use test key 1 (the generator point, the same value as A) for `USER_PUBKEY`.
- **Witnesses:**
  - `SELECTOR` is `Either<(u64,bool), Either<(),()>>`, choosing swap, withdrawal or reclaim.
  - `USER_SIGHASH_ALL` is a 64-byte `Signature`. It is read every time but verified only for withdrawal and reclaim.
- **Std imports:** std getters and asserts, `or`, `assert_eq_bool` and `assert_eq_64` (the std amount asserts), with `jet::multiply_64`, `jet::subtract_64`, `jet::div_mod_64`, `jet::check_lock_time` and `jet::bip_0340_verify` as raw jets.

**Behavior as built**
- **Swap:**
  - The current index must be 0 or 1, and input 1 must have input 0's script.
  - The product `c*PREMIUM_PER_COLLATERAL` is computed in 128 bits and rejects if the high limb is non-zero.
  - With change, outputs 0 and 1 are the reserves and outputs 2, 3 and 4 are settlement, collateral and premium. Without change, `c` and `p` must equal the available amounts and the outputs are 0, 1 and 2. Both subtractions reject on borrow.
  - `div_mod_64(s, COLLATERAL_PER_CONTRACT)` must equal `(c, 0)`, with no division-zero rejection. Input asset IDs are not compared, and there is no signature or time check.
- **Withdraw:** index 0, input 0 must be the settlement asset, the signature is verified, and output 0 must carry the same asset and amount.
- **Reclaim:**
  - `check_lock_time(EXPIRY_TIME)`, index 0 or 1, and input 1 sharing input 0's script.
  - Input 0 must be collateral and input 1 premium, both explicit. The signature is verified, and outputs 0 and 1 must carry those assets and amounts.

**Tests executed (16 passing)**
- **Swap:**
  - Accepts with and without change, from index 0 and index 1, with zero change, with mismatched input asset IDs, and after expiry.
  - Rejections include a bad index, differing scripts, borrow on either reserve, partial exchange without change, high-limb overflow, a missing input, and a mutation of each output field.
  - A zero multiplier accepts only when `c` and `s` are both 0.
- **Withdraw:** accept, wrong or invalid signature, index 1, wrong input or output asset or amount, no output, and a signature that covers the outputs.
- **Reclaim:**
  - Accepts at index 0 and 1, at the exact boundary, with no ratio check, and with a zero expiry on final sequences.
  - Rejects below the boundary, with a height-type lock time, with final sequences, with a bad signature or script mismatch, and on any wrong asset, amount or output count.
- **Helpers:** every `pub fn` in `simf/lib/` has direct accept and reject tests in `tests/helpers.rs`.

**Limitations**
- `EXPIRY_TIME` goes to `check_lock_time`, so it is a time-type value. The expiry check passes only for a transaction lock time of at least 500000000 with a non-final input sequence.
- The reserves-share-a-script and per-branch witness consistency are not enforced across inputs, as the request specifies.
- Nothing here proves the wider protocol's economic guarantees.