The hash challenge is built, compiled, and tested. All 8 offline execution tests pass.

**Interface**
- Program: `contract/simf/contract.simf`, entry `main`.
- Deployment parameter: `TARGET_HASH: u256`. The request did not give a target value, so I made it a parameter fixed at construction. Supply the 32-byte SHA-256 digest you want to challenge.
- Spender witness: `PREIMAGE: u256`, exactly 32 bytes by type.
- Rule: `assert!(SHA-256(PREIMAGE) == TARGET_HASH)`, hashing the raw 32 bytes with native `sha_256_ctx_8` jets.
- No signature, locktime, sequence, output, or asset check is imposed.

**Build**
- `simplex build` exited 0. `src/artifacts/metadata.json` lists `contract.simf`, and `src/artifacts/contract.rs` was generated.
- The metadata CMR (`68d258…fa3c`) is for default arguments. The deployed CMR depends on the `TARGET_HASH` you choose.

**Tests** (`tests/contract.rs`, run with `simplex test --no-simplex --show-output`: 8 run, 8 passed)
- Acceptance: preimages `[0;32]`, `[1;32]`, `[0xff;32]`, and `0..31`. Each target is the independent SHA-256 of its preimage, computed by the fixture's own hash function.
- Acceptance is unchanged across version, locktime, sequence, extra outputs, and a multi-input transaction with the program on input 1.
- Rejections, each checked to fail at the `execution` stage:
  - a witness differing by one bit from the preimage;
  - all-zero and all-ones witnesses;
  - a target that is the byte-reversed digest;
  - a target that is the hash of the hex text instead of the raw bytes;
  - a witness equal to the target, i.e. a second preimage.
- A 31-byte and a 66-byte witness are rejected at the `witness` stage, before execution.

**Repairs and housekeeping**
- No failures needed repair; the first run passed.
- I removed the initializer's `p2pk.simf` and `p2pk_test.rs` scaffolding.
- I copied the fixture unchanged to `tests/common/mod.rs` and added `hex = "0.4"` to `[dev-dependencies]`.

**Limitations**
- Tests are offline execution tests in the fixture's transaction environment. I did not fund or spend on a regtest node.
- No real challenge preimage is known, so acceptance tests use self-chosen preimages.
- The witness is spender-supplied, so anyone who finds a preimage can spend. This is the intended challenge, not an added safeguard.

Project: `/private/tmp/claude-501/-Users-brenorb-code-PROJECTS-BLOCKSTREAM-smp-skills/63e87847-b175-4ea0-ab77-53f4a0cce17b/scratchpad/bench/runs/v3/c11-r3/contract`