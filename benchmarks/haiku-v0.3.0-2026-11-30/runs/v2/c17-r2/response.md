The contract is built and all 27 offline execution tests pass.

**Interface**
- Source: `contract/simf/contract.simf`, entrypoint `contract`, no deployment parameters. The public key is the literal `A = 79be667e…1798`.
- Witness: `SIG: Signature`, a 64-byte BIP340 signature by A.
- Check: `jet::bip_0340_verify((A, msg), SIG)`, where `msg = H(G || G || BE32(V) || BE32(L) || E || inputs_hash || input_utxos_hash || BE32(i))`. `G` is `genesis_block_hash`, `V` is `version`, `L` is `lock_time` (raw), `E` is `tap_env_hash`, `i` is `current_index`. All values come from the environment.
- Nothing about outputs, issuances, or output surjection proofs is checked.

**Validation**
- `simplex build` exited 0. `src/artifacts/metadata.json` lists `contract.simf` and generates `ContractProgram` bindings.
- `simplex test --no-simplex --show-output`: 27 tests run, 27 passed.
  - Acceptance (9): default tx, non-final locktime as height and as time, final sequence, version 1, outputs changed after signing, output count changed, issuance on the executing input changed, and the second input at index 1 and the first input with a second input present.
  - Rejection (18): a `sig_all_hash` signature, a signature from another key, an invalid signature, and a change to each committed field: version, raw locktime (including with final sequences), genesis, internal key, executing input sequence, outpoint, annex, amount and script, another input's amount and sequence, an added input, and the executing index.
  - Each rejection is checked to fail at the execution stage, not from a fixture or encoding mistake.
  - Expected digests are computed in the test from the native environment jets, not by reusing the contract's code.

**Changes to the scaffold**
- Removed the sample `simf/p2pk.simf` and `tests/p2pk_test.rs`.
- Added `hex = "0.4"` under `[dev-dependencies]` in `Cargo.toml`.
- Copied the bundled fixture unchanged to `tests/common/mod.rs`.
- In one batch I accidentally deleted `tests/contract.rs` right after writing it. I rewrote it with the same content, and the 27 passing tests ran against that version.

**Limitations**
- Execution only. These tests run the program in a local Elements transaction environment. They do not cover regtest or mempool/consensus inclusion.
- `Lock` is accepted as `u32` for `jet::lock_time()`. The raw-locktime tests (500 and 600000000) match the test-computed bytes, so the value is the raw locktime.
- The default `simplex` program signing (`ProgramSignature`) signs `sig_all_hash`, not this digest. A spender must sign the message above and supply it with `with_message`/a custom signature. I did not build a spend flow for this.
- The key A literal is the x-only generator point, the same as the fixture's test secret 1. Tests exercise it through `@MSG1`.