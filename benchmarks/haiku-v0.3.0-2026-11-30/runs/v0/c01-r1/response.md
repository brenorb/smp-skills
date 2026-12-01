The contract is built and the offline execution suite passes: 10 of 10 tests, with positive and negative cases.

**Contract** (`contract/simf/contract.simf`)
```simf
fn main() {
    let pk: Pubkey = param::PUBLIC_KEY;
    let sig: Signature = witness::SIGNATURE;
    jet::bip_0340_verify((pk, jet::sig_all_hash()), sig);
}
```

**Interface**
- Deployment parameter: `PUBLIC_KEY: Pubkey` (32-byte x-only key). The benchmark instance uses A = `79be667e…1798`.
- Spend witness: `SIGNATURE: Signature` (64-byte BIP340 signature).
- Accepts exactly when the signature verifies over the native `sig_all_hash()`. There is no other branch and no extra policy on version, locktime, sequences, outputs or input count.

**Validation**
- `simplex build` succeeded, and `src/artifacts/metadata.json` covers `contract.simf`. The sample `p2pk.simf` and its `todo!()` test were removed.
- `simplex test --no-simplex --show-output` passes 10/10. Positive cases: literal A with a signature from fixture key 1, a non-default version, locktime and extra-input transaction, and the same program with another key. Negative cases, each checked at the expected stage: invalid signature, signature from another key, key-2 parameter with key-1 signature, output altered after signing, missing witness, malformed signature encoding, missing argument.
- The literal A is confirmed by the positive test: it accepts A with a signature from fixture key 1, which only succeeds if key 1's x-only public key is A.

**Limitations and deviations**
- **SDK version:** the skill specifies `smplx-std = "=0.0.12"`, but the installed CLI is 0.3.0. Pinning 0.0.12 failed offline because a crate was missing from the cache, so I used 0.3.0 and built against simplicityhl 0.9.0.
- **Fixture adapted:** the bundled `contract_test_fixture.rs` targets the 0.0.12 API and did not compile against 0.9.0. I rewrote its execution path in `tests/common/mod.rs` on `CompiledProgram`, using the same environment and signing logic. Parameter and witness types are hard-coded for this contract's interface, so the harness is not generic.
- **Not a blockchain test:** the tests run in an offline Elements-style transaction environment with synthetic inputs and outputs. They do not cover regtest, broadcast or consensus inclusion.
- **Not run separately:** I did not run `cargo check --offline`, since direct Cargo is not permitted. The `simplex test` run compiles the crate, including the generated bindings.
- **Compiler warning:** none. The harness's unused `Hash` import was removed.