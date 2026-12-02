I built the full lending predicate in `contract/simf/contract.simf`. `simplex build` succeeds and generates `src/artifacts/contract.rs` and `metadata.json`. All 16 offline execution tests pass (`simplex test --no-simplex --show-output`). Testing used the bundled fixture with real Elements transaction environments, not a regtest chain, so blockchain consensus and node inclusion are not covered.

## Interface
- **Parameters:** `CA, PA, BN, LN, PH, LA, LF, FA, FF: u256`; `C, P, R: u64`; `E: u32`. The state internal key `50929b74…3ac0` is a literal in the code, not a parameter.
- **Witness `SEL`:** `Either<Either<(),()>, Either<Either<(u64,u64),u64>,u64>>`
  - `Left(Left(()))` = acceptance
  - `Left(Right(()))` = cancellation
  - `Right(Left(Left((d,x))))` = partial repayment
  - `Right(Left(Right(d)))` = full repayment
  - `Right(Right(d))` = liquidation
- **Arithmetic and state:**
  - `M(x,y,z)` multiplies with `multiply_64`, rejects if the high 64 bits are nonzero, then uses `divide_64`, so a zero denominator gives zero instead of rejecting.
  - Additions and subtractions are checked; any overflow or underflow rejects.
  - `S(a,d)` follows the spec: `tapdata_init` leaves, `build_tapbranch` (with `tapleaf_hash`), `build_taptweak`, then `SHA256(0x5120‖x)`. It is compared with `input_script_hash` / `output_script_hash`.
- **Burns:** the input and output must both be the explicit NFT asset with amount 1, and `output_null_datum(out,0)` must be `Some`. The output must also exist.
- **Branches:** each one follows the spec, including which input runs the contract, the vault index pairs (`(2,2)/(3,3)` for partial and `(2,1)/(3,2)` for full), and the vault algorithm. Nothing extra was added: no signatures, payout destinations, transaction counts or time limits beyond liquidation's `check_lock_height(E)`.

## Validation
- **Helper check:** the tests compute `S(a,d)` independently in Rust, using tagged hashes and secp256k1 tweaking, with `tapleaf_hash` read from the environment. A probe program first confirms these helpers match the native `build_tapbranch`, `tapdata_init` and `build_taptweak` jets.
- **Accepted cases:**
  - Every branch.
  - Partial repayment when nothing has been paid yet (the protocol vault reaches its final state, or does not, plus a required zero-amount-style vault output), after earlier payments (both vault inputs updated), and after the protocol fee is complete (protocol vault ignored).
  - Full repayment from the start, with both vault inputs, and past expiration.
  - A lender-vault input amount that doesn't match the cumulative total (no reconciliation, as specified).
  - Extra inputs and outputs, and any collateral destination.
  - `P=0`, where the zero divisor gives zero without rejecting.
  - A product that just fits in 64 bits.
- **Rejected cases:**
  - Wrong executing input.
  - Wrong asset, amount or state script on collateral inputs and outputs.
  - Wrong witnessed `d`.
  - `x=0` and `x=d`.
  - Wrong vault amounts or scripts, including `LA`/`LF` and `FA`/`FF` swaps.
  - Missing vault outputs or inputs.
  - An NFT output that isn't a burn, or an NFT amount other than 1.
  - Liquidation at lock height 999 (1000 and 1001 are accepted), a time-based locktime, and all-final sequences.
  - A product that overflows 64 bits even though the quotient would fit.

## Behaviour kept as written
- **Rounding doesn't add up across installments (tested):** two partial repayments are each accepted (1100→800→700), leaving collateral 3183. Validation at `d=700` then requires 3182, so the next spend with 3183 is rejected.
- **Host mismatch:** the host repayment builder releases `floor(x·current_collateral/current_debt)`, but this predicate requires `U(x)=floor(x·C/T)`. After earlier rounding these can differ, and the predicate would then reject the host's transaction. I identified this but did not change the checks.

## Limitations
- **No index addition:** all indices here are constants, so the checked u32 index addition the spec mentions never comes up.
- **No current-height check:** liquidation enforces only a lower bound on the transaction's lock height; it can't read the current chain height.
- **Not covered here:** host construction, the authorization and vault programs, and ledger-level asset and fee balance are separate components.
- **Test values:** the tests use placeholder asset IDs and vault scripts, not real deployment values.