The contract builds and all 8 offline tests pass.

## Report

**Contract:** `contract/simf/contract.simf` (SHA-256 collision challenge, no parameters)

```simplicityhl
fn main() {
    let a: u256 = witness::A;
    let b: u256 = witness::B;
    let digest_a: u256 = sha256_32(a);   // jet SHA-256 over the 32 raw bytes
    let digest_b: u256 = sha256_32(b);
    assert!(jet::eq_256(digest_a, digest_b));
    let same: bool = jet::eq_256(a, b);
    match same { true => panic!(), false => (), };
}
```

**Interface**
- Deployment parameters: none.
- Witnesses: `A: u256` and `B: u256`, each exactly 32 bytes (64 hex digits with `0x`).
- Accepts iff A ≠ B and SHA-256(A) = SHA-256(B). No signature, timelock, output, or fee constraint.
- Default-argument CMR from `simplex build`: `b9c10a3eed58ca67ccbc3f5be99cc09958e9edf0775eeeee5a6c9f4a894b9fcd`.

**Validation**
- `simplex build`: exit 0. `metadata.json` lists `contract.simf`, and bindings were generated.
- `simplex test --no-simplex --show-output`: 8 of 8 passed. The run compiled the generated bindings.
  - Equal witnesses (several values, and across several transaction variants) are rejected at execution.
  - Distinct witnesses with distinct digests are rejected at execution, including swapped order.
  - A missing witness is rejected at satisfaction.
  - A 1-byte or 33-byte witness is rejected at witness parsing.
  - A validation-only mutant with the inequality removed accepts equal witnesses and rejects differing digests. This shows the digest gate really executes. It is not the requested policy.

**Limitations**
- **No acceptance test.** No practical SHA-256 collision is known, so no positive case can be built. The accept path is verified only by reading the source, not by execution.
- `cargo check --offline` was not run, since direct Cargo is excluded in this session. The test build already compiled the generated bindings.
- The offline fixture is an execution harness, not a funded-chain transaction. Its synthetic environment does not test on-chain inclusion.

**Scaffolding changes:** I removed the initializer's sample `simf/p2pk.simf` and dummy `tests/p2pk_test.rs`. I added a `hex = "0.4"` dev-dependency and copied the fixture unchanged to `tests/common/mod.rs`. The tests are in `tests/contract.rs`. Files under `skill/` and `toolbox/` were not modified.