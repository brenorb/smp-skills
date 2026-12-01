The vault is built and all 19 offline execution tests pass, including the two acceptance cases.

**Project:** `contract/` (created with `simplex init contract`). The spending program is `contract/simf/contract.simf`. Tests are in `contract/tests/contract.rs`. I removed the initializer's `p2pk` sample and dummy test.

**Interface**
- Deployment parameters (`param::`): `ORACLE: Pubkey` (A) and `OWNER: Pubkey` (B), supplied as the literals at instantiation.
- Spender witnesses: `REPORT_HEIGHT: u32`, `REPORT_PRICE: u32`, `ORACLE_SIG: Signature`, `OWNER_SIG: Signature`.
- Checks, in order:
  - `1000 <= REPORT_HEIGHT`
  - `REPORT_HEIGHT <= jet::tx_lock_height()`, the effective transaction lock height
  - `100000 <= REPORT_PRICE`
  - BIP340 verify of `ORACLE_SIG` over `H(BE32(height) || BE32(price))`, built with the SHA-256 context jets as exactly eight bytes
  - BIP340 verify of `OWNER_SIG` over `jet::sig_all_hash()`

**Validation**
- `simplex build` succeeds, and `metadata.json` covers `contract.simf`.
- `simplex test --no-simplex --show-output` runs 19 tests, all passing.
  - Acceptance: minimum boundaries (1000 / 100000 / lock 1000), and a lock above the report height with a higher price.
  - Rejection, each required to fail at execution: height 999, price 99999, lock below report height, final sequence with high locktime, time-based locktime, oracle signature over another price, another height, little-endian preimage, nine-byte preimage, owner key used as oracle, invalid oracle signature, stranger owner signature, owner signing the oracle digest, invalid owner signature, owner signature after an output change.
- I did not run `cargo check --offline` separately. `simplex test` compiles the crate and the generated bindings.

**Deviations and limitations**
- **Version mismatch:** the skill describes Simplex 0.0.12, but the installed CLI is 0.3.0. I kept `smplx-std = "0.3.0"`. Pinning `=0.0.12` forces downloads that the offline session cannot fetch.
- **Harness:** the skill's fixture targets the 0.0.12 API and cannot sign a custom oracle digest. I wrote a harness in `tests/contract.rs` modeled on it, using the 0.3.0 SimplicityHL API (`CompiledProgram`, `TemplateProgramWitness`). I did not edit `skill/` or `toolbox/`.
- **Test keys:** the tests use the public scalars 1, 2 and 3 (which produce A, B and C) as test-only signers. They are not live keys.
- **Execution only:** the tests check program execution in a constructed transaction environment. They do not prove node inclusion or block-height behavior.
- **No expiry:** the contract has no upper deadline. The owner signature remains valid for any later transaction.
- **Oracle attestation not bound:** the oracle signature is not bound to this vault, UTXO or outputs. Any valid report can be reused in any transaction where the owner signs.
- **No output or fee policy:** per the request, the program does not restrict outputs, amounts or fees.