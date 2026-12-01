The contract is built and all 21 offline execution tests pass. One finding matters more than the code: the fixed hash is the SHA-256 of the key with secret 1 (`79be667e…`, the generator point). Anyone can sign with that key, so anything locked to this program is spendable by anyone.

## What was built

Project: `.../scratchpad/bench/runs/v3/c02-r2/contract` (created with `simplex init contract`).

- **Program:** `simf/contract.simf`. Both steps are asserts or verifications, so either failing rejects the spend.
  1. `SHA256(PUBLIC_KEY)` must equal the fixed literal `0x132f39a98c31baaddba6525f5d43f2954472097fa15265f45130bfdb70e51def`.
  2. `jet::bip_0340_verify((PUBLIC_KEY, jet::sig_all_hash()), SIGNATURE)`.
- **Interface:** no deployment parameters; the hash is a literal.
  - `witness::PUBLIC_KEY`: `Pubkey` (32-byte x-only key)
  - `witness::SIGNATURE`: `Signature` (64-byte BIP340)
- **Build:** `simplex build` succeeded. `src/artifacts/metadata.json` lists `contract.simf` (CMR `08b9f1ae…`), and the binding `src/artifacts/contract.rs` was generated.

## Validation

- `simplex test --no-simplex --show-output` (run from `contract/`): **21 passed, 0 failed**.
- Test file `tests/contract.rs`, using the fixture copied unchanged to `tests/common/mod.rs`. I added `hex = "0.4"` under `[dev-dependencies]`.
  - **Acceptance:** key 1 with a valid signature is accepted for several other transactions (version, locktime, sequence, outputs, extra input, annex).
  - **Rejections:** keys 2, 3 and 8 with their own valid signatures (hash mismatch); a zero key; key 1 with signatures from other keys or invalid data; a signature over a different message; and a missing witness, which fails at satisfaction.
  - **Signature coverage:** a signature over the default transaction is rejected for changes to version, locktime, sequence, annex, input outpoint, input amount, input script, extra input, output amount, output script, output asset and output count.
- Key 1's hash matches the fixed literal, so the source was used unchanged in every test.

## Limitations

- Execution tests only. I did not run a regtest fund-and-spend or broadcast, and did not test chain inclusion.
- The program does not check the transaction's outputs, amounts or fees. Those are outside the requested policy.
- Ran only the Simplex CLI offline. The probe test that printed key hashes was deleted.