The contract builds and the 5 offline tests pass, but the acceptance path is not validated. I could not produce a valid signature over the message the contract checks, so no test proves that a correct spend is accepted.

**Project:** `contract/` (created with `simplex init contract`), with `simf/contract.simf`, `Simplex.toml` set to the skill's `[build]` section, and `tests/contract.rs`. I removed the scaffold `p2pk` sample and its stale generated artifacts, and copied the fixture unchanged to `tests/common/mod.rs`.

**Interface**
- No deployment parameters. The key A literal `79be667e…1798` is embedded in the program.
- Witness: `SIG: Signature` (64-byte BIP340 signature).
- Predicate: `message = H(G || G || BE32(V) || BE32(L) || E || inputs_hash || input_utxos_hash || BE32(i))`, then `bip_0340_verify((A, message), SIG)`. `G`, `V`, `L`, `E`, `inputs_hash`, `input_utxos_hash` and `i` come from `genesis_block_hash`, `version`, `lock_time`, `tap_env_hash`, `inputs_hash`, `input_utxos_hash` and `current_index`. No output, issuance, or surjection data is committed.

**Validation**
- `simplex build` succeeds, and `metadata.json` lists `contract.simf` with a CMR.
- `simplex test --no-simplex --show-output` runs 5 tests, all passing. They cover:
  - an all-zero signature is rejected at execution;
  - a valid BIP340 signature by key A over the fixture's `sighash_all` digest is rejected, since it signs a different message;
  - a signature by another key is rejected;
  - a missing witness is rejected at satisfaction;
  - a malformed witness is rejected at parsing.

**Limitations**
- **Acceptance is untested.** The fixture signs `sighash_all`, not this message. I tried to read the four input-side hashes from the Rust environment and could not: `ElementsEnv` and `CElementsTxEnv` expose none of them, and `main` cannot return a value for inspection. Without them, the test cannot sign the exact message. Fixing this needs either a public accessor for these hashes or a native helper for the message.
- The rejection tests show that the contract fails on those inputs. They do not show that it rejects a spend whose outpoint, sequence, annex or UTXO data changed while the signature stayed fixed.
- `P` is written as `G || G || …` exactly as specified. The double `G` looks like it may be a typo for a single `G`; I kept the literal form. Confirm before deployment.
- Jet names: the spec's `tapenv_hash` name does not exist; the compiler accepted `tap_env_hash`.