The contract is built and all 9 offline tests pass.

**Project:** `contract/` (created with `simplex init contract`)

**Contract** (`contract/simf/contract.simf`):
```
fn main() {
    let public_key: Pubkey = param::PUBLIC_KEY;
    let signature: Signature = witness::SIGNATURE;
    jet::bip_0340_verify((public_key, jet::sig_all_hash()), signature);
}
```

**Interface**
- Deployment parameter `PUBLIC_KEY: Pubkey` (32-byte x-only secp256k1 key). The benchmark instance uses key A, `0x79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798`.
- Spend witness `SIGNATURE: Signature` (64-byte BIP340 signature over `jet::sig_all_hash()`).
- Accepts exactly when the signature verifies under `PUBLIC_KEY`. There are no other paths, timelocks, or output/asset checks.

**Validation**
- `simplex build` succeeded. `src/artifacts/metadata.json` lists `contract.simf`, and `src/artifacts/contract.rs` was generated.
- `simplex test --no-simplex --show-output` ran 9 tests, all passed (exit 0). They use the copied fixture (`tests/common/mod.rs`) and the policy cases in `tests/contract.rs`:
  - Accepts: key A with a key-A signature; key B with a key-B signature; key-A deployment accepts regardless of locktime, sequence, or version.
  - Rejects at execution: key-B signature under key A; all-zero signature; key-A signature under key B; signature after an output is mutated.
  - Rejects at the expected stages: missing witness (satisfaction); malformed witness (parsing).
- Negative cases assert the `execution` stage, so they fail for signature/environment reasons, not fixture errors.

**Limitations**
- I did not run `cargo check --offline`, because direct Cargo commands were prohibited. The test build compiled the generated bindings, though.
- The tests use the offline fixture's synthetic Elements environment, not a funded chain transaction or regtest. Passing them does not show ledger consensus validity.
- The metadata CMR (`16be469b…`) is for default arguments. I did not instantiate the contract with key A, so the deployment CMR and address are not computed.
- I removed the scaffold `simf/p2pk.simf` and `tests/p2pk_test.rs`. `Cargo.toml` gained `hex = "0.4"` under `[dev-dependencies]`, and the generated `Cargo.lock` is present. `skill/` and `toolbox/` are unchanged.