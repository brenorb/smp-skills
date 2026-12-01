The contract is built and its 8 offline tests pass. The real contract has no accepting test, because no real SHA-256 collision is known and I could not produce one.

**Project:** `contract/` (created with `simplex init contract`)
- `simf/contract.simf`: the spending program. Its generated artifact is in `src/artifacts/metadata.json` and `src/artifacts/contract.rs`.
- `tests/contract.rs`: my acceptance and rejection tests.
- `tests/common/mod.rs`: the bundled execution fixture, copied unchanged.
- I removed the scaffold `simf/p2pk.simf` and `tests/p2pk_test.rs`, and added `hex = "0.4"` under `[dev-dependencies]`.

**Interface**
- No parameters, no signatures, no transaction constraints.
- `witness::PREIMAGE_1: u256` and `witness::PREIMAGE_2: u256`. Each is a raw 32-byte value, written as a literal of `0x` followed by 64 hex digits.
- Accept exactly when `PREIMAGE_1 != PREIMAGE_2` and `SHA-256(PREIMAGE_1) == SHA-256(PREIMAGE_2)`. The hash is the native `sha_256_ctx_8` init/add_32/finalize over the 32 raw bytes.

**Validation**
- `simplex build` succeeded. `metadata.json` lists `contract.simf` and the binding is generated.
- `simplex test --no-simplex --show-output`: 8 of 8 passed.
  - Real contract rejects: equal values, distinct values with different digests, a pair that shares only the leading digest byte, and a single-bit difference.
  - The in-contract SHA-256 helper matches the reference digest for one probe value and rejects a different value.
  - A test-only mutant that compares only the leading digest byte accepts a pair sharing that byte, rejects equal values, and rejects a pair with different leading bytes. This is the only accepting path that executed.

**Limitations**
- The real contract's accepting path is not executed. Its only passing evidence is the mutant, which I created for the test. A real accepting pair would require a full SHA-256 collision, which is not known.
- Everything ran offline in the execution environment. I did not run regtest or consensus validation.
- The test named `rejects_when_only_one_value_is_a_single_bit_change_of_other` has an awkward name. I left it as is.