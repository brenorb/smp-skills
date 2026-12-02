All seven predicates are built as separate Simplex programs. The build succeeds, and all 18 tests pass under `simplex test --no-simplex --show-output --no-fail-fast`. Two tests failed on the first runs, and both were errors in my own expected values. I corrected the tests, not the contracts.

**Interface** (project in `contract/`, shared helpers in `simf/lib/`)

| Predicate | File |
|---|---|
| 1. Creation | `simf/contract.simf` |
| 2. Pool A swap/add | `simf/swap_a.simf` |
| 3. Pool B swap/add | `simf/swap_b.simf` |
| 4. Pool A remove | `simf/remove_a.simf` |
| 5. Pool B remove | `simf/remove_b.simf` |
| 6. LP reserve add | `simf/lp_add.simf` |
| 7. LP reserve remove | `simf/lp_remove.simf` |

- **Compile parameters:** `ASSET0`, `ASSET1`, `LP_ASSET`, `PREMINT`, `FEE_NUM`, `FEE_DEN`, `FEE_DIFF`, and the position constants `IN_A`, `IN_B`, `IN_LP`, `IN_USER_LP`, `OUT_A`, `OUT_B`, `OUT_LP`. Each predicate declares only the ones it reads.
- **Witness:** only creation takes one, `INITIAL_LP` (the proposed `m`).
- **Arithmetic:** products are full 128-bit via `jet::multiply_64`. Ordinary `+` and `-` wrap modulo 2^64. Only the swap fee helper rejects a nonzero high limb or an addition carry.
- **Script checks:** self-script checks use `jet::current_script_hash()` against the output's script hash. No sibling checks, signatures or extra guards were added.

**Validation**
- The tests are in `tests/exchange_test.rs`.
- Boundaries covered:
  - Swaps: exact fee threshold, no direction guard, nonzero-high-limb rejection, and the sum-carry edge in the helper.
  - Removals and LP add: floor, floor−1 and ceil cases, with integral and non-integral ratios.
  - Creation: floor sqrt with strict upper bound, zero inputs accepted, products beyond 64 bits, and a `m+1` wrap that rejects.
- Each requirement has a rejection test. Unchecked items (sibling input asset, output1 script on swap A, output0 script on swap B, output2 asset in creation) have acceptance tests.

**Limitations**
- Taproot host construction (two-leaf scripts from CMRs with the fixed internal key, and the script hashes) is not implemented. I did not write a host builder or compute those addresses.
- Tests use synthetic scripts, not real taproot outputs.
- Regtest and fuzz runs were not performed.
- The Rust host helpers (wrapping `u64` products, swap quote with `N=D=1` substitution) were not recreated.
- Creation is `simf/contract.simf` because that was the required entry point. The other six predicates are separate files.