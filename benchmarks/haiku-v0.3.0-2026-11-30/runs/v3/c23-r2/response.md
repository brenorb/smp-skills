All 37 execution tests pass (`simplex test --no-simplex --show-output`, exit 0). The seven predicates compile, but the host side is not built, so this covers the predicate policy only.

**Project:** `contract/` (created with `simplex init contract`)

- `simf/contract.simf`: creation predicate. The other six predicates are in `simf/swap_a.simf`, `swap_b.simf`, `remove_a.simf`, `remove_b.simf`, `lp_add.simf` and `lp_remove.simf`. I split them because each source file has one `fn main`, and the fixture compiles one source at a time, so the predicates can't share helper modules.
- `tests/common/mod.rs`: the bundled fixture, copied unchanged. The copy action reported success without creating the file, so I wrote the same content by hand.
- `tests/contract.rs`: 37 tests.
- `Cargo.toml`: added `hex = "0.4"` as a dev-dependency, which the fixture needs.
- Removed the scaffold `simf/p2pk.simf` and `tests/p2pk_test.rs`.

**Interface (compile parameters are `param::`, spender data is `witness::`):**

| Predicate | Parameters | Witness | Covenant |
|---|---|---|---|
| Creation | ASSET0, ASSET1, PREMINT, ISSUE_IN, OUT_A, OUT_B, OUT_LP | M: u64 | none |
| Swap/add A | ASSET0, ASSET1, FEE_N, FEE_D, FEE_F, IN_B, OUT_A, OUT_B | none | output OUT_A script = current |
| Swap/add B | ASSET0, ASSET1, FEE_N, FEE_D, FEE_F, IN_A, OUT_A, OUT_B | none | output OUT_B script = current |
| Remove A | ASSET0, ASSET1, LP_ASSET, PREMINT, IN_B, IN_LP, IN_USER_LP, OUT_A, OUT_B, OUT_LP | none | output OUT_A script = current |
| Remove B | as Remove A, with IN_A instead of IN_B | none | output OUT_B script = current |
| LP add | LP_ASSET, PREMINT, IN_A, IN_B, OUT_A, OUT_B, OUT_LP | none | output OUT_LP asset and script |
| LP remove | LP_ASSET, IN_USER_LP, OUT_LP | none | output OUT_LP asset and script |

The arithmetic follows the spec: full 128-bit products via `multiply_64`, wrapping u64 `+`/`-` via `add_64`/`subtract_64`, strict and inclusive bounds as written, and the checked fee helper that rejects nonzero high limbs and addition carry. No sibling, LP-provenance, output-count, signature, or fee checks were added.

**Validation:** `simplex build` succeeded and `src/artifacts/metadata.json` lists all seven entrypoints. The tests are acceptance and rejection cases at the boundaries of each inequality, plus wrong asset, wrong script, non-strict reserve, the fee-product overflow case, and a missing issuance. Rejections are checked to fail at execution. One test expectation was my own arithmetic error (I placed a value on the inclusive upper bound and expected rejection). I corrected the test, not the contract.

**Limitations and gaps:**

- **Host construction not implemented.** I did not build the Taproot host scripts (CMR leaves with 0xBE, TapBranch hashing, the fixed internal key, `0x5120 || tweaked_x`). The tests use arbitrary script bytes and rely on script equality. I also did not implement the host builders (issuance-derived LP asset ID, wrapping creation square root, swap and removal helpers, fee output).
- **Test scope.** Tests use illustrative values: asset IDs 0x01/0x02/0x03, N=3, D=1000, F=997, L=2·10^15. There are no u64-wraparound tests, no confidential-value rejection tests, and only one fee-overflow case. Nothing was run on regtest.
- **Not verified:** whether the compiled metadata CMRs match any deployed commitment. The metadata uses default arguments, so these CMRs are not deployment commitments.