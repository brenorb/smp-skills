The contract is built, and all 21 offline execution tests pass. One part of the spec needs your confirmation: it says `P = G || G || ...`, and I implemented the duplicated `G` literally.

**Project:** `contract/` (created with `simplex init contract`)
- `simf/contract.simf`: the spending program
- `tests/contract.rs`: 21 acceptance and rejection tests
- `tests/common/mod.rs`: the bundled fixture, copied unchanged
- `Cargo.toml`: added `[dev-dependencies] hex = "0.4"` for the fixture
- Removed the unused scaffolding `simf/p2pk.simf` and `tests/p2pk_test.rs`. The dummy test was `todo!()` and would have failed.

**Interface**
- Program has no deployment parameters. Key A is the literal `79be667e…f81798`.
- One witness: `witness::SIG: Signature` (64-byte BIP340 signature).
- Message: `H(G || G || BE32(V) || BE32(L) || E || inputs_hash || input_utxos_hash || BE32(i))`, a single SHA-256 over 172 bytes. `G` = `genesis_block_hash`, `V` = `version`, `L` = `lock_time` (raw), `E` = `tap_env_hash`, `i` = `current_index`.
- Verified with `jet::bip_0340_verify((A, message), SIG)`. No output, issuance or surjection commitments.

**Validation**
- `simplex build` succeeded. `metadata.json` lists `contract.simf` with a CMR.
- `simplex test --no-simplex --show-output`: 21 run, 21 passed.
  - Accepted: a signature over the commitment; outputs changed, added or removed; scriptSig changed; executing the second input of a two-input transaction with a matching signature.
  - Rejected: a standard `sig_all_hash` signature from key A; a wrong key; an invalid signature; changed version, raw locktime, sequence, annex, genesis hash or internal key; changed current UTXO script, asset or amount; changed other-input sequence, UTXO or annex; an added input; a different executing index.
- Each rejection asserts the failure came from program execution, not from a fixture error.

**Limitations**
- The test digest is rebuilt from native jets in the test, not from the contract's code. It was written by the same author as the contract, so a shared misreading of the spec would pass both.
- Key A is the generator point, which is secret 1 in the fixture, so `@MSG1` signs with key A.
- The contract does not restrict outputs, so a valid signature can be used with any outputs. That is what the spec asks for, but it means no payout destination is enforced.
- Only offline execution was run. No regtest or on-chain test was run, and no node inclusion was checked.
- The tap leaf and tap path parts of `E` are covered only by the internal-key test.

If `G || G` was meant to be a different operand, tell me which named value it should be and I will change the one line.