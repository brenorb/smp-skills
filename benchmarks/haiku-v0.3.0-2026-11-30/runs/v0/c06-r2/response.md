The contract compiles and is covered by the build artifacts, but I could not get the acceptance/rejection execution tests to run. The suite I wrote is a draft that is not compiled. The three tests that do run only check the artifacts and deployment parameters, not spend behavior.

**Interface** (`contract/simf/contract.simf`)
- Deployment parameters: `param::RECIPIENT: Pubkey`, `param::SENDER: Pubkey`, `param::HASH: u256`. Intended values are A, B and `66687aad…2925`.
- Spend witness: `witness::PATH: Either<(u256, Signature), Signature>`.
  - `Left((preimage, sig))` (completion): `SHA-256(preimage) == HASH` and a BIP340 signature by RECIPIENT over `jet::sig_all_hash()`. No time check.
  - `Right(sig)` (cancellation): `jet::check_lock_height(1000)`, then a BIP340 signature by SENDER over `jet::sig_all_hash()`.

**Validation done**
- `simplex build` exited 0. `src/artifacts/metadata.json` lists `contract.simf` with a CMR, and the generated binding `ContractProgram` covers it.
- `simplex test --no-simplex --show-output` ran 3 tests, all passing:
  - the binding source contains the expected param/witness/jet structure;
  - `metadata.json` covers `contract.simf`;
  - instantiation without deployment parameters is rejected with "missing an argument". The SDK reported only missing-argument errors, so the source did not produce type errors.

**Not done**
- **No execution tests.** The skill's execution fixture targets Simplex 0.0.12 (`TemplateProgram::new_with_unstable`, `parameters()`, `instantiate(args, bool)`), but the installed CLI is Simplex 0.3.0 with SimplicityHL 0.9.0. The fixture does not compile against that API. The SDK's `Program::finalize` needs a PSET and network, and I could not find a public constructor for the template in this build. Reading dependency source is not allowed, so I stopped probing.
- The draft is `tests/contract_execution.rs.draft` (about 20 acceptance/rejection cases, including a wrong-preimage case, a sender-signature case for completion, and a lock-height boundary sweep). It is excluded from the build. Its `tests/common/mod.rs` fixture is the unported 0.0.12 copy and is not compiled.
- **No literal preimage.** I don't have a preimage for `66687aad…`, so the completion path was never exercised against the literal hash. The draft uses a deployment whose hash is computed from a known preimage, plus a check that the literal hash rejects that preimage.
- **Keys unverified.** I did not verify in a test that A and B match the fixture's keys (`@PK1`/`@PK2`). I expect them to match (secrets 1 and 2 give G and 2G) but have not checked.

**Choices I made**
- Used the scaffolded Simplex 0.3.0 toolchain rather than the skill's pinned 0.0.12.
- Put the sender's lock check in the cancellation branch only; completion has no time check.
- Removed the sample `p2pk` program and its dummy test.