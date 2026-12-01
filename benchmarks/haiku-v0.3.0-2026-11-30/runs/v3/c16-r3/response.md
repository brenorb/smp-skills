The contract is built and all 29 offline execution tests pass. Note that the spec's prefix `P = G || G || ...` is implemented literally, with `G` twice; see the notes below.

**Project:** `contract/` (created with `simplex init contract`). The spending program is `simf/contract.simf`.

**Interface**
- No deployment parameters. Key A is the literal `0x79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798`.
- One witness: `SIG: Signature` (64-byte BIP340 signature).
- The program computes `H(G || G || BE32(V) || BE32(L) || E || BE32(current_sequence) || annex_encoding || outputs_hash || issuances_hash || output_surjection_proofs_hash)` and calls `jet::bip_0340_verify((A, digest), SIG)`.
- `G` is `genesis_block_hash`, `V` is `version`, `L` is `lock_time`, `E` is `tap_env_hash`. `annex_encoding` is `jet::annex_hash`, giving `00` or `01 || annex_hash`.
- The current outpoint and UTXO hash are omitted, and no index bytes or other-input hashes are included.

**Validation**
- `simplex build` succeeded. `src/artifacts/metadata.json` lists `contract.simf` with CMR `7050d114…0314949`.
- `simplex test --no-simplex --show-output`: 29 run, 29 passed. The tests use the bundled fixture, copied unchanged to `tests/common/mod.rs`.
  - Acceptance: default spend, various sequences, nonzero locktimes, annex, current-input issuance, second input as executing input, version 1, confidential output.
  - Uncommitted fields accept: current outpoint; current asset/amount/script; other input's outpoint/UTXO; other input's sequence.
  - Committed fields reject: current sequence; annex presence and content; output amounts and scripts; issuances; an added input (via `issuances_hash`); surjection proof; version; lock time; genesis hash; internal key.
  - Authorization rejects: other key (secret 2); invalid signature; a `sig_all_hash` signature by key A; digest without the second `G`; digest with outputs and issuances swapped.
  - `rejects()` requires the failure to come from program execution, not compilation, witness or satisfaction.

**Notes and limitations**
- The request's prefix `G || G` is implemented literally, with the genesis hash twice. If a single `G` was intended, the change is one line in `simf/contract.simf` and in the test digest.
- I did not run a mutation check, so the tests are shown to accept and reject as expected, not to catch every possible wrong encoding.
- The test digest is built from the same native jets, so it checks the program against the stated encoding, not against an independent Elements implementation.
- No regtest or chain broadcast was run; these are execution-environment results, not consensus validation.
- Only `simf/contract.simf` and the tests were added. The initializer's `p2pk` sample and its dummy test were removed, and `hex = "0.4"` was added as a dev-dependency. `skill/` and `toolbox/` were not modified.