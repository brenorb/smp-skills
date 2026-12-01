The contract is built and all 19 offline execution tests pass.

**Project:** `/private/tmp/claude-501/-Users-brenorb-code-PROJECTS-BLOCKSTREAM-smp-skills/63e87847-b175-4ea0-ab77-53f4a0cce17b/scratchpad/bench/runs/v3/c01-r1/contract`

**Contract** (`simf/contract.simf`):
```simplicityhl
fn main() {
    let public_key: Pubkey = param::PUBLIC_KEY;
    let signature: Signature = witness::SIGNATURE;
    jet::bip_0340_verify((public_key, jet::sig_all_hash()), signature)
}
```

**Interface**
- Deployment parameter: `PUBLIC_KEY: Pubkey` (32-byte x-only key). The benchmark instance uses A = `79be667e…1798`.
- Spend witness: `SIGNATURE: Signature` (64-byte BIP340 signature).
- Accepts exactly when the signature verifies over the native `jet::sig_all_hash()`. There is no other branch, and no output, amount, timelock, or signature-count checks.

**Validation**
- `simplex build` succeeded. `src/artifacts/metadata.json` lists `contract.simf`, and `src/artifacts/contract.rs` was generated.
- `simplex test --no-simplex --show-output`: 19 run, 19 passed, exit 0.
  - **Acceptance:** key A's signature accepts across locktime 0/5/500000000/u32::MAX, final and nonfinal sequences, versions 1/2/3, and extra outputs or inputs when A signs that exact transaction.
  - **Rejection:** a signature from key 2 (`@SIG2`), an all-zero invalid signature, the same signature under deployment key B, and a missing witness (stage `satisfaction`).
  - **Field commitment:** a signature over the default transaction is rejected when executed with a changed output amount, output script, extra output, extra input, input UTXO amount, locktime, sequence, or version.
  - **Positive control:** an identical transaction is accepted.
- I also added `hex = "0.4"` under `[dev-dependencies]`, which the fixture requires. I removed the scaffold `simf/p2pk.simf` and `tests/p2pk_test.rs` so `contract.simf` is the only program.

**Limitations**
- Tests run in the offline Simplex transaction fixture with real Schnorr signatures over the real digest. I did not run regtest, so on-chain inclusion and consensus validation are not tested.
- The suite does not test changes to the input index or annex. I did not verify whether `sig_all_hash` covers those, so no claim is made about them.
- No mutation testing was done beyond the rejection cases listed above.