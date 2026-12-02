I've built all seven predicates as separate Simplicity programs, and they compile with `simplex build`. `simplex test --no-simplex --show-output` ran **24 tests and all 24 passed** (18 unit tests and 6 host/end-to-end tests). I did not run fuzz tests, and regtest isn't available here.

## Interface

**Programs** (in `contract/simf/`; each predicate is its own program with its own CMR):

| File | Predicate | Witness |
|---|---|---|
| `contract.simf` (entry point) | 1. Creation | `M: u64` |
| `pool_a_swap.simf` | 2. Reserve-A swap/add | – |
| `pool_b_swap.simf` | 3. Reserve-B swap/add | – |
| `pool_a_remove.simf` | 4. Reserve-A removal | – |
| `pool_b_remove.simf` | 5. Reserve-B removal | – |
| `lp_add.simf` | 6. Share-reserve addition | – |
| `lp_remove.simf` | 7. Share-reserve removal | – |

- **Code layout:** the logic lives in `simf/predicates/*.simf`. Shared helpers are in `simf/lib/amm.simf`: the full 128-bit product (`multiply_64`), wrapping `+`/`-`, 128-bit range checks, the checked fee helper and the self-script check.
- **Parameters:**
  - Asset IDs: `ASSET0`, `ASSET1`, `LP_ASSET`.
  - Fee: `FEE_NUM` (N), `FEE_DEN` (D), `FEE_DIFF` (F).
  - Positions: `IN_A`, `IN_B`, `IN_LP`, `IN_USER_LP`, `OUT_A`, `OUT_B`, `OUT_LP` (host defaults 0/1/2/3/0/1/2).
  - Each program declares only the parameters it reads.
  - The premint `L = 2,000,000,000,000,000` is a fixed literal.

All checks follow the request exactly:
- Ordinary `+`/`-` wrap modulo 2^64, including the `+1` endpoints and `L-m`.
- Only the fee helper rejects a nonzero high limb or an addition carry.
- There is no runtime operation selector, no sibling authentication and no extra recipient, count, fee or issuance checks.

## What the tests checked

**Unit tests** (`tests/amm_test.rs`), with an exact boundary acceptance and one rejection per requirement:
- **Creation:**
  - Accepts the exact floor square root and a non-square product; output 2's asset is not checked.
  - Rejects: floor−1 (strict upper bound), m+1, a wrong `L−m`, the wrong issuance amount, no issuance, and wrong output 0/1 assets.
  - Wrapping cases: `m=0` with zero deposits is accepted; `m > L` with a wrapped remainder is accepted; `m = 2^64−1` is rejected.
- **Swaps:**
  - The host-floor payout passes and one unit more fails, for both A and B.
  - Rejects: a high limb in `r*D`, a carry in the low-limb sum (with an accepting control case), wrong output assets, a wrong self-script, and a missing sibling input.
  - Accepts: a sibling output with any script, a sibling input with any asset, and `F ≠ D−N`.
- **Removals:**
  - With an integral ratio, floor and floor−1 are accepted; with a non-integral ratio only floor is.
  - Rejects: `n=r` (strict), a wrong user-LP asset, wrong output assets, a wrong self-script, and a missing input 3.
  - Accepts: any user-LP amount, any LP output asset or script, and no payout outputs.
- **LP add:**
  - Mint bounds are tested with integral and non-integral ratios, and the deposit ratio uses its strict upper bound.
  - Rejects: `m=0`, an empty pool, and a wrong LP output asset or script.
  - Pool asset and script fields are not checked.
- **LP remove:**
  - Accepts `b ≤ u`, and accepts `l'` above `L` (there is no premint cap).
  - Rejects: `u < b`, `l' = l`, a wrong input-3 asset, a wrong output-2 asset or script, and a missing input 3.

**Host tests** (`tests/host_test.rs`):
- **Taproot scripts:**
  - Each script is built from the CMR leaves (leaf version 0xBE) under the fixed internal key with Elements' `TaprootBuilder` (two leaves at depth 1, or one leaf for creation), giving `0x5120‖tweaked_x`.
  - Each leaf's control block verifies against the output key, and swapping the leaf order gives the same script.
- **LP asset ID:** comes from `AssetId::new_issuance(outpoint, zero contract hash)`.
- **Host helpers:**
  - Creation takes the square root of the wrapping u64 product.
  - Swap uses N=D=1 when N or D is zero.
  - Add and remove use wrapping products before dividing.
- **End-to-end:** creation, swap, add and remove transactions use the real scripts, a fee output with an empty script and wallet change. Every companion predicate is run against the same transaction.

## Limitations and choices to note

- **Issuance input:** creation reads the issuance at the fixed literal input 0, not a parameter. The output positions are parameters.
- **Removal sibling reads:** the reserve-A and reserve-B removal predicates read the sibling reserve amount and both output amounts and check both output assets. Beyond that, the sibling values add no constraint.
- **Host swap width:** the host swap helper uses `u128` and panics above 128 bits instead of using arbitrary-width integers. The compiled predicates are not affected.
- **Simulated execution:** the test fixture runs each program with a control block containing only the internal key, not the real Taproot path. This doesn't affect these predicates because they never read `tap_env_hash`, and `current_script_hash` comes from the real host scripts. Nothing was run on a node.
- **Economic guarantees:** as the request says, these predicates alone don't guarantee the protocol's economics. They rely on the host choosing authentic sibling UTXOs.