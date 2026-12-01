The contract is built and all 15 offline execution tests pass.

**Project:** `contract/` (created with `simplex init contract`)
- `simf/contract.simf`: the spending program. `simplex build` lists it in `src/artifacts/metadata.json` with CMR `5123ab06…4894e`.
- `tests/contract.rs`: 15 acceptance and rejection tests. `tests/common/mod.rs` is the bundled fixture, copied unchanged.
- I removed the scaffolded `p2pk` sample and its dummy test, rewrote `Simplex.toml` with the `[build]` section, and added `hex = "0.4"` under `[dev-dependencies]` because the fixture uses it.

**Interface**
- No deployment parameters. The expected hash `132f39a98c31baaddba6525f5d43f2954472097fa15265f45130bfdb70e51def` is a literal in the source.
- `witness::PUBLIC_KEY`: `Pubkey` (32-byte x-only key).
- `witness::SIGNATURE`: `Signature` (64-byte BIP340 signature).
- Logic: SHA-256 over the 32 raw key bytes, `assert` equality with the literal, then `jet::bip_0340_verify((key, jet::sig_all_hash()), signature)`.

**Validation**
- The literal equals SHA-256 of test key 1 (x-only `79be667e…`, the generator point). I confirmed this by test, so the acceptance tests run against the real deployed source, not a modified copy.
- Acceptance: key 1 with its signature is accepted. Unrelated changes to locktime, sequence, version or outputs are accepted when the signature is over the same transaction.
- Rejection, all at the execution stage:
  - Key 2 with a valid signature (hash mismatch).
  - Key 1 with key 2's signature.
  - Invalid signature.
  - Signature over a different digest.
  - Zero key.
  - Signature computed over a different transaction for outputs, inputs, locktime, sequence and version.
  - Missing `SIGNATURE` witness, rejected at the satisfaction stage.

**Limitations**
- Execution was tested only in the offline Simplex transaction environment. No regtest or consensus-level validation was run.
- Only test key 1 is authorized by the fixed hash, so the only positive case is test key 1.
- The contract imposes no outputs, amount, fee or timelock checks, since the request did not ask for any.
- The first run of the deployed-source test expected rejection for key 1. That expectation was my mistake, because key 1 is the authorized key. I fixed the test; I did not change the contract.