The contract is built and its suite passes: 25 tests, 0 failures, run with `simplex test --no-simplex --show-output`.

## Project

`contract/` in the workspace, created with `simplex init contract`. The sample `p2pk` contract and dummy test were removed. `Simplex.toml` sets `src_dir = "./simf"`, `simf_files = ["*.simf"]` and `out_dir = "./src/artifacts"`. The tests live in `tests/contract.rs` and use the skill's fixture, copied unchanged to `tests/common/mod.rs`. I added `hex = "0.4"` under `[dev-dependencies]` for the fixture.

## Interface

- Source: `simf/contract.simf`. `simplex build` succeeded, and `metadata.json` lists `contract.simf`.
- Deployment parameters: none. Key A is the literal `0x79be667e…1798`.
- Witness: `SIG: Signature` (64-byte BIP340 signature).
- Predicate: `bip_0340_verify((A, digest), SIG)`, where
  `digest = SHA256(G || G || BE32(V) || BE32(L) || E || inputs_hash || input_utxos_hash || BE32(i))`.
  - `G` = `genesis_block_hash`, `V` = `version`, `L` = `lock_time` (raw), `E` = `tap_env_hash`, `i` = `current_index`.
  - Built with `jet::sha_256_ctx_8_*` (streaming SHA-256; no outputs, issuances or surjection proofs).
- Choices I made:
  - `G || G` is implemented literally, as the request states it. The genesis hash appears twice.
  - `L` uses the raw `jet::lock_time()`, not the effective `tx_lock_time()`.

## Validation (executed)

- Acceptance (7 tests): the key-A signature over the digest is accepted for the base transaction, at a nonzero input index, with a nonfinal locktime, with a height-range locktime and version 1, with changed outputs, with extra outputs, and with a changed issuance.
- Rejection (18 tests, each asserted to fail at the `execution` stage, not from a fixture or witness error):
  - Authorization: signature by key B, invalid signature, and a signature over `sig_all_hash` instead of the digest.
  - Each committed field: version, locktime, genesis, internal key (which feeds `E`), executing index, added input, outpoint txid and vout, sequence, annex, UTXO amount, asset and script, and another input's UTXO.
- Missing witness: fails at `satisfaction`.
- The expected digest is computed independently in the test from the jets listed above.

## Limitations

- `E` is only varied through the internal key. Changing the executing leaf or tap path was not tested.
- No regtest or consensus test was run. The checks are offline execution in the fixture's transaction environment.
- The `digest` helper in the tests follows the same reading of the spec as the contract. It catches implementation mistakes, not spec misreadings.
- Confidential outputs and proofs were not tested, since the request excludes them.