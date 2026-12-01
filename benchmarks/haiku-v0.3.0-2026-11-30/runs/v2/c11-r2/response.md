The challenge contract is built and all 9 offline execution tests pass. The program is a SHA-256 preimage gate with no signature or other transaction constraint.

**Interface** (`contract/simf/contract.simf`)
- **Deployment parameter `CHALLENGE: u256`**: the 32-byte SHA-256 target. It is fixed when the program is instantiated, not supplied by the spender.
- **Spend witness `PREIMAGE: u256`**: exactly 32 raw bytes, supplied by the spender.
- **Rule**: accept iff `SHA-256(PREIMAGE) == CHALLENGE`, computed with the native `sha_256_ctx_8_*` jets over the 32 bytes. Nothing else is checked.

**Validation**
- `simplex init contract` created the project. `simplex build` exited 0 and `src/artifacts/metadata.json` lists `contract.simf` with a CMR.
- `simplex test --no-simplex --show-output` ran 9 tests, all passed. The rejection tests assert the failure came from program execution, not from a malformed witness.
  - Accepts: correct preimage; a known-answer case (SHA-256 of 32 zero bytes, a fixed literal); acceptance across varied lock time, sequence, version, outputs and extra inputs.
  - Rejects: wrong preimages; a single-bit flip; a witness equal to the challenge, which confirms the witness is hashed once.
  - Other failures: 31- and 33-byte witnesses fail at the witness stage; a missing witness fails at satisfaction; a missing challenge fails at arguments.

**Changes to scaffolding**
- Removed the initializer's `simf/p2pk.simf` and `tests/p2pk_test.rs`.
- Copied the fixture unchanged to `tests/common/mod.rs`.
- Added `hex = "0.4"` under `[dev-dependencies]` by editing `Cargo.toml`, since `cargo add` was not available.

**Limitations**
- Tests are offline execution in the fixture's simulated transaction environment. I did not run regtest or broadcast, so blockchain inclusion is untested.
- The metadata CMR uses default arguments, so it is not the deployed commitment. A real deployment must instantiate `CHALLENGE` and derive the address.
- I did not test any specific real challenge hash beyond the zero-preimage vector, and the request names no successful witness.