All seven predicates are written, `simplex build` is clean, and all 19 tests pass with `simplex test --no-simplex`. I didn't run `--fuzz`. I also didn't build the Taproot host side (see limitations).

## Interface
Each predicate has its own `fn main` in `contract/simf/`, so there is no operator selector and no sibling-authentication check. Shared helpers are in `simf/lib/util.simf`.

| Predicate | File | Witness |
|---|---|---|
| 1. Creation | `contract.simf` | `M: u64` |
| 2. Reserve-A swap/add | `swap_a.simf` | none |
| 3. Reserve-B swap/add | `swap_b.simf` | none |
| 4. Reserve-A remove | `remove_a.simf` | none |
| 5. Reserve-B remove | `remove_b.simf` | none |
| 6. LP reserve add | `lp_add.simf` | none |
| 7. LP reserve remove | `lp_remove.simf` | none |

- **Compile parameters:** `ASSET0`, `ASSET1`, `LP_ASSET`, `PREMINT` (L), `N`, `D`, `F`, and the position constants `IN_A`, `IN_B`, `IN_LP`, `IN_USER_LP`, `OUT_A`, `OUT_B`, `OUT_LP`, `IN_ISSUANCE`. Each program only exposes the parameters it reads.
- **Arithmetic:** u64 `+` and `-` wrap. Products use the full u128 from `multiply_64`, compared limb by limb. The fee helper rejects a nonzero high limb on `r*F`, `n*N` and `r*D`, and rejects carry on the sum.
- **Missing checks:** the swaps check neither direction nor the fee relation `F = D − N`. None of the seven checks sibling scripts or assets, counts, recipients or fees.
- **Reads:** the amount-only reads don't inspect the input asset.

## Validation
`tests/exchange_test.rs` has 19 tests. The first run had two failures; both were wrong expectations in my tests, not contract bugs. I corrected the tests and re-ran.

- **Creation:** floor-sqrt bounds, including products above 64 bits and the wrap of `m+1` at `u64::MAX`. Also the output2 amount, issuance amount and issuance index, and output assets. Output2's asset and the output scripts are confirmed unchecked.
- **Swaps:** exact boundaries with `N=997`, `D=1000`, `F=3`, and with `F` set independently of `D−N`. Also output asset and script requirements, the unchecked sibling script, and the three overflow rejections and carry.
- **Removals:**
  - Floor and floor−1 are accepted at an integral ratio.
  - Floor−1 and ceil are rejected at a non-integral ratio.
  - `n<r` is enforced, along with the input3 LP-asset check; the input3 amount is not inspected.
  - A case where the reserve amount exceeds `L` makes `s` wrap, and is rejected.
- **LP add:** the strict deposit bound, which rejects floor−1; the inclusive mint bounds; the empty-pool rejection; the output2 asset and script checks; and the unchecked pool assets and scripts.
- **LP remove:** `b<=u` at the boundary, the strict `l<l'`, the input3 asset, and no premint cap.

## Limitations
- I did not build or test the host side: the Taproot two-leaf and single-leaf script construction from CMRs, the issuance-derived LP asset ID, and the host's wrapping-u64 and arbitrary-width swap helpers.
- Each predicate is tested alone against synthetic transactions. I did not simulate a full multi-input transaction with each input running its own leaf.
- I did not use the standard library and did not run `simplex install`. The helpers are raw jets in `simf/lib/util.simf`, so there is no `Simplex.toml` dependency block.
- The sample keys A, B, C are not used. The requested design has no key checks, so nothing needed them.