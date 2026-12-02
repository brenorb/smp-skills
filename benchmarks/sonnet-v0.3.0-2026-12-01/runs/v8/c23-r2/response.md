All seven predicates are built as separate programs, and the 19 tests I wrote all pass (`simplex test --no-simplex --show-output`; `simplex build` is clean). I did not run `--fuzz`.

## Interface
The seven predicates are files in `contract/simf/`. Shared helpers are in `simf/lib/math.simf` and `simf/lib/io.simf`.

| # | File | Witness | Parameters |
|---|---|---|---|
| 1 | `contract.simf` (creation, the required entry point) | `M: u64` | `ASSET0`, `ASSET1`, `OUT_A`, `OUT_B`, `OUT_LP` |
| 2 | `pool_a_swap.simf` | none | `ASSET0`, `ASSET1`, `N`, `D`, `F`, `IN_B`, `OUT_A`, `OUT_B` |
| 3 | `pool_b_swap.simf` | none | `ASSET0`, `ASSET1`, `N`, `D`, `F`, `IN_A`, `OUT_A`, `OUT_B` |
| 4 | `pool_a_remove.simf` | none | `ASSET0`, `ASSET1`, `LP_ASSET`, `IN_B`, `IN_LP`, `IN_USER_LP`, `OUT_A`, `OUT_B`, `OUT_LP` |
| 5 | `pool_b_remove.simf` | none | `ASSET0`, `ASSET1`, `LP_ASSET`, `IN_A`, `IN_LP`, `IN_USER_LP`, `OUT_A`, `OUT_B`, `OUT_LP` |
| 6 | `lp_add.simf` | none | `LP_ASSET`, `IN_A`, `IN_B`, `OUT_A`, `OUT_B`, `OUT_LP` |
| 7 | `lp_remove.simf` | none | `LP_ASSET`, `IN_USER_LP`, `OUT_LP` |

- **Premint:** `L = 2,000,000,000,000,000` is a literal in `premint()`, not a parameter.
- **Positions:** the position parameters are `u32`; the defaults are 0, 1, 2 and 3 as in the request.
- **Creation input:** creation reads the issuance at a literal input 0.
- **Arithmetic:** `+` and `-` wrap modulo 2^64 and products are full 128-bit. The fee helper rejects any nonzero high limb and any carry on the sum.
- **Bounds:** the inclusive upper bounds are `q*den <= num <= (q+1)*den`. The creation square root and the deposit ratio use a strict upper bound.

## Validation
- **Creation:** exact and non-exact square roots, the strict bound at a perfect square, `m=0` with zero deposits, and a wrap of `m+1` to 0. Also wrong output-2 amount, wrong deposit assets, and wrong, absent or missing issuance. An unchecked output-2 asset and an extra input still accept.
- **Swaps A and B:** the exact fee boundary (910 accepts, 909 rejects) and a swap in the opposite direction, which accepts because there is no direction guard. Also each high-limb rejection, the carry rejection and a just-below-carry acceptance, self-script and asset checks, and unchecked sibling asset and output script.
- **Removals A and B:** boundary values 99, 100, 101 and 102, where 101 accepts through the inclusive bound. Also `n<r` strict, self-script and asset checks, input 3 asset, wrapped LP amounts, and missing inputs or outputs. Acceptance with an unchecked input-3 amount, LP-output asset and script, and sibling reserve.
- **LP add:** the inclusive `m` bound, `m-1` accepted and `m-2` rejected, strict deposit ratio, `l'<l` strict, and LP output asset and script. Also an empty pool (rejected), and unchecked pool assets and scripts.
- **LP remove:** `b<=u` at the boundary, strict `l<l'`, input-3 asset, and output-2 asset and script. Also missing inputs, no premint cap, and extreme amounts.
- **Helpers:** every `pub fn` in `simf/lib/` has a direct test in `tests/helpers.rs`.

## Limitations
- **Host layer not built:** I did not build the Taproot construction (CMR leaves, 0xBE leaf version, TapBranch hashing, internal key, script hashes). I also did not build the host helpers (issuance entropy, LP asset ID, wrapping-u64 and arbitrary-width calculations). The task only required the predicates.
- **Instance parameters not instantiated:** asset IDs, `N`, `D`, `F` and the position constants are parameters. Tests use placeholder assets and fees, not a specific deployment. I did not bake in sample keys A, B or C, because none of the seven predicates uses a key.
- **Creation as `contract.simf`:** `contract.simf` holds only the creation predicate, so it does not contain a runtime selector between the seven.
- **No-simplex tests only:** I ran no regtest, no node-level inclusion and no fuzz.