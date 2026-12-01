The covenant compiles, but **none of the execution tests ran**. `simplex test --no-simplex --show-output` reports "0 tests run" (exit 4). I could not get an execution harness working against the installed SDK, so the behavior is unverified beyond successful compilation.

**Project:** `scratchpad/bench/runs/v0/c20-r1/contract`
- `simf/contract.simf`: the spending program. `simplex build` succeeds, and `src/artifacts/metadata.json` covers `contract.simf` with generated bindings.
- `Cargo.toml`: adds `hex` as a dev-dependency.
- `pending_tests/`: the harness and 46 acceptance/rejection cases, written but not compiled. They are outside `tests/` so the test target builds.

**Interface**
- Parameters: `COLLATERAL_ASSET`, `PREMIUM_ASSET`, `SETTLEMENT_ASSET` (`u256`), `COLLATERAL_PER_CONTRACT`, `PREMIUM_PER_COLLATERAL` (`u64`), `EXPIRY_TIME` (`u32`), `USER_KEY` (`Pubkey`).
- Witnesses: `CHOICE: Either<(u64,bool), Either<(),()>>` (`Left((c,change))` swap, `Right(Left(()))` withdrawal, `Right(Right(()))` reclaim) and `USER_SIG: Signature`. The signature is read on every path and verified only on withdrawal and reclaim.
- Branch logic follows the request. Inputs and outputs are read via `jet::input_amount`/`output_amount`, which return an `(asset, amount)` pair whose `Left` (confidential) form panics. Asset/amount checks reject missing positions. Premium uses `jet::multiply_64` (a `u128`) and `jet::div_mod_128_64(product, 1)` to get a `u64`.

**Limitations and open risks**
- **Unverified overflow check:** the premium overflow guard depends on `div_mod_128_64(product, 1)` failing when the quotient does not fit in 64 bits. I did not confirm that. If it wraps instead, the guard is broken. Those tests exist but never ran.
- **No execution evidence:** nothing above has been run through a transaction environment.
- **SDK mismatch:** the skill documents Simplex 0.0.12 / SimplicityHL 0.7.2. The installed CLI is 0.3.0, which resolves `simplicityhl` 0.9.0 and `elements` 0.27. The fixture API (`new_with_unstable`, `parameters()`, `satisfy`, `redeem().prune`) no longer exists, and I could not locate the satisfy/execute path with compiler diagnostics before the session limit. Porting `pending_tests/common/mod.rs` to the new API is the next step.
- **Interpretive choices:** witness names `CHOICE`/`USER_SIG` and the `(u64,bool)` payload layout are mine. Positions follow the request exactly (for example, swap input 0 and 1 amounts are read regardless of asset).
- **Not tested:** confidential-value rejection, since building confidential outputs in the harness was not attempted.