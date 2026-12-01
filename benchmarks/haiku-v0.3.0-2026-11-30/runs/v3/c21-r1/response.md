The contract is built and all 31 execution tests pass. The project is at `contract/` under the run directory.

**Files**
- `contract/simf/contract.simf`: the spending predicate. `simplex build` produced `contract.simf` in `metadata.json` and the Rust binding `src/artifacts/contract.rs`.
- `contract/tests/contract.rs`: 31 acceptance and rejection tests, copied from the skill fixture (`tests/common/mod.rs`, unchanged).
- `contract/Simplex.toml`, `Cargo.toml`: build settings, and `hex = "0.4"` added as a dev-dependency.
- I removed the scaffold `p2pk` files.

**Interface**
- Deployment parameters: `CA` (u256), `C` (u64), `PA` (u256), `P` (u64), `R` (u64), `E` (u32), `BN`, `LN`, `PH`, `LA`, `LF`, `FA`, `FF` (u256 each).
- Spender witness: `SELECTOR: Either<Either<(),()>, Either<Either<(u64,u64),u64>,u64>>`.
  - `Left(Left(()))` acceptance.
  - `Left(Right(()))` cancellation.
  - `Right(Left(Left((d,x))))` partial repayment.
  - `Right(Left(Right(d)))` full repayment.
  - `Right(Right(d))` liquidation.
- State `(a, d)` is not stored separately. The spender supplies `d` in the selector, and each input's script hash must equal `S(a,d)`, which is computed from the executing leaf and the state branches.

**Choices I made**
- A burn is an output with a null datum at key 0, and it must also explicitly carry the named NFT asset and amount 1.
- Explicit-only checks: confidential assets or amounts reject.
- The test helper computes `S(a,d)` independently in Rust. I found the tap hash conventions by probing the native jets: `TapData` is tagged as expected, while `build_tapbranch` and `build_taptweak` match the `/elements`-tagged variants.

**Validation**
- `simplex build`: exit 0, with `contract.simf` in the metadata.
- `simplex test --no-simplex --show-output --no-fail-fast`: 31 passed, 0 failed, 0 ignored.
- Coverage: every branch has at least one accepting execution. Rejections cover each requirement: wrong state script, wrong amount, wrong NFT or burn, `x=0`, `x=d`, collateral short by one, lender and protocol vault scripts and amounts, expiry at `E-1`, and wrong debt state.
- The positive cases cover the paid-zero partial, the partial that consumes the protocol vault, the partial after protocol fees are finalized, full repayment, and liquidation at `E` and `E+1`.
- The tests run in a local Simplicity transaction environment. I did not run regtest or check consensus.

**Limitations**
- The predicate does not enforce the host rounding behaviour. The host repayment builder computes `floor(x*current_collateral/current_debt)`, while this predicate uses `U(x)=floor(x*C/T)` with cumulative drift. These can differ, so a host-built repayment can be inconsistent with this predicate. I implemented the predicate as written and did not change the host behaviour.
- No test exercises a multi-installment sequence where rounding drift makes a later validation fail.
- Burn payloads in tests use `OP_RETURN PUSH1 0x00`; the predicate accepts any null-datum payload.
- Timelocks check only transaction lower bounds. There is no expiry in the cancellation, partial, or full branches, as specified.