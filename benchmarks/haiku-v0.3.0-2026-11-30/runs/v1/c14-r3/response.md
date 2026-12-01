The contract compiles and the 7 offline execution tests pass. The main acceptance path is **not validated**: I could not produce a signature over the custom message, so no test shows that a correct signature is accepted.

**Files** (project at `scratchpad/.../c14-r3/contract`)
- `simf/contract.simf`: the spending program. I removed the scaffolded `p2pk.simf` and `tests/p2pk_test.rs`.
- `tests/common/mod.rs`: adapted from the bundled fixture. It signs `sig_all_hash`, not the custom message.
- `tests/contract.rs`: the tests.
- `Cargo.toml`: added `hex = "0.4"` under `[dev-dependencies]`.

**Interface**
- No deployment parameters. Key A is the literal `0x79be667e…1798`.
- One spend-time witness, `SIG: Signature` (64-byte BIP340 signature).
- The program computes `m = H(G‖G‖BE32(V)‖BE32(L)‖E‖input_hash(i)‖input_utxo_hash(i)‖outputs_hash‖issuances_hash‖output_surjection_proofs_hash)` with native jets, where `i = current_index()`. It then calls `jet::bip_0340_verify((A, m), SIG)`.
- The generated binding is `ContractProgram` in `src/artifacts/contract.rs`. `metadata.json` lists `contract.simf`.
- I wrote `G‖G` literally as requested. If `G‖E` or a different prefix was intended, the source needs a one-line change.

**Validation**
- `simplex build`: exit 0. All jet names resolved, and the artifact covers `contract.simf`.
- `simplex test --no-simplex --show-output`: 7 of 7 passed.
  - Control: a program verifying key A over `sig_all_hash` accepts a valid signature. This shows the harness's signing and execution path works.
  - Control: key B's signature over `sig_all_hash` is rejected by that program.
  - Contract: rejects a signature over `sig_all_hash` from key A.
  - Contract: rejects a signature from key B.
  - Contract: rejects an all-zero signature.
  - Contract: a missing witness fails at satisfaction.
  - Contract: a 2-byte witness fails at witness parsing.

**Limitations**
- **Not validated:** acceptance of a correct custom-message signature. The Rust `CElementsTxEnv` API does not expose the native component hashes, and `fn main()` must return unit, so a probe could not return them. The `dbg!` macro type-checks but does not expose a value. This is the main gap.
- **Not tested:** the sensitivity cases (changed outputs, locktime, version, sequence, extra input). Each of them needs a valid custom-message signature as the baseline, so they cannot run. The `issuances_hash` behaviour (adding an ordinary input invalidates the signature) is therefore implemented but not demonstrated.
- **Not tested:** the `surjection_proofs` term and the control block / `E` binding.
- `cargo check --offline` was not run, because only the `simplex` CLI was permitted.