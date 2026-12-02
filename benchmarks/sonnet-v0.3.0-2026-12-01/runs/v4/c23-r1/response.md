All seven predicates are built as separate programs, and the 10 tests pass (`simplex test --no-simplex --show-output --no-fail-fast`). Taproot host-script construction is not implemented (details under Not done).

## Interface
Each program is its own file in `contract/simf/`, with shared helpers in `simf/lib/math.simf` and `simf/lib/tx.simf`. There is no operation selector.

| Predicate | File | Witness |
|---|---|---|
| 1 Creation | `contract.simf` (the entry point) | `M: u64` |
| 2 Pool A swap/add | `swap_a.simf` | none |
| 3 Pool B swap/add | `swap_b.simf` | none |
| 4 Pool A remove | `remove_a.simf` | none |
| 5 Pool B remove | `remove_b.simf` | none |
| 6 LP reserve add | `lp_add.simf` | none |
| 7 LP reserve remove | `lp_remove.simf` | none |

Compile-time parameters:
- **Position constants (u32):** `IN_A`, `IN_B`, `IN_LP`, `IN_USER_LP`, `OUT_A`, `OUT_B` and `OUT_LP`, each used only where that predicate reads it. Creation also takes `IN_ISSUANCE`.
- **Asset IDs (u256):** `ASSET0` and `ASSET1` where used, and `LP_ASSET` where used.
- **Fee values (u64):** `FEE_N`, `FEE_D` and `FEE_F`, in both swap predicates. `F` is separate and is not checked against `D-N`.
- **Premint:** `L = 2,000,000,000,000,000` is a literal in `lib/math.simf`.

Arithmetic and checks follow the request:
- Products are full 128-bit and comparisons use all 128 bits.
- Ordinary `+` and `-` wrap modulo 2^64.
- Only the swap fee helper rejects a nonzero high limb or an addition carry.
- The inclusive and strict bounds are as specified.
- No sibling, script, count, fee or signature checks were added.

## Validation
- `simplex build` compiles all seven programs.
- The 10 tests cover accepted cases, exact boundaries and one rejection per requirement for every predicate.
- Some boundary cases worth naming:
  - Creation rejects `m=3` for `d0*d1=6` (ceil at a non-integral ratio). It also rejects `m=u64::MAX`, where `m+1` wraps to 0.
  - Creation accepts `m=0` with zero deposits, because there is no positive-`m` check.
  - Both swaps are checked at the exact fee boundary, along with the high-limb rejection and the carry rejection.
  - A swap with `F=0` fails where `F=3` passes, which shows `F` is read as its own parameter.
  - Removals are checked at the inclusive upper bound and one unit beyond it, plus the strict `n<r` condition.
  - LP add accepts the floor-1 endpoint at an integral ratio and rejects the ceil of a non-integral deposit.
- Each swap leaf leaves the other output's script unchecked, and I tested that.

## Not done
- **Taproot host scripts:** I did not build the host-side two-leaf and single-leaf Taproot scripts. That means the CMR leaves (version 0xBE), the TapBranch hashing, the internal key `5092…3ac0` and the `0x5120` script hashes.
- **Sample keys:** The sample keys A, B and C are not used. The asset IDs are generic parameters, and the tests use placeholder values.
- **Host behaviour:** The host's LP asset-ID derivation, its wrapping and arbitrary-width helper arithmetic, and the fee-output policy are not recreated.
- **Fuzz and regtest:** I ran no fuzz tests, and regtest is unavailable.
- **Fixture limits:** The unit-test fixture checks the predicates in isolation. Real Elements issuance and confidential-value cases were not exercised.