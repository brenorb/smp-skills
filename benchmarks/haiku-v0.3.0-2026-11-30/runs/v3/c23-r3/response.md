All seven predicates are implemented, compile, and pass 50 offline execution tests. The host-side script construction is not implemented.

**Layout** (`contract/`)
- `simf/contract.simf`: creation predicate. The request names one file, but SimplicityHL allows one `main` per file and the seven predicates need separate CMRs, so the other six are sibling entrypoints: `swap_a.simf`, `swap_b.simf`, `remove_a.simf`, `remove_b.simf`, `lp_add.simf`, `lp_remove.simf`.
- `simplex build` exits 0, and `src/artifacts/` has a binding for each of the seven.
- `tests/contract.rs` holds the tests. `tests/common/mod.rs` is the unchanged fixture, and I added `hex = "0.4"` to `[dev-dependencies]`.
- I removed the scaffold's `p2pk` sample files.

**Interface** (deployment params; the spender supplies only the creation witness)
- Shared: `ASSET0`, `ASSET1`, `LP_ASSET`, `PREMINT` (u64), `IN_A`, `IN_B`, `IN_LP`, `IN_USER_LP`, `OUT_A`, `OUT_B`, `OUT_LP` (u32).
- Swaps: `FEE_N`, `FEE_D`, `FEE_F` (u64).
- Creation: `IN_ISSUE` plus the output positions. Witness `M: u64`.

**Validation: 50 tests, all passed** (`simplex test --no-simplex --show-output`, 50 passed, 0 failed)
- Each predicate has accepting cases at exact boundaries and rejecting cases one step outside them. Rejections must come from program execution, which the fixture enforces.
- The 128-bit checks use `d0=d1=2^32`, which only passes if the product is full width.
- The checked fee helper is tested for a high-limb overflow and for an addition carry.
- Ownership and script checks are tested in both directions, including the places the spec leaves unchecked (for example, swap B's output0 script).

**Interpretation choices**
- Explicit reads reject confidential values (`unwrap_right`). This is not tested.
- LP remove requires input3's asset to equal `LP_ASSET`, reading "explicit LP asset" as an equality check.
- Pool remove and pool swap both check both output asset IDs, mirroring A to B.
- Constructor-only params such as `F` are not cross-checked against `D-N`, as specified.

**Limitations**
- **Not built:** the host side. This covers the Taproot leaves and TapBranch hashing with the fixed internal key, LP asset derivation, the transaction builders, and the wrapping and big-integer host helpers. Only the predicates were built.
- **Shared code is duplicated:** each entrypoint carries its own copy of the 128-bit helpers because I did not use an imported module.
- **Offline only:** tests use the fixture's execution environment. Nothing was run on regtest, so chain inclusion and consensus are not exercised.
- **Untested wrap paths:** the mod-2^64 wrap in the LP-add delta and the wrap in the remove helpers are untested. The tests cover only the non-wrapping paths.
- **Unchecked spec items:** the no-issuance condition, the fee-policy output, and the other host-only rules are not enforced by these predicates, as specified.