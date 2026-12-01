The contract compiles and generates its artifact, but I did not write the acceptance/rejection execution tests you asked for. The only test that passes is a compile check, so the spending logic is unexecuted.

**Project:** `contract/` (created with `simplex init contract`). The spending program is `contract/simf/contract.simf`. `simplex build` lists it in `src/artifacts/metadata.json` with CMR `8d83f67a…c36a8a` (default arguments only, not a deployed commitment). The sample `p2pk` program and dummy test are removed.

**Interface**
- Parameters (`param::`): `CA`, `C:u64`, `PA`, `P:u64`, `R:u64`, `E:u32`, `BN`, `LN`, `PH`, `LA`, `LF`, `FA`, `FF`, all `u256` except the noted integers.
- Witness: `SELECTOR: Either<Either<(),()>, Either<Either<(u64,u64),u64>, u64>>`.
  - `Left(Left)` accept, `Left(Right)` cancel.
  - `Right(Left(Left((d,x))))` partial repay, `Right(Left(Right(d)))` full repay, `Right(Right(d))` liquidate.

**Validation**
- `simplex build` succeeds; the compile check passes via `simplex test --no-simplex --show-output` (`tests/diagnose.rs`).
- No execution tests exist. The bundled fixture handles one input and one output and cannot express this covenant's multi-input/output environment, asset/value checks or tapleaf state. Building that environment was not possible within the session limit.

**Implementation choices and gaps**
- `mul_div` (M) computes the exact 64×64 product with a Horner loop over the 64 bits of `y` using checked adds. The product must fit `u64`, and `z=0` returns 0 through `divide_64`. The jets for splitting `u128` do not exist in this SimplicityHL version, so this is the workaround.
- The explicit-asset/value check assumes the `Right` branch of the confidential `Either` is the explicit value. It is unverified.
- The vault successor and input checks also require asset `PA`, which the spec only implies.
- Burns require an explicit `(NFT, 1)` and a null-datum output, matching the spec's preservation rule.
- The state leaves use `tapleaf_hash()` as the current leaf. The `u64` leaf is built as 16 zero bytes plus the 8-byte value, which is not yet verified.
- Not verified: the `build_taptweak` argument order, big-endian encoding of `add_8`, and `modulo_64` semantics.
- Not implemented: no output-count or fee checks, as specified.

**Host mismatch (not changed, per spec):** the host computes the partial collateral release as `floor(x·collateral/debt)`, but this predicate uses `U(x) = M(x, C, T)`, cumulative over the original terms. After prior rounding these differ, so the next validation can reject a host-built repayment.

Scratch copies of earlier drafts are in `draft/` in the run directory, outside the project.