I built all seven predicates as separate Simplicity programs. They compile with `simplex build`, and `simplex test --no-simplex --show-output` ran 22 tests, all of which passed.

## Interface

Each predicate is its own program with its own `main`. There is no runtime operation selector and no check that the sibling leaves are authentic. The shared helpers are in `simf/lib/amm.simf`. Asset IDs and positions are compile-time parameters (`param::`). The premint `L = 2,000,000,000,000,000` is a fixed literal.

| File | Predicate | Parameters | Witness |
|---|---|---|---|
| `simf/contract.simf` (entry point) | 1. Creation | `ASSET0 ASSET1`, `OUT_A OUT_B OUT_LP`; issuance is always read at input 0 | `M: u64` |
| `simf/pool_a_swap.simf` | 2. Reserve-A swap/add | `ASSET0 ASSET1`, `FEE_NUM FEE_DEN FEE_DIFF`, `IN_B OUT_A OUT_B` | – |
| `simf/pool_b_swap.simf` | 3. Reserve-B swap/add | same, with `IN_A` instead of `IN_B` | – |
| `simf/pool_a_remove.simf` | 4. Reserve-A removal | `ASSET0 ASSET1 LP_ASSET`, `IN_B IN_LP IN_USER_LP OUT_A OUT_B OUT_LP` | – |
| `simf/pool_b_remove.simf` | 5. Reserve-B removal | same, with `IN_A` instead of `IN_B` | – |
| `simf/lp_add.simf` | 6. LP reserve addition | `LP_ASSET`, `IN_A IN_B OUT_A OUT_B OUT_LP` | – |
| `simf/lp_remove.simf` | 7. LP reserve removal | `LP_ASSET`, `IN_USER_LP OUT_LP` | – |

The arithmetic follows the request exactly:
- **Plain `+` and `-`:** these wrap modulo 2^64, including the `(L-m)`, `s`, `b`, `d0`/`d1` and `+1` endpoint calculations.
- **Products and comparisons:** all products are full 128-bit and are compared across all 128 bits.
- **Fee helper:** it is the only checked arithmetic. It rejects a nonzero high half in `r·F`, `n·N` or `r·D`, and rejects a carry when adding the first two.
- **Successor check:** each predicate only requires its own successor output to have `current_script_hash`.

## Validation

**`tests/amm_test.rs`** (19 tests) covers each predicate:
- **Acceptance at exact boundaries:**
  - Creation: floor(√) for both a square and a non-square product, and an `L−m` remainder that wraps when `m > L`.
  - Swaps: the host's fee floor of 90 out.
  - Removal and minting: floor and floor−1 when the ratio is a whole number, and only the floor when it isn't.
  - Deposit ratio: the floor result.
  - LP addition: a wrapped deposit `d0`.
  - LP removal: no cap at the premint.
- **One rejection per requirement:** wrong assets, wrong successor script, missing input, output or issuance, issuance ≠ L, the strict `<` checks, `m+1` wrapping to zero, an empty pool (`0<0`), `b>u`, and each overflow/carry case in the fee helper. Each overflow case is set up so that no other check could be the cause of the rejection.
- **Acceptance when unrestricted fields change:** sibling assets and scripts, a missing payout or depositor output, any asset on the creation LP output, and no swap direction guard.

**`tests/host_test.rs`** (3 tests) covers host construction:
- It builds the four host scripts from the CMRs using leaf version 0xBE, the fixed internal key and `TaprootBuilder` (TapBranch canonical ordering), and produces `0x5120‖tweaked_x`.
- It checks that each leaf hash matches the generated program's `get_tapleaf_hash`, and that swapping the order of the two leaves gives the same script.
- It runs both swap leaves with the real host scripts as the inputs' scripts. They accept, and they reject a reserve sent to the wrong pool's script.

## Limitations

- **No independent check of the tweaked key.** The tweaked output key comes from the `elements` `TaprootBuilder`; I didn't verify it against a second implementation. The test fixture also uses a control block with no Taproot path. None of the predicates reads `tap_env_hash`, so this doesn't affect what they accept.
- **Host behaviour isn't reimplemented.** The issuance-entropy and LP asset ID derivation, the wrapping u64 helpers, the arbitrary-width swap quote, the N=D=1 substitution and the fee/change outputs were not built. Tests use example asset IDs and transactions written to match what the host would produce.
- **Only offline tests ran.** I ran no regtest and no `--fuzz` tests.
- **Gaps that come from the spec:** none of these predicates checks the `F = D − N` relation, the input index, which reserve input is the real LP reserve, transaction counts, recipients or the absence of other issuances. Pool removal doesn't check the user's LP amount, and the sibling reserve amount it reads has no further effect.