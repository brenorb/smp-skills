I built all seven predicates, and all 14 execution tests pass with `simplex test --no-simplex --show-output --no-fail-fast`. The first run failed on one test case with a wrong expectation (my mistake, not a contract bug). I fixed the case and reran.

I did not build the host layer: no CMR-leaf/TapBranch/tweaked-key script construction, and no host helpers for the creation sqrt, add/remove floors, or swap output. You'd need that to deploy.

## Layout
`simplex build` succeeds and `metadata.json` lists seven CMRs. Each predicate is a separate self-contained file in `contract/simf/`, with no runtime selector:

| Predicate | File |
|---|---|
| 1. Creation | `contract.simf` (the entry point you named) |
| 2. Pool A swap/add | `pool_a_swap.simf` |
| 3. Pool B swap/add | `pool_b_swap.simf` |
| 4. Pool A remove | `pool_a_remove.simf` |
| 5. Pool B remove | `pool_b_remove.simf` |
| 6. LP reserve add | `lp_add.simf` |
| 7. LP reserve remove | `lp_remove.simf` |

## Interface
- **Premint:** `L = 2,000,000,000,000,000` is a literal in the creation, removal and LP-add predicates.
- **Parameters** (each file declares only what it reads):
  - `ASSET0`, `ASSET1`, `LP_ASSET` (u256).
  - `FEE_N`, `FEE_D`, `FEE_F` (u64) in both swaps. `F` is independent of `D-N` and is not checked.
  - Position constants (u32): `IN_A`, `IN_B`, `IN_LP`, `IN_USER_LP`, `OUT_A`, `OUT_B`, `OUT_LP`, and `ISSUANCE_INPUT` for creation.
- **Witness:** creation takes `M: u64`. The other six have none.
- **Arithmetic:** u64 `+` and `-` wrap. Products and comparisons use the full 128 bits. Only the swap fee helper rejects overflow, on a nonzero high limb of `t1`, `t2` or `t3` and on carry in `t1+t2`.
- **Not checked:** I added no signatures, sibling-script checks, input-index checks, payout checks, or fee, count or issuance-identity checks.

## Tests
`tests/contract.rs` has 14 cases built on the bundled fixture. They cover:
- **Boundaries:** exact floor, and floor-1 only when the ratio is integral. Ceil is rejected at non-integral ratios.
- **Swap A and B:** the 909/910 boundary, no direction guard, and overflow rejections.
- **Removals and LP add:** the strict `n<r`, the strict deposit upper bound, and `l' < l`.
- **LP remove:** strict `l < l'`, `b <= u`, and the LP-asset checks.
- **Wrapping and asset checks:** creation wrap at `m = u64::MAX`, full-128 products, and wrong asset, wrong script and missing input rejections.
- **Unconstrained fields:** other fields (such as the swap's non-self output script, extra outputs and sibling assets) are shown to be accepted.

## Limitations
- Only the execution-environment fixture was run. There was no regtest and no node consensus validation.
- The swap overflow-rejection test cases were not each individually verified to fail at the intended step. They were only observed to reject.
- The project assumes sibling inputs and outputs exist at the configured positions, because it reads them with `unwrap`. A missing one rejects.
- `unused variable m` is the only compiler warning, in the test helper `create`.