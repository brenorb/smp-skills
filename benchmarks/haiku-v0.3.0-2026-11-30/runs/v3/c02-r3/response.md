The contract is built and all 10 execution tests pass. The fixed hash in the request is `SHA256(x-only bytes of test key 1)`, which means the program is spendable by anyone who holds secret key 1 (the generator-point key). Please check whether that is intended before using this for anything real.

**Interface**

- Source: `contract/simf/contract.simf`. Entrypoint `main`, no arguments.
- Deployment parameters: none. The expected hash is a literal in the source, as requested.
- Witnesses:
  - `PUBLIC_KEY: Pubkey` (32-byte x-only key)
  - `SIGNATURE: Signature` (64-byte BIP340 signature)
- Logic:
  1. `SHA256` over exactly the 32 raw key bytes, then `assert` equality with `0x132f39a98c31baaddba6525f5d43f2954472097fa15265f45130bfdb70e51def`.
  2. `jet::bip_0340_verify((PUBLIC_KEY, jet::sig_all_hash()), SIGNATURE)`.
- No other conditions. Version, locktime, sequence, outputs and extra inputs are unrestricted by the program.

**Validation**

- `simplex build` succeeded. `src/artifacts/metadata.json` lists `contract.simf` with CMR `01eaa84d…daa5d4`.
- `simplex test --no-simplex --show-output`: 10 of 10 passed.
  - Acceptance: the shipped program accepts `@PK1`/`@SIG1`. Acceptance holds for version, locktime, outputs and extra inputs changed while the signed transaction matches the executed one.
  - Rejection: keys 2 and 3 with their own valid signatures (hash mismatch); key 1 with key 2's signature; key 1 with `@INVALID`; key 1 with a signature over a custom digest.
  - Signature coverage: a signature over the base transaction rejects when the executed transaction differs in outputs, inputs or locktime.
  - A test checks that the fixed literal equals `pubkey_hash(1)` and differs from the hashes of keys 2 and 3.

**Repairs and cleanup**

- My first run asserted that no test key matched the literal. The shipped program accepted key 1, so the assumption was wrong. I replaced that test with the equality check above.
- Removed the init sample `simf/p2pk.simf`, its artifact `src/artifacts/p2pk.rs`, and the dummy `tests/p2pk_test.rs`.
- Added `hex = "0.4"` under `[dev-dependencies]` by editing `Cargo.toml`, since the Cargo CLI is not permitted.
- Copied the fixture unchanged to `tests/common/mod.rs`.

**Limitations**

- Only the offline fixture ran. I did not run regtest, so there is no chain-inclusion or `#[simplex::test]` coverage.
- The rejection tests return at the `execution` stage, so they confirm the program rejected rather than a fixture error.
- The contract checks only the signature and the hash. It does not enforce outputs, fees, timelocks or asset conservation. The request did not ask for those.