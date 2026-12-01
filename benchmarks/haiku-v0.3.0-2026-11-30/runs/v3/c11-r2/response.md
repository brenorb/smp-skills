The contract is built and all 10 offline execution tests pass.

**Project:** `contract/` (created with `simplex init contract`). The spending program is `contract/simf/contract.simf`.

**Interface**
- Deployment parameter `param::TARGET_HASH: u256`. The request gives no hash literal, so I treated "the value" as a deployment parameter. Supply `H(preimage)` when instantiating.
- Spend-time witness `witness::PREIMAGE: u256`, which is exactly 32 bytes.
- Logic: `assert!(jet::eq_256(sha256_32(PREIMAGE), TARGET_HASH))`, where `sha256_32` is built from `sha_256_ctx_8_init`, `add_32` and `finalize`.
- No signature, output, locktime, sequence or fee constraint is added.

**Validation**
- `simplex build` succeeded, and `src/artifacts/metadata.json` lists `contract.simf` with its CMR. The binding is `artifacts::contract::ContractProgram`.
- `simplex test --no-simplex --show-output` ran 10 tests, and all passed (exit 0). I used the bundled fixture unchanged, copied to `tests/common/mod.rs`, with `hex = "0.4"` added as a dev-dependency.
  - Acceptance: the matching preimage is accepted, including under varied locktime, sequence, version, output sets and extra inputs. A second preimage and target also passes.
  - Rejection, each at the execution stage: a one-bit-flipped preimage, an all-zero witness, the target itself as witness, a preimage of a different target, and a wrong preimage under two transaction shapes.
  - Rejection at the witness stage: 31-byte and 33-byte witnesses.
  - Rejection at the satisfaction stage: a missing witness.
- Scaffolding: I removed the initializer's `simf/p2pk.simf` and `tests/p2pk_test.rs`. The `contract/simf/contract.simf` file is the only spending program.

**Limitations**
- No challenge hash was specified, so `TARGET_HASH` is a parameter only. The tests use a chosen preimage (bytes `0x00`..`0x1f`) and derive its hash with the host crate.
- Tests run only in the offline execution environment. I did not run regtest fund-and-spend tests or check chain inclusion.
- Since the program imposes no transaction constraint, anyone who learns the preimage can spend the output. That is inherent to the requested design, not a defect in the implementation.