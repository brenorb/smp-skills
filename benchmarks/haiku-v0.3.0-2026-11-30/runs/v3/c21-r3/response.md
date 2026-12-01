The contract is built and all 9 execution tests pass. The source is `contract/simf/contract.simf`, in the project at `scratchpad/bench/runs/v3/c21-r3/contract`.

**Interface**

- Deployment parameters: `CA:u256`, `C:u64`, `PA:u256`, `P:u64`, `R:u64`, `E:u32`, `BN:u256`, `LN:u256`, `PH:u256`, `LA`, `LF`, `FA`, `FF:u256`.
- Spender witness `SELECTOR: Either<Either<(),()>, Either<Either<(u64,u64),u64>,u64>>`. Its variants are:
  - `Left(Left(()))`: acceptance.
  - `Left(Right(()))`: cancellation.
  - `Right(Left(Left((d,x))))`: partial repayment.
  - `Right(Left(Right(d)))`: full repayment.
  - `Right(Right(d))`: liquidation.
- `S(a,d)` is the script hash of `0x5120 || tweaked_x`, built from `tapleaf_hash`, `build_tapbranch`, `build_tapdata` leaves and `build_taptweak` on the fixed internal key.
- Arithmetic follows the request: `M(x,y,z)` rejects a product above u64 and returns 0 when `z = 0`. Checked add/sub reject carry and borrow.

**Validation**

- `simplex build` succeeded. `metadata.json` lists `contract.simf` and generates `src/artifacts/contract.rs`. Its CMR is for default arguments, not a deployed commitment.
- `simplex test --no-simplex --show-output --no-fail-fast`: 9 tests, 9 passed, 0 failed.
- Coverage: acceptance (accept, plus rejects for 12 field mutations), cancellation (accept, plus 5 rejects), liquidation boundary (`E-1` rejects, `E` and `E+1` accept, time-range locktime rejects, all-final sequences reject, one nonfinal input accepts), partial repayment with `paid==0` and `paid>0`, full repayment with `paid==0`, protocol-active, and protocol-final.
- Protocol-final partial repayment accepts with no protocol input or output.
- Missing selector stops at `satisfaction`.

**Repairs**

- The first test run failed every acceptance path with "Jet failed". The contract was not at fault. My test-side taproot formula used plain BIP341 tags. A temporary diagnostic showed the jets use `TapBranch/elements` and `TapTweak/elements`, while `TapData` matched. I fixed the test helper and deleted the diagnostic file.

**Limitations**

- **Host mismatch, not changed:** the host computes `floor(x*current_collateral/current_debt)`. The predicate uses `U(x)=floor(x*C/T)`. These can differ, and cumulative rounding can make later collateral validation fail. The predicate checks are unchanged.
- **Rejection specificity:** the fixture reports every program rejection as "Jet failed during execution", so a rejection test confirms rejection but not which assertion fired. Each rejection case changes one field from a passing transaction.
- **Not tested:** confidential asset or value inputs (they should reject through `unwrap_right`), full repayment at `d=0`, and a partial repayment in which the protocol vault is still active. The protocol-active path is exercised only through full repayment.
- **Fixed sample values:** the tests use `C=1_000_000`, `P=100_000`, `R=1000`, `E=800_000`. They do not use the sample keys or any deployed hash values.
- **No consensus check:** execution tests run offline in the Simplicity environment. They do not cover regtest inclusion, chain height, or UTXO age.
- **Naming:** the conventions use `E` for `tap_env_hash`, but the request uses `E` for expiration height. I followed the request. The leaf in `current_tapleaf_hash` is `jet::tapleaf_hash()`.