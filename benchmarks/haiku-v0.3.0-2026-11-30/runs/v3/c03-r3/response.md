The 2-of-3 contract is built and all 16 offline tests pass. The positive path for keys B and C was only run with substitute keys, not the real literals (details below).

**Interface**
- Program: `contract/simf/contract.simf`, compiled to `contract` in `src/artifacts/metadata.json`.
- Keys are fixed literals in `main`, not parameters: A `79be667e…1798`, B `c6047f94…9ee5`, C `f9308a01…36f9`.
- Witnesses: `SIG_A`, `SIG_B`, `SIG_C`, each `Option<Signature>`.
- Each present signature is checked with `jet::bip_0340_verify((key, jet::sig_all_hash()), sig)` against its own key. The count of present, valid signatures must equal exactly 2. Any invalid present signature rejects.

**Validation** (`simplex test --no-simplex --show-output`: 16 passed, 0 failed)
- Acceptance: A+B, A+C and B+C each accept, plus a case where the executed transaction has different outputs or locktime from the default but was signed as-is.
- Rejection: zero signatures, one signature in each slot, three valid signatures, two valid plus an invalid third in each position, two present with one invalid, signatures in the wrong slot, a signature over a different message, and changes to outputs, locktime, sequence, version or input count after signing.
- Exhaustive: all 27 combinations of absent / valid / invalid per slot, with the expected result checked for each.
- Rejections are checked to fail at the `execution` stage, so they come from the program and not from a witness or fixture error.
- Real literals: tests on the unmodified source confirm that key 1 is rejected in the B and C slots and that 0, 1 or 3 signatures reject. A ↔ `pubkey(1)` is checked.

**Limitations**
- The fixture can only sign with its own test keys 1–8. Key A is the generator point (test secret 1), so it matches the real literal. B and C have no matching test secret, so their positive-path tests replace the literals with test keys 2 and 3 in a test-only copy of the source. The logic is identical, but the real B and C literals have no successful execution test.
- No regtest or chain-level test was run, so this covers only the execution-environment checks.
- The request has no time limit, output or asset checks, or fee rules, and none were added.

**Project changes**
- Removed the scaffolding sample `simf/p2pk.simf`, its `src/artifacts/p2pk.rs` binding and `tests/p2pk_test.rs`.
- `Simplex.toml`: uncommented the `[build]` section and set the `[test]` mnemonic and balance.
- `Cargo.toml`: added `hex = "0.4"` under `[dev-dependencies]`, as the fixture requires.
- `tests/common/mod.rs` is the skill's fixture, copied unchanged.