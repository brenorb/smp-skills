The vault compiles, but I could not get its execution tests running, so the policy is unverified at runtime. The build and tests pass on nothing except compilation, and the final test run fails.

**Project:** `contract/` (created with `simplex init contract`). The sample `p2pk` program and test were removed.

**Compile status**
- `simplex build` exits 0. `src/artifacts/metadata.json` covers `contract.simf` (CMR `3546233c…bbb01a` with default arguments).
- The generated binding is `ContractProgram` in `src/artifacts/contract.rs`.

**Interface** (`simf/contract.simf`)
- Deployment parameters: `ORACLE: Pubkey` (use A), `OWNER: Pubkey` (use B).
- Spender witnesses: `REPORT_HEIGHT: u32`, `REPORT_PRICE: u32`, `ORACLE_SIG: Signature`, `OWNER_SIG: Signature`.
- Checks, in order:
  1. `REPORT_HEIGHT >= 1000`.
  2. `REPORT_PRICE >= 100000`.
  3. `jet::check_lock_height(REPORT_HEIGHT)`, so the effective transaction lock height must be at least the report height.
  4. BIP340 verify of `ORACLE_SIG` over `H(BE32(height) || BE32(price))`, built with two `sha_256_ctx_8_add_4` calls (8 bytes).
  5. BIP340 verify of `OWNER_SIG` over `jet::sig_all_hash()`.
- No output, count, fee, or extra signature checks were added.

**Tests**
- `tests/contract.rs` has 27 cases covering:
  - acceptance at the boundaries (height 1000, price 100000, lock at or above the report height);
  - rejection below each threshold;
  - final sequence, time-based locktime, and zero locktime;
  - oracle signatures with the wrong price, wrong height, wrong key, a 9-byte preimage, raw unhashed preimage, and all-zero bytes;
  - owner signatures that are invalid, from the oracle key, from a third key, or over a mutated output.
- None of them has executed. `simplex test --no-simplex --show-output` fails to compile the harness (`tests/common/mod.rs`), so the suite runs zero tests.

**Why the harness fails**
- The installed CLI is Simplex 0.3.0, which pulls SimplicityHL 0.9.0. The skill's fixture targets 0.7.2 (`TemplateProgram::new_with_unstable`, `parameters()`, `witness_types()`, `instantiate(_, bool)`, `BlockHash::all_zeros`). It fails in six places.
- I could not find the 0.9.0 satisfy/execute path. Probing `simplex::program::Program` found `get_cmr`, `get_script_pubkey`, `get_arguments`, and `get_witness_types`, but no satisfy or execute method under the names I tried. The session time limit was also nearly spent.
- I left the fixture copy unmodified and did not rewrite the harness on guesses.

**Other limitations**
- The skill's references target Simplex 0.0.12. The installed toolchain is 0.3.0, and `Cargo.toml` uses `smplx-std = "0.3.0"` as the initializer generated it.
- The oracle message is the `sha_256_ctx_8_add_4` construction. I assumed `add_4` takes a `u32` in big-endian order. This is unverified, and the planned tests would be the check.
- Acceptance means only that the predicate passes. The contract has no upper deadline, and the oracle report is reusable across any transaction that meets the lock.

**To finish:** port `tests/common/mod.rs` to the 0.9.0 satisfy/execute API, or use the SDK's execution helper if it exists, then rerun `simplex test --no-simplex --show-output`. The tests in `tests/contract.rs` are written against the fixture's `evaluate`/`Tx` interface and need the oracle signatures to be produced with the secp256k1 helpers already in that file.