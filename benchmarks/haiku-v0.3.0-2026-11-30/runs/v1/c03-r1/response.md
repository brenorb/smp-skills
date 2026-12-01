The 2-of-3 account is built, compiles, and passes all 10 offline execution tests: 3 acceptance cases and 7 rejection cases, with every test run and passing.

**Project:** `contract/` (created with `simplex init contract`)
- `simf/contract.simf`: the spending program.
- `tests/contract.rs`: the acceptance/rejection tests.
- `tests/common/mod.rs`: the reusable execution fixture, copied unchanged from the skill.
- `Cargo.toml`: added `hex = "0.4"` under `[dev-dependencies]`, as the fixture requires.
- I removed the initializer's sample `p2pk.simf`, its test, and its generated binding so the project contains only this contract.

**Interface**
- No deployment parameters. Keys A, B and C are literals in the source, in that order.
- One witness per slot: `SIG_A`, `SIG_B`, `SIG_C`, each of type `Option<Signature>`.
- Each present signature is checked with `jet::bip_0340_verify((key, jet::sig_all_hash()), sig)`. An invalid present signature fails the spend immediately.
- The program counts present signatures and asserts the count equals exactly 2.

**Validation**
- `simplex build` succeeds, and `metadata.json` lists `contract.simf` with CMR `cc8f8c96…2e17b`.
- `simplex test --no-simplex --show-output` runs 10 tests, all passing.
- Acceptance covers the three valid two-signature pairs: AB, AC and BC.
- Rejection covers:
  - zero signatures, and one signature in each slot;
  - three valid signatures;
  - two valid signatures plus an invalid third, in each slot position;
  - an invalid signature with fewer than two valid ones;
  - a signature placed under the wrong slot's key, including swapped A/B;
  - a valid pair after the output was altered post-signing.
- An exhaustive test covers all 8 presence subsets with valid signatures and checks acceptance exactly when two are present.
- A metadata test confirms that version, lock time and an extra input do not change acceptance.
- The rejection tests assert the failure stage is `execution`, so they show the spend was rejected by the program rather than by a malformed fixture.

**Limitations**
- The fixture does not expose its public keys, so the test key mapping is inferred. Fixture keys 1, 2 and 3 are the secrets 1, 2 and 3, which correspond to A, B and C. The positive tests only pass if that mapping is right, so they check it indirectly. I did not compare the keys directly.
- I did not run `cargo check --offline` directly, because the session restricts me to the Simplex CLI. The generated bindings were compiled as part of `simplex test`.
- The tests are offline execution tests in the fixture's synthetic Elements environment. They do not cover regtest or chain inclusion.
- The program constrains only signatures. It sets no output, amount, destination, or fee rules, so two signers can move the funds anywhere, as the request specified.