The preimage contract is built in `contract/` and all 11 offline execution tests pass (`simplex test --no-simplex --show-output`, exit 0).

**Interface**
- Program: `contract/simf/contract.simf`. The build produced `contract.simf` in `src/artifacts/metadata.json` with a generated binding.
- Deployment parameter: `TARGET_HASH: u256`, the SHA-256 target. You did not supply a literal, so it is a parameter rather than a hardcoded value.
- Spender witness: `PREIMAGE: u256`, exactly 32 raw bytes.
- Rule: accept iff `SHA-256(PREIMAGE) == TARGET_HASH`, computed with `jet::sha_256_ctx_8_*` over the 32 bytes. No signature or transaction constraint is imposed.

**Validation**
- Accepts: the matching preimage, a known-answer check (SHA-256 of 32 zero bytes), and the matching preimage under varied transaction fields (locktime, sequence, version, extra input, mutated output).
- Rejects: wrong preimage, wrong target, a single-bit flip, hashing the target as the witness, 31- and 33-byte witnesses (`witness-parsing`), missing witness (`satisfaction`), and missing target (`arguments`).

**Changes and limitations**
- I removed the sample `p2pk.simf` and dummy test. I added `hex = "0.4"` as a dev-dependency and copied the fixture to `tests/common/mod.rs`, unmodified.
- I did not run `cargo check --offline`, because direct Cargo was not permitted. The test run compiled the generated bindings anyway.
- There is no known preimage for a real target, so the tests use `X = [0x5a; 32]` and derive its hash in-test. The contract's behavior on a real deployment target is therefore not exercised.
- Execution tests only. Nothing was broadcast or checked for on-chain inclusion.