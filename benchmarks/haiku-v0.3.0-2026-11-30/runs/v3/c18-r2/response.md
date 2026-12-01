The contract builds and all 28 execution tests pass. The range-proof side of the commitment is not tested (details below).

**Project:** `contract/` in the workspace, created with `simplex init contract`. The spending program is `contract/simf/contract.simf`.

**Interface**
- No deployment parameters. Key A is the literal `0x79be667e…f81798`.
- One witness: `SIG: Signature` (64-byte BIP340 signature).
- Program: `main` reads `current_index()` and computes
  `H(G || G || BE32(V) || BE32(L) || E || inputs_hash || input_utxos_hash || output_hash(i) || BE32(i))`
  with a SHA-256 context. It then calls `bip_0340_verify((A, digest), SIG)`.
- `G` = `genesis_block_hash`, `V` = `version`, `L` = `lock_time` (raw), `E` = `tap_env_hash`, `i` = `current_index`.
- `unwrap(output_hash(i))` makes a missing indexed output reject.
- No other-output, issuance, surjection, signature-count or lock checks are added.

**Choices I made**
- I read `G || G` literally, as the request states it.
- I read "L" as the raw `lock_time()` jet.
- The digest is built as one streaming SHA-256 context, which equals `H` of the concatenation.

**Validation**
- `simplex build` succeeded, and `metadata.json` lists `contract.simf` with its generated binding.
- `simplex test --no-simplex --show-output --no-fail-fast`: **28 passed, 0 failed**.
- Each test runs the compiled program through the bundled fixture (`tests/common/mod.rs`, copied unchanged). It uses real Schnorr signatures and checks that the expected digest is built from native jets.
- Acceptance cases: default spend, a later input index, extra outputs with a locktime, changes to other outputs, an appended output, and a changed surjection proof.
- Rejection cases: key B's signature, an invalid signature, a signature over `sig_all_hash`, a missing indexed output, and no outputs.
- Each committed field is covered by a rejection test: indexed output amount, script and asset; nonce; value commitment; every input's sequence, outpoint and UTXO amount and script; added input; version; locktime; genesis; internal key (tap env); and index.

**Limitations**
- **Range proof is not tested.** The only range proof that parsed offline was the empty one, and I could not construct a second valid one, so I dropped the range-proof rejection test. The contract still hashes it through the native `output_hash(i)`, but this is verified by reading, not by execution.
- Tests run in the execution environment only, not on a regtest chain. Consensus inclusion is not exercised.
- The expected digest in the tests is computed from the same native environment the contract uses, so it checks the program's wiring rather than independently checking the jets.
- I removed the initializer's sample `p2pk` program and test. I added `hex = "0.4"` as a dev-dependency by editing `Cargo.toml` directly, since `cargo add` was not permitted.