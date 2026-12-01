The escrow contract is written, compiled, and passes 34 execution tests, but it is not a live escrow. The sample keys A, B and C are the public keys of secrets 1, 2 and 3, so anyone can spend a deployment with those parameters. Do not fund it.

**Interface** (`contract/simf/contract.simf`)
- Deployment parameters: `SENDER` (A), `RECIPIENT` (B), `ESCROW` (C), all `Pubkey`.
- Spend witness `PATH: Either<(Option<Signature>, Option<Signature>, Option<Signature>), Signature>`:
  - `Left((sig_a, sig_b, sig_c))` is cooperation. Each present signature must verify against its slot's key, in A, B, C order. Exactly two slots must be present. There is no time restriction.
  - `Right(sig)` is recovery. The sender signature must verify, and the aggregate relative distance must be at least 1000.
- The escrow key appears only in the cooperation branch, so it has no unilateral path.

**Recovery check.** I used `jet::broken_do_not_use_check_lock_distance(1000)`, the aggregate jet. The request asked for aggregate behaviour, so the name is a warning about its use, not a defect. It takes the maximum over all inputs, returns zero for version below 2, and ignores time-based and disabled sequences. No current-input age check is applied.

**Validation**
- `simplex build` exited 0 and `metadata.json` lists `contract.simf`.
- `simplex test --no-simplex --show-output --no-fail-fast`: 34 tests ran and all passed. My first run had one failing test because I wrongly assumed the literal keys had no available signers. I fixed the test, not the contract.
- Acceptance: each two-signature pair in cooperation under the fixture template; cooperation with a final sequence and version 1; recovery at distance 1000 and 1001; distance satisfied by another input; current input below the threshold but another input above it; literal A/B deployment acceptance for cooperation and recovery.
- Rejection: zero, one, or three valid signatures; an invalid present signature, including alongside two valid ones; signatures in the wrong slot; the escrow key alone; altered transaction after signing; recovery at distance 999, 0, time-based or disabled sequence, or version 1; recovery by the recipient, the escrow key, or an invalid signature; the literal deployment with missing, single, or invalid signatures.

**Files:** `Simplex.toml` (build section set to `./simf`), `Cargo.toml` (added `hex` dev-dependency), `tests/contract.rs`, `tests/common/mod.rs` (copy of the bundled fixture). I removed the scaffold `simf/p2pk.simf` and `tests/p2pk_test.rs`.

**Limitations**
- I did not run `cargo check --offline`, because direct Cargo was not permitted. The test build compiled the generated bindings.
- No regtest or chain inclusion was tested. The tests check execution against transaction fields only.
- Only one and two-input transactions were tested. The aggregate check across more inputs is untested.
- The contract places no output, amount, or fee constraints, as the shared conventions require.