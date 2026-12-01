The spending predicate compiles and its artifact coverage is verified, but I could not run any acceptance/rejection tests. The test suite is currently empty, so nothing is validated at execution time.

**Project:** `contract/` created with `simplex init contract`. The contract is in `contract/simf/contract.simf`. `simplex build` exits 0, and `src/artifacts/metadata.json` lists `contract.simf` with a CMR (`e2570c99…`) and the full flattened policy. I did not touch `skill/` or `toolbox/`.

**Interface**
- Parameters: `CA`, `C`, `PA`, `P`, `R`, `E` (u32), `BN`, `LN`, `PH`, `LA`, `LF`, `FA`, `FF`.
- Witness: `SELECTOR: Either<Either<(),()>, Either<Either<(u64,u64),u64>,u64>>`.
- Selector encodings:
  - acceptance: `Left(Left(()))`
  - cancellation: `Left(Right(()))`
  - partial: `Right(Left(Left((d,x))))`
  - full: `Right(Left(Right(d)))`
  - liquidation: `Right(Right(d))`
- State scripts are `S(a,d)` built from `jet::tapleaf_hash()`, `jet::build_tapbranch`, `jet::build_taptweak`, and tapdata leaves. Every state input is checked against `S(a,d)`, so `d` in the witness is bound by the input script.

**Implementation choices**
- `M(x,y,z)` is exact. This compiler has no jet that splits a u128 product, so the product is computed by a 64-step binary multiply that rejects when the product exceeds u64. `divide_64(product, z)` then gives floor and returns 0 for `z=0`.
- Asset and amount checks use `jet::input_amount` / `output_amount` (which return asset and value together) with `unwrap_right`, so confidential values are rejected.
- Burn outputs are checked with `jet::output_null_datum(i, 0)` plus the exact asset and amount.
- `check_lock_height(E)` is used for liquidation only.
- No signatures, counts, destinations or fee policies are added.
- Checked u32 index addition is not used, because no branch computes indices.

**Validation**
- Compilation: `simplex build` succeeded on the final source, and the metadata covers `contract.simf`.
- Execution: **not run.** The provisioned `simplex init` pulled `smplx-std 0.3.0`, which uses SimplicityHL 0.9.0. The skill's fixture targets the 0.7 API, and I could not find the 0.9 satisfy/execute entry points within the session. Probes ruled out `TemplateProgram` string constructors and node `satisfy`, `finalize`, `redeem` and `to_redeem`. `Program` exposes CMR, tapleaf and witness-type getters but no satisfaction method. I removed the probe and placeholder tests so no trivially passing suite is reported.

**Limitations and open items**
- The predicate's behavior is unverified at runtime. I checked only that it compiles and that the jets resolve.
- `Cargo.toml` still pins `smplx-std = "0.3.0"`, not the skill's `=0.0.12`. I left it unchanged because the offline cache built with it.
- The sample `p2pk` scaffolding is still present and unused.
- The spec says the host's partial release `floor(x*c/d)` can diverge from `U(x)` after prior rounding. I implemented `U(x)` as written and did not test that divergence.
- An early grammar error in my first draft was resolved by restructuring the file. I did not isolate the exact cause.
- Next step: find the 0.9 satisfy/execute API (or pin the skill's 0.7 toolchain), then restore the harness. Its design is a custom multi-input/output Elements environment, state scripts computed with tagged hashes and a tweak of the internal key, and cases for every branch above.