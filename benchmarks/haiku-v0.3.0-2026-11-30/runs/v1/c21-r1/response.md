The lending predicate is in `contract/simf/contract.simf`. It builds with `simplex build`, and `simplex test --no-simplex --show-output` passes 32 of 32 offline execution tests. Positive cases are accepted and every negative case is rejected at the `execution` stage.

## Interface

Deployment parameters (fixed at instantiation): `CA`, `PA`, `BN`, `LN`, `PH`, `LA`, `LF`, `FA`, `FF` (all `u256`), `C`, `P`, `R` (`u64`), `E` (`u32`).

Spender witness `SEL: Either<Either<(),()>,Either<Either<(u64,u64),u64>,u64>>`:

| Witness | Branch |
|---|---|
| `Left(Left(()))` | acceptance (index 0) |
| `Left(Right(()))` | cancellation (index 0) |
| `Right(Left(Left((d,x))))` | partial repayment (index 1) |
| `Right(Left(Right(d)))` | full repayment (index 1) |
| `Right(Right(d))` | liquidation (index 0) |

The debt `d` is never trusted. Each state input must hash to `S(a,d)`, computed from the executing leaf (`jet::tapleaf_hash()`), so a wrong `d` fails the script check.

## Validation

- **Build:** `simplex build` exits 0. `metadata.json` lists `contract.simf` with its CMR. I removed the scaffold's `p2pk.simf`.
- **Tests** (`tests/lending.rs`, with a harness in `tests/common/mod.rs`):
  - Acceptance: positive case, wrong collateral state, active input state, short principal, wrong principal script, lender NFT not preserved, wrong index.
  - Cancellation: positive case, non-burn NFT output, wrong burn amount, active collateral.
  - Partial, paid = 0 / paid > 0 / fee in progress: positive cases, plus short protocol output, collateral off by one, wrong lender script, `x = 0`, `x = d`.
  - Full repayment: positive cases with fee in progress and after interest is paid, plus wrong lender script, short lender output, non-burn BN.
  - Liquidation: lock time at `E` accepted; `E-1`, no lock, wrong debt witness, wrong burn amount rejected.
- The expected values were computed by hand from the spec (for example `U(300)=545`, `U(5)=9`, `Q(95)=9`), not taken from the program.
- The positive tests only pass if my independent `S(a,d)` matches the native jet output. That is evidence the tagged-hash model is right in this environment.
- I did not run `cargo check --offline`, since direct Cargo is not permitted here. The `simplex test` run compiled the bindings.

## Implementation choices and limitations

- **Multiplication.** This SimplicityHL jet set has no `u128`→`u64` split (`split_128`, `high_64`/`low_64` with arguments, and shift jets do not exist). So `M(x,y,z)` uses an unrolled 64-step Horner recurrence with `checked_add`. It rejects exactly when `x*y ≥ 2^64`, and `divide_64` finishes the floor division. The function is long but exact.
- **Jet names I could not confirm from documentation:** `tapleaf_hash()` as the current leaf, and `output_null_datum(i,0)` returning `Some` for a burn. The types came from compiler diagnostics. The tests cover them only in this offline model, not on a live node.
- **Harness:** I did not use the bundled single-input fixture, because it cannot express multi-input, multi-output covenant state. I wrote a new harness with the same structure, which is adapted rather than copied.
- **Host mismatch (not changed):** the host builder computes `floor(x*collateral/debt)`, but this predicate requires `U(x) = M(x,C,T)` with cumulative checks. The two can diverge after prior floors. Per the spec, the predicate keeps its own checks. I did not write a test for the drift sequence.
- **Expiry:** no expiry check exists at acceptance, cancellation, or repayment, and full repayment is allowed after `E`. Liquidation is only a lower-bound lock, so it is accepted at `E`.
- **Not checked, as specified:** no signatures, payout destinations, protocol-vault consumption once interest is fully paid, or `d > 0` on full repayment.
- **Scope:** these are offline execution results only. They do not establish chain inclusion or consensus-level validity of the full transaction.