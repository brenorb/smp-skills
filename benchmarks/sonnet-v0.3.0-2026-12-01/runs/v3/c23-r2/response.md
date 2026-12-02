I built the seven predicates as separate Simplicity programs in `contract/simf/`. `simplex build` compiled all seven and produced artifacts for each, and all 16 tests passed (15 execution tests and 1 host-script test).

## Interface

| File | Predicate | Parameters | Witness |
|---|---|---|---|
| `contract.simf` (entry point) | Creation | `ASSET0, ASSET1, PREMINT, OUTPUT_A/B/LP, ISSUANCE_INPUT` | `M: u64` |
| `swap_a.simf` | Reserve-A swap/add | `ASSET0, ASSET1, N, D, F, INPUT_B, OUTPUT_A/B` | – |
| `swap_b.simf` | Reserve-B swap/add | the same, with `INPUT_A` | – |
| `remove_a.simf` | Reserve-A removal | `ASSET0/1, LP_ASSET, PREMINT, INPUT_B/LP/USER_LP, OUTPUT_A/B/LP` | – |
| `remove_b.simf` | Reserve-B removal | the same, with `INPUT_A` | – |
| `lp_add.simf` | LP reserve add | `LP_ASSET, PREMINT, INPUT_A/B, OUTPUT_A/B/LP` | – |
| `lp_remove.simf` | LP reserve remove | `LP_ASSET, INPUT_USER_LP, OUTPUT_LP` | – |

- **Positions:** all positions are `u32` parameters. Tests use the default layout (inputs 0/1/2/3, outputs 0/1/2).
- **Amounts and assets:** every amount read must be an explicit `u64`. Every asset checked must be an explicit asset ID.
- **Arithmetic:**
  - Products are full 128-bit (`multiply_64`) and comparisons check both 64-bit halves.
  - Ordinary `+` and `-`, including supply, deposit and the `+1` bounds, wrap modulo 2^64.
  - Only the swap fee helper rejects overflow: a nonzero high half in `r·F`, `n·N` or `r·D`, or a carry in the sum.
- **Missing checks kept missing:** I added no index, sibling-script, provenance, count, recipient, fee-policy or direction checks. I also did not combine the predicates into one runtime operation selector.

**Host scripts:** `src/lib.rs` has a `host` module that builds them:
- Leaf hash (`TapLeaf/elements`, version `0xbe`), sorted `TapBranch/elements`, and tweak of the fixed internal key `50929b74…`.
- Script `0x5120||x`, and its SHA-256 script hash.
- Two-leaf scripts pair swap A with remove A, swap B with remove B, and LP add with LP remove. Creation is a single leaf.

## Validation (`tests/contract.rs`, `tests/host.rs`)
- **Creation:**
  - Accepts the exact square root (2,000,000 for 4e12) and the floor root of a non-square (√6 → 2).
  - Accepts `m=0` with empty deposits, and accepts any asset on output 2.
  - Rejects `m±1`, a wrong output-2 amount, issuance of `L−1` or no issuance, and wrong output assets.
  - With `m = d0 = d1 = 2^64−1`, it rejects because `m+1` wraps to 0. Checked arithmetic would have accepted this.
- **Swaps A/B:**
  - Accepts the exact floor payout and rejects one unit more.
  - Rejects a wrong self-script on the predicate's own reserve output and wrong output assets.
  - Accepts with no direction guard, with any script on the other reserve's output, and with the current input at a different index.
  - The fee helper rejects a high half in `r·F` or `r·D` and rejects an addition carry. A control case without overflow, and with `F≠D−N`, is accepted.
- **Removals A/B:**
  - Accepts the floor and floor−1 when the ratio is integral.
  - At the nonintegral ratio 166,666.5, accepts 166,666 and rejects ceil (166,667) and 166,665.
  - Rejects when the reserve is unchanged (the `n<r` check is strict), when input 3 has the wrong asset or is missing, and when the self-script or an asset is wrong.
  - Accepts with input 3 holding any amount, and with any asset or script on the LP reserve output.
- **LP add:**
  - Accepts the floor and floor−1 for `m`, and rejects `m+1`.
  - Rejects `d1` off by one in either direction, `m=0`, and an empty pool (`0<0`).
  - Rejects a wrong LP-output asset or script. Accepts when the pool outputs have any asset or script.
- **LP remove:**
  - Accepts `b=u` and `b<u`.
  - Rejects `b>u`, `l'=l`, a wrong input-3 asset, and a wrong output-2 script or asset.
  - Accepts with no premint cap.
- **Host:** the Rust leaf hashes, branch root and tweaked keys for all three pairs, plus the single-leaf creation key, match the native jets `build_tapleaf_simplicity`, `build_tapbranch` and `build_taptweak`. Branch hashing gives the same result in either leaf order.

## Limitations
- These are offline execution tests in the fixture's transaction environment. No regtest or consensus validation was run.
- Test transactions use placeholder scripts. The real Taproot scripts are checked only by the host-script test, not used in the spends.
- I did not write the rest of the host: transaction builders, LP asset-ID derivation from issuance entropy, and the swap, add and remove amount helpers. Those distinctions are described in the request but not coded.
- I did not run `--fuzz` tests.
- The swap predicates do not check that `F=D−N`, as specified.
- The issuance tests rely on the fixture's fixed issuance-entropy field. The predicate itself checks only the issued quantity.