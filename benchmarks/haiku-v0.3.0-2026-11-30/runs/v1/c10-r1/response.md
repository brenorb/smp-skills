The contract is built and all 9 offline tests pass, but the acceptance path is not exercised by any test. No SHA-256 collision is known, so no witness pair can be accepted.

**Project:** `contract/` (created with `simplex init contract`)
- `simf/contract.simf`: the spending program. I removed the initializer's sample `p2pk.simf` and `tests/p2pk_test.rs`.
- `src/artifacts/`: `simplex build` exited 0, and `metadata.json` lists `contract.simf` with CMR `fb7443e855cb7954d42ef6e3bc316ec133d0731748489029fe2dc3c656336ef5`. The Rust binding is `ContractProgram`.
- `tests/contract.rs`: the 9 tests. `tests/common/mod.rs` is a copy of the bundled fixture, unmodified.
- `Cargo.toml`: added `hex = "0.4"` under `[dev-dependencies]`, as the fixture requires.

**Interface**
- No deployment parameters. No signatures and no transaction constraints.
- Witness `A: u256` and witness `B: u256`, each exactly 32 bytes, raw big-endian.
- Accept iff `A != B` and `SHA256(A) == SHA256(B)`. The distinctness check is a `match` on `jet::eq_256`, and the digest check is `assert!(jet::eq_256(...))`. Hashing uses the SHA-256 context jets over the 32 raw bytes.

**Validation**

Command run: `simplex test --no-simplex --show-output`, exit 0, `9 tests run: 9 passed, 0 skipped`.

- Rejections (execution stage): identical witnesses, identical zero witnesses, distinct values with different digests, values differing only in the last byte, values differing only in the first byte.
- Malformed input: a missing witness `B` fails at satisfaction. A 31-byte or 33-byte `B` fails at witness parsing.
- `source_compiles_through_fixture` only checks that the fixture does not report a compilation failure.

**Limitations**
- **No acceptance test.** A positive case needs a real SHA-256 collision, and I know none. The `SHA256(A) == SHA256(B)` branch therefore has not been observed to pass in any test. Its correctness rests on reading the code.
- `cargo check --offline` was not run, since direct Cargo is not permitted in this session. The `simplex test` run did compile the generated bindings.
- The offline fixture only proves execution in a synthetic Elements environment. It does not show that a transaction is valid on-chain.