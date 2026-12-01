The contract is built and all 22 offline execution tests pass. One limitation matters: the fixed key can't be signed in the test environment, so the positive paths run on a copy with test key 1 substituted for that literal.

**Project:** `contract/` (created with `simplex init contract`)
- `simf/contract.simf`: the spending program. `simplex build` succeeded with no errors, and `src/artifacts/metadata.json` lists `contract.simf` with its CMR (`217a6a62…c359`) and generated Rust bindings.
- `tests/contract.rs`: 22 acceptance/rejection tests.
- `tests/common/mod.rs`: the bundled fixture, copied unchanged.
- Changed scaffolding: `Simplex.toml` now sets `src_dir`, `simf_files` and `out_dir` as the skill specifies. `Cargo.toml` has a `hex = "0.4"` dev-dependency for the fixture. I removed the sample `p2pk.simf` and `p2pk_test.rs`.

**Interface**
- No deployment parameters. The key is the literal `0x9bef8d55…c9964`.
- One witness: `witness::SIG: Signature`.
- Program logic:
  - `T = H(BE32(V) || inputs_hash || output_hash(0) || output_scripts_hash || input_utxos_hash)`. `output_hash(0)` is unwrapped, so output0 must exist.
  - `M = H(genesis_block_hash || T || tap_env_hash || BE32(current_index))`.
  - `bip_0340_verify((key, M), SIG)`.
  - `t = tx_lock_time()`, then `elapsed = t − 1734967235` as u32 with the borrow rejected, then `ceiling = 1000 + elapsed` as u64 with the carry rejected.
  - `assert total_fee(asset 0) < ceiling`.

**Validation**
- Fee bound: one below the ceiling accepts; at or above it rejects. Also checked at the epoch (ceiling 1000) and at `u32::MAX`.
- Lock time: a pre-epoch time and a height-type lock both reject. A final sequence disables the lock and rejects.
- Fees in other assets are excluded from the ceiling.
- Signature coverage: `output0` amount and script are committed. Later output scripts, inputs, version, genesis and executing index are committed. Later output amounts and assets are not committed. Locktime is not committed, so the same signature passes at a larger ceiling and fails when the fee exceeds a smaller one.
- Signature failures reject: a wrong key, `@INVALID`, a `sig_all_hash` signature instead of `M`, and a missing witness (which fails at satisfaction).
- The test's expected digest is computed from native jets, not from the contract's code.

**Limitations**
- The fixed key is not a test secret. Signing tests substitute `pubkey(1)` for that literal, and the source is otherwise unchanged. Nothing executes against the real fixed key, which is only checked by compilation.
- The fixture does not enforce ledger balance or consensus. Its default spends are not balanced, and inclusion and finality are untested. Ordinary spend checks, regtest and `#[simplex::test]` were not run.
- Nonce, range-proof and surjection-proof commitments are not tested. The contract hashes them only through `output_hash(0)`, and the other outputs are unconstrained.
- The ceiling overflow check cannot fire with a 32-bit `t`, so that branch is present but untested.
- The lock time is only a lower bound. Nothing prevents spending with a low locktime or after the ceiling has grown.