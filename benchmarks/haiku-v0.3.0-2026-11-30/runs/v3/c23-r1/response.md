The seven predicates are implemented and compile, and all 48 offline execution tests pass. I did not build the host-side Taproot scripts, so the on-chain layer is missing.

**Layout** (`contract/`)
- `simf/contract.simf` holds all policy as seven `pub fn` predicates plus shared helpers. It has no `fn main`, so it produces no artifact by itself.
- Seven one-line entry files (`create.simf`, `swap_a.simf`, `swap_b.simf`, `remove_a.simf`, `remove_b.simf`, `lp_add.simf`, `lp_remove.simf`) each import one predicate and are the only `fn main` for it. I did this because the spec requires seven separate predicates, one file has one `main`, and the test fixture compiles a single source string.
- `simplex build` exits 0 and generates all seven artifacts (`src/artifacts/*.rs` and `metadata.json`).
- The initializer's `p2pk` sample was removed; the fixture is copied unchanged to `tests/common/mod.rs`; `hex = "0.4"` was added as a dev-dependency.

**Interface**
- Parameters (deployment): `ASSET0`, `ASSET1`, `LP_ASSET`, `PREMINT` (= L), `FEE_NUM`, `FEE_DEN`, `FEE_DIFF` (= D−N), and positions `IDX_IN_A`=0, `IDX_IN_B`=1, `IDX_IN_LP`=2, `IDX_IN_USER_LP`=3, `IDX_OUT_A`=0, `IDX_OUT_B`=1, `IDX_OUT_LP`=2. Each predicate reads only the subset it needs.
- Witness: only creation has one, `M: u64`. The other six take no witness.
- Creation reads the issuance at `IDX_IN_A` (input 0, per the spec) and requires it to equal L.

**Validation**
- `simplex test --no-simplex --show-output`: 48 tests run, 48 passed. Acceptance uses `accepts()` and rejection uses `rejects()`, which requires the program to fail at the execution stage.
- Boundaries were worked out by hand and then checked. For example, swap-A with r0=r1=10⁶, F=997, N=3 accepts n1=999,971 and rejects 999,970. Pool-A remove with p0=10⁵, s=10⁶ accepts b∈{100,000, 100,001} and rejects 99,999 and 100,002. LP-add accepts m∈{99,999, 100,000} and rejects 99,998 and 100,001.
- Covered: floor-sqrt endpoints for creation, m=0, m=u64::MAX wrap, and 2⁴⁰ full-width products; high-limb overflow rejection in the checked products; strict `n<r` checks; the LP mint/deposit ratio bounds; LP-remove strictness and `b≤u`; and the ones the spec says are *not* checked (output2 asset in creation, input3 amount in pool-remove, output0 script in swap-B and pool-B remove), which accept.

**Not done / limitations**
- **Host layer not built.** I did not compute the CMR leaves, TapBranch, taptweak or script hashes for the two-leaf Taproot outputs, nor the creation/add/remove host builders. The predicates are the only deliverable.
- **Only offline execution.** No regtest or consensus validation was run.
- **Test oracle is hand-computed.** I did not compare against an independent reference implementation of the math.
- **Interpretation I chose:** LP-remove reads "input3 must have explicit LP asset" as an equality check against `LP_ASSET`, and "explicit" is enforced by the explicit-value unwrap, so confidential values reject.
- **Not individually tested:** the carry-rejection path of `checked_add` and the wrap behavior of `wrap_sub` in add/remove beyond the creation and endpoint cases.