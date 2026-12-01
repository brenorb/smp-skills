The covenant is implemented in `contract/simf/contract.simf`, compiles with `simplex build`, and passes all 55 offline execution tests (`simplex test --no-simplex --show-output`, exit 0, no compiler warnings). The tests check that each rejection fails inside the program, not in the harness.

**Project:** `contract/` created with `simplex init contract` (Simplex 0.3.0). I removed the scaffold's sample `p2pk.simf` and `p2pk_test.rs`. The bundled fixture is copied unchanged to `tests/common/mod.rs`. I added `hex = "0.4"` to `[dev-dependencies]` in `Cargo.toml`, since the fixture needs it.

**Interface**
- Deployment parameters: `COLLATERAL_ASSET`, `PREMIUM_ASSET`, `SETTLEMENT_ASSET` (u256), `COLLATERAL_PER_CONTRACT` (u64), `PREMIUM_PER_COLLATERAL` (u64), `EXPIRY_TIME` (u32), `USER_KEY` (Pubkey).
- Witnesses: `SELECTOR: Either<(u64,bool), Either<(),()>>` (`Left((c,change))` swap, `Right(Left(()))` withdrawal, `Right(Right(()))` reclaim) and `USER_SIGHASH_ALL: Signature`. The signature is always read and verified only by withdrawal and reclaim.

**Branches as implemented**
- **Swap:** index must be 0 or 1, and input 1's script must equal input 0's. Input amounts must be explicit; input asset IDs are not compared. `p` is the low limb of `c·PPC`, and the product's high limb must be zero. With change, outputs 0/1 are the reserve changes (script, asset, `avail − x`, no borrow), and outputs 2/3/4 are settlement, collateral and premium. Without change, `c`/`p` must equal the reserve amounts and outputs 0/1/2 are settlement, collateral and premium. The settlement output must have input 0's script and the settlement asset, and `div_mod_64(s, K) == (c, 0)`. No signature or time check.
- **Withdrawal:** index 0, input 0 is explicit settlement `s`, output 0 is explicit settlement `s` at any script, and the user signature must verify. No time check.
- **Reclaim:** `check_lock_time(EXPIRY_TIME)`, index 0 or 1, input 1's script equals input 0's, input 0 is explicit collateral `c`, input 1 is explicit premium `p`, outputs 0/1 carry exactly `c`/`p` in those assets, and the user signature must verify.

**Test coverage (55 tests)**
- Swap: accept at index 0 and 1, with and without change, zero changes, zero multiplier, no signature and far-future locktime, unconstrained recipient scripts, and input asset IDs not compared. Reject: script mismatch, index 2, product overflow, collateral and premium borrow, each wrong change/settlement/recipient amount, asset or script, missing output, and exact-match failures without change.
- Withdrawal: accept with unconsumed extra settlement UTXOs and any locktime. Reject: wrong key, invalid signature, signature not covering the output script, output amount/asset mismatch, non-settlement input, and index 1.
- Reclaim: accept at and after expiry (index 0 and 1) and with unconstrained output scripts. Reject: one second before expiry, final sequences, wrong key, invalid signature, signature not covering outputs, script/asset mismatches, wrong output amount/asset, and index 2.

**Interpretation choices**
- Settlement outputs must carry `SETTLEMENT_ASSET`; the request implies this but does not state it as a check.
- In swap, input pairs must be explicit (both asset and amount), though the input asset ID is not compared to any configured asset.

**Limitations**
- Execution tests only. No regtest or consensus validation was run.
- Confidential-value rejections are untested; the fixture's edit hook was not used.
- The `metadata.json` CMR is for default arguments, not a deployed instance; the test instance uses the literal parameter values in the test file.
- Lock semantics come from the spec and tested transaction fields, not chain state. Nothing enforces an expiry upper bound; the reclaim branch only requires the transaction's effective lock time to be at least `EXPIRY_TIME`.