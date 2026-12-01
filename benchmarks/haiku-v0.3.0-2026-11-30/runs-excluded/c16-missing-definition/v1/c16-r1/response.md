The contract compiles, but I could not validate its main behavior. There is no passing acceptance test, and the digest-dependent rejection tests are ignored, so the commitment check is unexecuted.

**Files** (in `contract/`)
- `simf/contract.simf`: the policy. It is in the artifacts (`simplex build` succeeded and the generated `src/artifacts/contract.rs` binding exists).
- `tests/contract.rs`: the execution harness and cases.
- `Cargo.toml`: added `hex = "0.4"` as a dev-dependency.

**Interface**
- No deployment parameters. Key A is a literal in the source: `79be667e…1798`.
- One witness: `witness::SIGNATURE: Signature` (64-byte BIP340).
- The policy computes `H(P || BE32(current_sequence) || annex_encoding || outputs_hash || issuances_hash || output_surjection_proofs_hash)` using native jets. It verifies the signature over that digest with `jet::bip_0340_verify`.

**Assumptions I had to make** (the request mentions "C15" and "P", which I did not have)
- `P = genesis_block_hash || tap_env_hash || BE32(version) || BE32(lock_time)`. This is my reading of the shared conventions; it excludes the current index as instructed.
- `annex_encoding = 0x00` if there is no annex, otherwise `0x01 || annex_hash`.
- If C15 defines these differently, the contract must change.

**Validation**
- `simplex build`: passes. The metadata covers `contract.simf`. I removed the leftover `p2pk` scaffold.
- `simplex test --no-simplex --show-output`: 3 passed, 13 ignored.
  - Passing: key A is the x-only key of secret 1; an all-zero signature is rejected; an ordinary `sig_all_hash` signature is rejected.
  - Ignored: all acceptance cases and all commitment-based rejections (sequence, output, version, locktime, annex, extra input, wrong signer, different leaf, different internal key).

**Limitation**
- I could not compute the commitment digest in the test harness. A SimplicityHL `main` must return unit, `u256` cannot be destructured, and `lt_256`/`le_256` do not exist. So the harness cannot produce a valid signature over the commitment, and the positive reuse/annex/acceptance checks have not run.
- The copied execution fixture signs only the native `sig_all_hash`, so I did not use it for this policy. I removed the copy.
- `cargo check --offline` was not run, because only the Simplex CLI is permitted. `simplex test` compiles the crate, so bindings were compiled through that path.