The vault is built, compiled, and tested. All 20 offline execution tests pass.

**Project:** `contract/` (created with `simplex init contract`). The program is `contract/simf/contract.simf`, and `simplex build` emitted it into `src/artifacts/metadata.json` with its Rust binding. I removed the scaffold `p2pk.simf` and its dummy test.

**Interface**
- Deployment parameters (fixed at instantiation):
  - `ORACLE: Pubkey` (oracle A)
  - `OWNER: Pubkey` (owner B)
- Spend witnesses:
  - `REPORT_HEIGHT: u32`
  - `REPORT_PRICE: u32`
  - `ORACLE_SIG: Signature`
  - `OWNER_SIG: Signature`

**Checks, in order**
1. `REPORT_HEIGHT >= 1000`
2. `jet::check_lock_height(REPORT_HEIGHT)`: effective transaction lock height ≥ report height. Equality is allowed.
3. `REPORT_PRICE >= 100000`
4. Oracle: BIP340 verify of `ORACLE_SIG` over `SHA256(BE32(height) || BE32(price))`, built with the SHA-256 ctx jets as two 4-byte adds, so the preimage is exactly 8 bytes.
5. Owner: BIP340 verify of `OWNER_SIG` over `jet::sig_all_hash()`.

**Validation**
- `simplex build` succeeded and the metadata covers `contract.simf`.
- `simplex test --no-simplex --show-output`: 20 run, 20 passed.
  - 3 acceptance cases: report height at the minimum with lock equal to it; a higher report and lock; a lock far above the report.
  - 16 rejection cases, each asserted to fail at the execution stage:
    - height 999
    - price 99999
    - lock below report height, zero locktime, time-based locktime (≥ 500000000), and a final sequence
    - oracle signature from another key, for another price, for another height, over a little-endian preimage, invalid, or supplied in the owner slot
    - oracle parameter mismatch (`ORACLE` set to C)
    - invalid owner signature, owner signature from the oracle key, and owner signature over an altered transaction
  - A key-binding test confirms A, B and C are the x-only keys of secrets 1, 2 and 3, which the test fixture uses.
- Oracle signatures are produced in the test file, because the fixture only signs the transaction sighash. The owner signature comes from the fixture.

**Limitations and disclosures**
- `cargo check --offline` was not run, since only the `simplex` CLI was permitted. `simplex test` compiled the generated bindings and the tests, so they do compile.
- Tests run in the offline execution fixture only. Nothing was broadcast or checked on regtest or against chain inclusion.
- The contract has no output, amount, or asset constraints, because none were requested. Any transaction that carries a valid oracle report and owner signature can spend the UTXO, and the owner key is the only gate on destination.
- The only height/time conditions are lower bounds on effective transaction values. There is no expiry, and the report is not bound to the chain tip. A report at height 1000 with a later lock can be reused indefinitely, since freshness is not enforced.
- `Cargo.toml` gained `[dev-dependencies] hex = "0.4"`, which the fixture requires. The test fixture was copied unchanged to `tests/common/mod.rs`.