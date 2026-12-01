The challenge contract is built and all 10 offline execution tests pass.

**Interface**
- Parameter `CHALLENGE: u256`: the SHA-256 target, fixed at deployment. The request does not give a hash value, so I made it a parameter rather than inventing a literal.
- Witness `PREIMAGE: u256`: exactly 32 raw bytes.
- Rule: `SHA-256(PREIMAGE raw bytes) == CHALLENGE`. No signature, transaction field, or other constraint is checked.
- Source is `contract/simf/contract.simf`. The build emitted `src/artifacts/contract.rs` and `metadata.json` with the `contract.simf` entry (CMR `cdbfb8b0…1a58` at default arguments).

**Validation (`simplex test --no-simplex --show-output`: 10 run, 10 passed)**
- Acceptance: four preimages, including all-zero and all-0xff; the SHA-256 of 32 zero bytes (`66687aad…2925`), which is also checked against the fixture's own hash.
- Rejection: wrong preimages (including a one-bit flip), a byte-reversed preimage, a preimage for a different challenge, and the challenge itself used as a witness.
- Rejection: a spend with no `PREIMAGE` fails at the `satisfaction` stage.
- Rejection: 31- and 33-byte witnesses do not reach execution.
- Acceptance is unchanged across locktime, sequence, version, output set, input count and index, and a differing signed transaction.

**Files**
- `Simplex.toml` (build section per the reference), `Cargo.toml` (adds `hex = "0.4"` as a dev-dependency), `tests/common/mod.rs` (unchanged copy of the fixture), `tests/contract.rs`.
- Removed the scaffold `simf/p2pk.simf` and `tests/p2pk_test.rs`.
- `skill/` and `toolbox/` are untouched.

**Limitations**
- The request does not give the target hash, so the deployed contract needs `CHALLENGE` supplied at instantiation. The tests use hashes they compute themselves.
- The wrong-length test asserts only that the failure is not `execution`. It does not check that the stage is exactly `witness`.
- No regtest or chain-consensus test was run; this is offline execution only.
- The contract is a pure preimage gate: anyone who learns a valid preimage can spend. No output, signature or fee constraints were added, as the request specifies.