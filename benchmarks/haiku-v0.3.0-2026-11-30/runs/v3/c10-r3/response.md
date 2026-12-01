The contract is built and all 11 offline tests pass. The real policy has no acceptance test, because no accepting witness pair is known. A valid pair would be a SHA-256 collision.

**Project:** `contract/` (created with `simplex init contract`)
- `simf/contract.simf` is the spending program. `simplex build` succeeded, and `src/artifacts/metadata.json` lists `contract.simf` with generated bindings in `src/artifacts/contract.rs`.
- `tests/common/mod.rs` is the unchanged fixture from the skill. `tests/contract.rs` holds my tests.
- I removed the sample `p2pk.simf` and its `todo!()` test. I added `hex = "0.4"` under `[dev-dependencies]` by editing `Cargo.toml` directly, because the `cargo` CLI is not permitted.

**Interface**
- No deployment parameters.
- Witness `FIRST: u256` and witness `SECOND: u256`. Each is exactly 32 bytes, given as `0x` plus 64 hex digits.
- Accepts only if `FIRST != SECOND` and `SHA256(FIRST) == SHA256(SECOND)`. Both hashes are SHA-256 over the raw 32 bytes, via `sha_256_ctx_8_add_32`.
- No signature, transaction, locktime, output or asset constraint is imposed.

**Validation (`simplex test --no-simplex --show-output`: 11 passed, 0 failed)**
- Rejections of the real program: identical values, distinct values with different hashes (both orders), single-bit differences, and the same pairs under different transaction fields (locktime, sequence, version, outputs, multiple inputs). Each rejection is checked to come from program execution.
- Input errors: a missing witness fails at `satisfaction`, a 31-byte witness and an unknown witness name fail at `witness`.
- Harness check: the fixture's SHA-256 matches the known digest of 32 zero bytes.
- Positive-path wiring (a variant, not the requested policy): I replaced only the final hash-equality line with equality to a fixed digest of `FIRST`. The variant accepts a distinct value with the matching digest, rejects a mismatched digest, and rejects identical values even when the digest matches. This shows the SHA-256 gadget and the distinctness check work on accepting inputs.

**Limitations**
- The real contract's acceptance path is untested. Finding a valid pair would require a SHA-256 collision, which is not known.
- Execution tests run in the offline Simplex transaction environment only. I did not run a regtest or check blockchain consensus.