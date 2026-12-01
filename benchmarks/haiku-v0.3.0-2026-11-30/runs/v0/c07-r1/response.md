The contract compiles, but the execution tests do not. The test harness fails to compile, so no acceptance or rejection case has run. I'm stopping here because the session time limit (2400 s) is close.

**What's built and verified**
- Project: `contract/` created with `simplex init contract` (CLI is Simplex 0.3.0; the init pinned `smplx-std = "0.3.0"`, which I kept).
- `simplex build` succeeds, and `src/artifacts/metadata.json` covers `contract.simf` with CMR `ae7c7466…bf2a`. The default-argument CMR is not a deployment address.

**Interface** (`simf/contract.simf`)
- Hot key A and cold key B are hard-coded literals (`0x79be…1798`, `0xc604…09ee5`), so there are no deployment parameters.
- Witness `SPEND_PATH: Either<(Signature, u32), Signature>`.
  - `Left((hot_sig, lock_input))`: requires tx version ≥ 2, `input_sequence(lock_input)` parsed by `parse_sequence` as a block-based lock (bit31 clear, bit22 clear) with distance ≥ 1000, and a BIP340 signature by A over `sig_all_hash()`.
  - `Right(cold_sig)`: BIP340 signature by B over `sig_all_hash()`, with no time check.

**Aggregate distance (C05 semantics)**
- The skill's `tx_lock_distance` and `check_lock_distance` jets do not exist in this build, so I could not use them.
- The current-input-only workaround from the skill would not match the spec, because another input may satisfy the check.
- Instead, the spender supplies the index of a qualifying input as a pointer. The program reads that input's sequence from the environment. Out-of-range or non-qualifying indices reject. This accepts exactly when the aggregate maximum is ≥ 1000 and the version is ≥ 2. It is a sound certificate, not a loop over all inputs.

**Validation status**
- `tests/contract.rs` has 26 cases covering the hot boundary (999 rejects, 1000 accepts), version 0/1/3, disabled, time-based and final sequences, the other-input index, an out-of-range index, invalid and wrong-key signatures, tampered transactions, and cold acceptance with no lock.
- `tests/common/mod.rs` is adapted from the skill fixture to simplicityhl 0.9.0. The fixture's API is for 0.0.12, and this build's API differs. `CompiledProgram::new(src, args, false, Box<ElementsJetHinter>)` works.
- It fails to compile at `WitnessValues::from(...)`. I could not find a constructor that accepts witness values keyed by the program's witness types. The remaining candidates were not probed in time.
- So: no tests have run, and the `cargo` target for `contract` currently fails. `simplex test --no-simplex --show-output` will report this error.
- `cargo check --offline` was not run separately.

**Limitations**
- The execution harness is incomplete, so no acceptance or rejection behaviour is verified yet.
- The hot-path index is a spender hint. Its soundness rests on the environment lookup, not on the witness.
- The lock logic relies on `parse_sequence` and `input_sequence`, which compile but are unverified at runtime.
- Key identity (A = secret 1, B = secret 2) is assumed from the generator-multiple identities, not checked by any passing test.

**Next step:** find the `WitnessValues` constructor in simplicityhl 0.9.0 (or the replacement for it). Then rerun `simplex test --no-simplex --show-output` and fix any failures.