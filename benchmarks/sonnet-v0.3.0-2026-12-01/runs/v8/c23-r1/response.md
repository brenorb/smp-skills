I built all seven predicates as separate programs. They compile, and 23 of 23 tests pass under `simplex test --no-simplex`. I did not run `--fuzz`.

**Layout** (in `contract/simf/`)

| Predicate | File | Witness |
|---|---|---|
| 1. Creation | `contract.simf` | `M: u64` |
| 2. Pool A swap/add | `pool_a_swap.simf` | none |
| 3. Pool B swap/add | `pool_b_swap.simf` | none |
| 4. Pool A remove | `pool_a_remove.simf` | none |
| 5. Pool B remove | `pool_b_remove.simf` | none |
| 6. LP reserve add | `lp_add.simf` | none |
| 7. LP reserve remove | `lp_remove.simf` | none |

- **Shared helpers:** `lib/math.simf` has the wrapping u64 `+`/`-`, the full 128-bit product, the inclusive-bound check and the fee helper. `lib/tx.simf` has the asset, script and issuance reads.
- **No selector:** there is no runtime operation selector and no sibling-authentication check.
- **Compile parameters:**
  - Asset IDs: `ASSET0`, `ASSET1`, `LP_ASSET`.
  - Premint: `PREMINT`, which should be `L = 2,000,000,000,000,000` in a real deployment.
  - Swap fee values: `N`, `D` and a separate `F`.
  - Positions: `IN_A`, `IN_B`, `IN_LP`, `IN_USER_LP`, `OUT_A`, `OUT_B`, `OUT_LP`, each used only where that predicate reads it.
- **Creation positions:** creation reads input 0 and outputs 0/1/2 as literals, as the request states.
- **Entry point:** I used `contract.simf` for creation, since the request names that file but there is no selector to put in it.

**Tests** (`tests/pool.rs`, `tests/helpers.rs`)
- **Boundaries:** each predicate is tested at its exact boundaries.
  - Swaps: the fee threshold at 909 versus 910.
  - Removals and LP add: both inclusive bounds, floor-1 when the ratio is integral, and rejection of ceil at a non-integral ratio.
  - LP add: the strict deposit bound.
  - Creation: the strict upper bound, a non-perfect square, and a product that needs more than 64 bits.
- **Overflow:** swaps reject a nonzero high limb and an addition carry. A creation with `m = u64::MAX` is rejected because `m+1` wraps to 0.
- **Missing checks:** tests accept transactions that break checks the request leaves out. Examples are the other output's script, sibling asset IDs, the user's LP input amount in removals, the depositor LP output, and a nonzero `F` that differs from `D-N`.
- **Both reserves zero:** the LP add rejects.
- **Helpers:** every `pub fn` in `simf/lib/` has a direct test.

**Not done**
- **Taproot host scripts:** I did not build the two-leaf and single-leaf scripts (CMR leaves, TapBranch hashing, the fixed internal key). Each predicate only compares output scripts against `current_script_hash`.
- **Host behavior:** the host builders (creation sqrt, add/remove helpers, swap math, the `N=D=1` substitution) are not recreated.
- **Fuzz tests:** none written or run.
- **Regtest:** unavailable, so nothing ran on a node.
- **Consensus context:** execution was only checked in the fixture's simulated transactions, not in a full consensus context.