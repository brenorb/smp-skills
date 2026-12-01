The contract compiles and `simplex build` covers it, but I could not execute any acceptance or rejection tests. The test suite is empty, so the policy is unvalidated beyond compilation.

**Project:** `scratchpad/bench/runs/v0/c05-r1/contract` (created with `simplex init contract`). The policy is in `simf/contract.simf`. `simplex build` exits 0, and `src/artifacts/metadata.json` lists `contract.simf` with CMR `ea7ab2b8…2620`. That CMR uses default arguments, so it is not the deployed escrow's commitment.

**Interface**
- Parameters: `SENDER`, `RECIPIENT`, `ESCROW` (all `Pubkey`). They are meant to be instantiated with the sample literals A, B and C, but no instantiation has been run.
- Witness `PATH`: `Either<(Option<Signature>, Option<Signature>, Option<Signature>), (Signature, u32)>`.
  - `Left` (cooperate): slots are sender, recipient, escrow. Each present signature is verified against its slot key with `bip_0340_verify` over `sig_all_hash`, an invalid present signature aborts, and the count must equal exactly 2. There is no time check.
  - `Right` (recovery): a sender signature plus a u32 input index. It requires `version >= 2`, and that input's sequence must parse as a block-based, non-disabled lock with distance `>= 1000`. There is no current-input age check and the escrow key has no path here.

**Aggregate check.** `jet::tx_lock_distance` and `jet::check_lock_distance` do not exist in this CLI. The check is instead reproduced by a pointer. The aggregate is at least 1000 exactly when some input qualifies with distance at least 1000, and the program reads the sequence named by the index from the environment with `jet::input_sequence`. The spender can point at a bad index, but cannot change the sequence it reads. An out-of-range index yields `None` and rejects.

**Validation**
- Passed: `simplex build` (the contract is in the generated metadata).
- Not run: any execution tests. `simplex test --no-simplex --show-output` reports 0 tests run.

**Limitations and blockers**
- The installed toolchain is Simplex 0.3.0 (`smplx-std = "0.3.0"`, simplicityhl 0.9.0). The skill documents 0.0.12, and its test fixture (`assets/contract_test_fixture.rs`) does not compile against this API. I kept the generated `0.3.0` pin rather than the skill's `=0.0.12`.
- I could not find the 0.3.0 witness-satisfaction and execution API by compiler probes, and I am not permitted to read dependency sources. So I removed my non-compiling harness and the placeholder test to keep the suite clean.
- The index-pointer approach is my design choice, not a direct reproduction of the max over all inputs. Logically it gives the same threshold result, but it is unverified.
- Out-of-range index rejection, version < 2 rejection, a disabled or time-based qualifying input, and the cooperate exactly-two rule are all untested.
- I deleted the initializer's sample `p2pk.simf` and dummy test. `src/artifacts` now holds the generated bindings. `Cargo.toml` is unchanged from the generated version.