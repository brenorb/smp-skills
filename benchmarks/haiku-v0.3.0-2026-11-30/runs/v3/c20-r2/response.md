The covenant is written, compiles with `simplex build`, and passes all 52 offline execution tests on the first run. Nothing needed repair.

**Project:** `contract/` (created with `simplex init contract`). Source is `contract/simf/contract.simf`. Tests are in `contract/tests/contract.rs`, using the unchanged skill fixture at `tests/common/mod.rs`. The sample `p2pk` program and test were removed. `Simplex.toml` points the build at `simf/`, and `Cargo.toml` gained `hex = "0.4"` as a dev-dependency for the fixture.

**Interface**
- Deployment parameters: `COLLATERAL_ASSET`, `PREMIUM_ASSET`, `SETTLEMENT_ASSET` (u256), `COLLATERAL_PER_CONTRACT`, `PREMIUM_PER_COLLATERAL` (u64), `EXPIRY_TIME` (u32), `USER_PUBLIC_KEY` (Pubkey).
- Witnesses: `SELECTOR: Either<(u64, bool), Either<(), ()>>` and `USER_SIGHASH_ALL: Signature`.
- Selector: `Left((c, change))` is swap, `Right(Left(()))` is settlement withdrawal, `Right(Right(()))` is expiry reclaim.
- The signature is verified only in withdrawal and reclaim, as BIP340 over `jet::sig_all_hash()`.

**Validation (`simplex test --no-simplex --show-output`: 52 run, 52 passed)**
- Swap: acceptance at index 0 and 1, with and without change, zero change, no time restriction, zero multiplier with `s=0`, and an invalid signature still accepted. Rejections cover index outside 0/1, input-1 script mismatch, missing input 1, wrong amount/asset/script on each change and recipient output, collateral and premium borrow, the premium high-limb overflow, no-change mismatches, settlement not divisible or wrong quotient/asset/script, zero multiplier with nonzero settlement, and missing outputs.
- Withdrawal: acceptance with other settlement UTXOs left unspent, any output script, and any time. Rejections cover a wrong or invalid signature, index 1, wrong output amount/asset, non-settlement input 0, and missing output.
- Reclaim: acceptance at `EXPIRY` and after, at index 0 and 1. Rejections cover before expiry, final sequences, wrong or invalid signature, index 2, input-1 script mismatch, wrong input 0 asset, wrong output amount/asset, and missing output.
- The test harness checks that each rejection came from program execution, not from a fixture error.

**Choices I made**
- The user key is sample key A (`0x79be…`), which equals test key 1. The request did not assign a key, so this is a test deployment value.
- The swap's input asset IDs are read (asset must be explicit) but not compared, as specified.
- Witness names `SELECTOR` and `USER_SIGHASH_ALL` are my naming.

**Limitations**
- Only offline execution in the Simplex transaction environment was tested. I did not run regtest or consensus validation.
- Confidential values, annexes, and issuance were not tested, because the request does not cover them.
- As the request specifies, the contract does not check fees, amount conservation, issuance, or reserve provenance. Also, `check_lock_time` only has the intended meaning when `EXPIRY_TIME` is at least 500000000 (a timestamp); smaller values refer to heights, which this predicate does not treat as a time check.
- The swap branch does not verify a signature, so anyone can execute a swap that is valid under the predicate. That follows the request, but it is worth reviewing before deployment.