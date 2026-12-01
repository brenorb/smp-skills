The covenant is in `contract/simf/contract.simf`. It builds, and all 43 offline execution tests pass.

**Project:** `scratchpad/bench/runs/v3/c20-r3/contract`, created with `simplex init contract`.

**Interface**
- Parameters (fixed at instantiation):
  - `COLLATERAL_ASSET`, `PREMIUM_ASSET`, `SETTLEMENT_ASSET`: `u256`
  - `COLLATERAL_PER_CONTRACT`, `PREMIUM_PER_COLLATERAL`: `u64`
  - `EXPIRY_TIME`: `u32`
  - `USER_PUBLIC_KEY`: `Pubkey`
- Witnesses (spender data):
  - `SELECTOR: Either<(u64, bool), Either<(), ()>>`: `Left((c, change))` is swap, `Right(Left(()))` is settlement withdrawal, `Right(Right(()))` is expiry reclaim.
  - `USER_SIGHASH_ALL: Signature`. It is read on every path but verified only for withdrawal and reclaim.

**Validation**
- `simplex build` succeeds, and `metadata.json` lists `contract.simf` with its CMR.
- `simplex test --no-simplex --show-output` runs 43 tests, all passing. The execution fixture from `skill/assets` is copied unchanged into `tests/common/mod.rs`.
- Coverage:
  - Swap: change and no-change layouts, the 128-bit premium product, zero multiplier, borrow on each reserve, script and asset positions, index 0/1/2, a confidential output, and an invalid user signature being ignored.
  - Withdrawal: signature validity and signature coverage of outputs, amount and asset checks, input 0 asset, index, and other settlement UTXOs being left unconsumed.
  - Reclaim: lock boundary, aggregate nonfinal sequences, final sequences, signatures, script equality, input and output assets and amounts, index.
- Rejections are checked at the program's execution stage, not for malformed fixtures.

**Choices I made where the request was silent**
- Settlement outputs and withdrawal input 0 are checked against `SETTLEMENT_ASSET`. The request calls them settlement quantities, so I read that as an asset check.
- Reclaim checks the input asset IDs of inputs 0 and 1 against the collateral and premium assets. The request calls them explicit configured amounts.
- Every explicit input and output pair read by the program must be explicit. A missing or confidential value rejects.

**Limitations**
- Verification is offline execution only. I did not run regtest or consensus validation, since the session allows neither.
- The contract only checks the transaction fields it inspects. It does not enforce fees, balance conservation, or issuance rules. Reserve provenance is not checked either.
- Expiry is a lower bound on the transaction's lock time. It cannot stop a spend with an older or earlier-locktime reserve, or a swap, after expiry. This follows the specification.
- Swaps have no signature. Anyone who satisfies the covenant's branch can exchange reserves at the configured rate.
- The confidential-value test makes only output 0 confidential. Other positions are not separately tested.
- Setup changes: I removed the scaffold `simf/p2pk.simf` and `tests/p2pk_test.rs`, and added `hex = "0.4"` to `[dev-dependencies]` by hand, since the fixture needs it.