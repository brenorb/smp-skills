I wrote the seven predicates as separate programs. They all compile, and the 16 tests I wrote pass (`simplex test --no-simplex --show-output`, 16 run, 16 passed). I didn't run `--fuzz`.

## Interface
Every parameter below is a compile-time `param::`. Each file takes only the parameters it reads.

| Predicate | File | Parameters | Witness |
|---|---|---|---|
| 1 Creation | `simf/contract.simf` (the entry point you named) | `ASSET0`, `ASSET1` | `M: u64` |
| 2 Pool A swap/add | `simf/pool_a_swap.simf` | `ASSET0`, `ASSET1`, `INPUT_B`, `OUTPUT_A`, `OUTPUT_B`, `FEE_N`, `FEE_D`, `FEE_F` | none |
| 3 Pool B swap/add | `simf/pool_b_swap.simf` | `ASSET0`, `ASSET1`, `INPUT_A`, `OUTPUT_A`, `OUTPUT_B`, `FEE_N`, `FEE_D`, `FEE_F` | none |
| 4 Pool A remove | `simf/pool_a_remove.simf` | `ASSET0`, `ASSET1`, `LP_ASSET`, `INPUT_B`, `INPUT_LP`, `INPUT_USER_LP`, `OUTPUT_A`, `OUTPUT_B`, `OUTPUT_LP` | none |
| 5 Pool B remove | `simf/pool_b_remove.simf` | `ASSET0`, `ASSET1`, `LP_ASSET`, `INPUT_A`, `INPUT_LP`, `INPUT_USER_LP`, `OUTPUT_A`, `OUTPUT_B`, `OUTPUT_LP` | none |
| 6 LP add | `simf/lp_add.simf` | `LP_ASSET`, `INPUT_A`, `INPUT_B`, `OUTPUT_A`, `OUTPUT_B`, `OUTPUT_LP` | none |
| 7 LP remove | `simf/lp_remove.simf` | `LP_ASSET`, `INPUT_USER_LP`, `OUTPUT_LP` | none |

- The default positions are A=0, B=1, LP reserve=2, user LP=3 for inputs, and 0, 1, 2 for outputs.
- `L = 2,000,000,000,000,000` is a literal in `simf/lib/math.simf`. The shared helpers there are wrapping `wadd`/`wsub`, the full 128-bit product, the checked fee helpers, and the bound checks.
- No signatures or sibling-authentication checks are added. The missing sibling checks stay missing.

## Validation
All tests are in `tests/exchange_test.rs` and ran under the real transaction-environment fixture.
- **Swaps:** exact accept/reject boundaries for A and B, and both directions pass. Each output-asset and output-script requirement has a rejection test, and the script checks that A and B skip are tested as free. I tested rejection for a high-limb overflow in each of the three products, and for addition carry (including just below carry). Arbitrary `F`/`N`/`D` values are accepted, since the predicate doesn't check them.
- **Removals:** `b` is accepted at `floor` and `floor+1` for an integral ratio, and rejected at `floor+2`. For a non-integral ratio, ceil is rejected. I also tested `n<r` strict, the input3 asset check, an unchecked LP output, and the wrapping `s`/`b` case.
- **LP add:** both `m` bounds are covered at their edges. The deposit lower bound is inclusive and the upper bound is strict. I tested `l'<l`, the output2 asset and script checks, the empty-pool rejection, and a decreasing reserve that wraps `d0`.
- **LP remove:** `l'>l` is strict. `b<=u` is tested at its boundary, along with the input3 asset and output2 asset and script checks. There is no cap at the premint.
- **Creation:** `floor(sqrt)` is accepted and `m±1` is rejected. A 2^40×2^40 deposit exercises the full 128-bit product. I also tested the issuance amount (wrong or missing), the output2 amount, and the output0/1 assets. Output2's asset, the scripts and output3 are unchecked, as specified.

## Limitations
- **Host side not built:** I didn't build the Taproot host scripts (CMR leaves, TapBranch hashing, internal key, script hashes) or the host helpers for LP asset derivation, swap amounts and add/remove floors. The seven predicates are the deliverable here.
- **Creation is the entry file:** `contract.simf` holds predicate 1 rather than a combined contract. The other six are sibling files in `simf/`.
- **Helpers not tested directly:** the `simf/lib/math.simf` functions are covered only through the predicates, not by direct edge-value tests.
- **Fixed parameters:** the premint literal and the two sample keys aren't used by any predicate. Asset IDs in the tests are arbitrary placeholders, not real deployment values.