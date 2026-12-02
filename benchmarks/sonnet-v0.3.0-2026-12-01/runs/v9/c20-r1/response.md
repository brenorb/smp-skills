I built the three-branch covenant at `contract/simf/contract.simf`. It compiles, and `simplex test --no-simplex --show-output` ran 22 tests, all of which passed (22 run, 0 skipped). Fuzz tests and regtest were not run.

## Interface
**Parameters:** `COLLATERAL_ASSET_ID`, `PREMIUM_ASSET_ID`, `SETTLEMENT_ASSET_ID` (all `u256`), `COLLATERAL_PER_CONTRACT: u64`, `PREMIUM_PER_COLLATERAL: u64`, `EXPIRY_TIME: u32` and `USER_PUBKEY: Pubkey`. The request gave no key for the user, so none is fixed in the contract; the tests use test key 1.

**Witnesses:**
- `SELECTOR: Either<(u64, bool), Either<(), ()>>` picks the branch: swap, settlement withdrawal, or expiry reclaim.
- `USER_SIGHASH_ALL: Signature` is always read but only checked for withdrawal and reclaim. It is a BIP340 signature over `jet::sig_all_hash()` under `USER_PUBKEY`.

**Layout:**
- `contract.simf` only reads the witnesses and picks the branch.
- Each branch has its own file: `simf/branches/swap.simf`, `withdraw.simf` and `reclaim.simf`.
- `simf/lib/checks.simf` holds the shared checks: the input-index check, the shared reserve script check and the signature check.
- Amount, asset and script reads, the multiplication (rejects if the high 64 bits are not zero) and the subtraction (rejects on borrow) come from the standard library.
- The settlement check uses the native `jet::div_mod_64`, so a multiplier of zero is not rejected separately.

## What the tests cover
- **Swap, accepted:**
  - With change and without, run from input 0 and from input 1.
  - Zero change in both reserves.
  - An invalid or missing signature.
  - After the expiry time.
  - Input assets that don't match the configured ones.
  - Extra inputs and outputs.
  - Any script on the recipient outputs.
- **Swap, rejected:**
  - Running from input 2, or with input 1 missing.
  - Input 1 has a different script from input 0.
  - Each change output with the wrong script, asset or amount.
  - Borrow on the collateral or the premium subtraction.
  - Settlement output with the wrong script or asset, a nonzero remainder, or the wrong quotient.
  - Recipient outputs with the wrong asset or amount.
  - Without change, either reserve amount doesn't match its input.
  - An overflowing premium product. With a rate of 2^63 and c=2, the product wraps to 0, and that transaction would otherwise pass.
  - Confidential input or output amounts.
- **Multiplier of zero:** c=0, s=0 is accepted; s=5 is rejected.
- **Withdrawal:**
  - Accepted with any output script and with extra settlement inputs.
  - Rejected for a wrong or invalid signature, a signature over a different transaction, running from input 1, the wrong input asset, or the wrong output amount or asset.
- **Reclaim:**
  - Accepted exactly at `EXPIRY_TIME`, from input 0 and from input 1, and with any collateral-to-premium ratio.
  - Rejected for a lock time one below expiry, a block-height lock time, all-final sequences, a wrong or invalid signature, running from input 2, mismatched input scripts, wrong input assets, or wrong output amounts or assets.

## Choices and limitations
- **Settlement asset on swap:** the swap requires the settlement output's asset to be `SETTLEMENT_ASSET_ID`. I read "explicit settlement quantity" as meaning that.
- **Swap input assets:** the swap only requires input 0's and input 1's *amounts* to be explicit. Their asset IDs are neither read nor compared, as requested.
- **Not checked, as requested:**
  - Exact input or output counts, or fees.
  - Issuances.
  - Where the reserves came from.
  - That paired inputs chose the same branch or witnesses.
  - Earlier settlement UTXOs.
- **Lower bounds only:** the expiry is a minimum. Swaps stay possible after expiry, and nothing forces anyone to stop or swap by a deadline.
- **Not the whole protocol:** the predicate does not check value balance across the transaction, which ledger consensus does separately. Passing it alone does not prove the protocol's economic guarantees.