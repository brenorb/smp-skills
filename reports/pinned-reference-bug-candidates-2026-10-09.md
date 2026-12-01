# Bug candidates in the pinned contract references

Date: 2026-10-09. Scope: the implementation revisions used for C01–C24, not claims about the latest upstream code or deployed contracts. This report separates probable implementation defects from deliberate behavior and specification gaps. No upstream issue was filed and no contract or benchmark prompt was changed by this report.

## Findings at a glance

The strongest candidates are missing authentication of the input whose age, asset or reserve balance is being used, and inconsistent rounding across loan transitions. The one-unit C23 payout tolerance is much weaker evidence of a bug: source comments explicitly describe a tolerance.

| Finding | Cases | Assessment | Likely consequence |
|---|---|---|---|
| B01: Delay may come from another input | C05, C07 | High-confidence defect relative to the stated vault/escrow delay | Early unilateral spend with the relevant authorized key |
| B02: Wrong asset accepted as protected position | C19 | High-confidence missing check | One class of token can release the other class of protected funds |
| B03: Swap reserves not authenticated by asset | C20 | High-confidence missing check | Counterparty can use the swap path to access protected settlement funds |
| B04: Partial repayment creates an invalid next state | C21 | High-confidence arithmetic defect | Remaining loan collateral can become unspendable through normal branches |
| B05: Builder and covenant calculate different collateral releases | C21 | High-confidence integration defect | Honest partial-repayment transactions can fail |
| B06: Protocol-fee rounding is inconsistent across installments | C21 | Strong arithmetic candidate | Underpayment and incorrect vault finalization |
| B07: Sibling reserve/LP positions are not authenticated | C23 | High-confidence missing checks; exploitability still needs transaction execution | Single-reserve extraction or fabricated circulating supply |
| B08: Documented empty-pool reopening is impossible | C23 | High-confidence functional defect | A fully emptied pool cannot reopen through the implemented add path |
| B09: Fee ceiling checks a placeholder asset | C13 | Conditional deployment defect | Ceiling does not constrain fees paid in the actual network fee asset |
| B10: Creation does not establish covenant destinations | C23 | Conditional protocol-validation defect | An accepted creation predicate need not create a protected pool |

Evidence: fresh read-only inspection of pinned primary sources, the existing adversarial audit, and direct Python evaluation of the arithmetic examples below. **These are not executed exploits:** no new Simplicity VM, linked transaction lifecycle, range-proof, mempool or node-inclusion test was run. A complete transaction must also pass ledger rules and every other input's program. Severity is consequently described by possible consequence rather than an asserted deployed-funds risk.

## B01 — The delay belongs to any input, rather than the protected input

**C05 and C07.** Both call the explicitly deprecated `broken_do_not_use_check_lock_distance`. Its value is the greatest qualifying relative block distance among all transaction inputs, provided transaction version is at least 2. It does not select the currently executing input.

For example, give the newly created protected input sequence 0, add an attacker-controlled sufficiently old input with block sequence 1000, and provide the sender signature for C05 or hot-key signature for C07. The aggregate delay reaches 1000, although the protected output itself has not waited 1000 blocks. Consensus may enforce the added input's age; that does not enforce the vault input's age. This is an authorization-timing bypass, not a signature bypass.

**Why this looks like a bug:** the examples describe a delay on these funds, and the jet is explicitly marked broken. C09 already demonstrates the appropriate current-input sequence check.

**Fix direction:** require version >=2 and parse the current input's sequence as an enabled block-distance value, then compare its low16 distance with 1000. Test a young protected input plus an old unrelated input.

Evidence: [C05 timeout](https://github.com/BlockstreamResearch/SimplicityHL/blob/5e371cff7b0cf2aaec2aaab081507064b34cfbcf/examples/escrow_with_delay.simf#L50), [C07 hot path](https://github.com/BlockstreamResearch/SimplicityHL/blob/5e371cff7b0cf2aaec2aaab081507064b34cfbcf/examples/presigned_vault.simf#L24), [aggregate-jet semantics](https://github.com/BlockstreamResearch/SimplicityHL/blob/5e371cff7b0cf2aaec2aaab081507064b34cfbcf/src/docs/jet.rs#L627), [C09 current-input alternative](https://github.com/BlockstreamResearch/SimplicityHL/blob/5e371cff7b0cf2aaec2aaab081507064b34cfbcf/examples/last_will.simf#L28).

## B02 — C19 reads the input asset but never compares it

The common change helper receives an expected asset ID and reads `asset_bits`, but checks only the input script and amount. In the change branch it checks the successor output's asset; in the full-spend branch it does not check even that. Collateral and settlement positions share this program, so script equality does not distinguish their asset roles.

For example, a full cancellation can treat a same-script settlement UTXO of amount 100 as collateral. With collateral-per-contract 10 and burns of 10 option and 10 grantor tokens, the ratio and helper checks pass at the predicate level. Settlement can be released under a collateral-cancellation operation. Conversely, a settlement claim can select a collateral position if its amount satisfies that path's ratio. Whether the swap is economically favorable depends on asset prices and token holdings; the authorization boundary is nevertheless missing.

**Fix direction:** compare the actual input asset with the expected asset in the helper, before either change branch. Test both full and partial spends with a wrong-asset UTXO at the correct covenant script. Do not confuse unconstrained claimant payout destinations with this asset-role defect.

Evidence: [helper](https://github.com/BlockstreamResearch/simplicity-contracts/blob/86ca1c0278346e5d70d5ebe4c1813bffd50ce562/crates/contracts/simf/options.simf#L115), [cancellation](https://github.com/BlockstreamResearch/simplicity-contracts/blob/86ca1c0278346e5d70d5ebe4c1813bffd50ce562/crates/contracts/simf/options.simf#L271), [settlement](https://github.com/BlockstreamResearch/simplicity-contracts/blob/86ca1c0278346e5d70d5ebe4c1813bffd50ce562/crates/contracts/simf/options.simf#L331).

## B03 — C20 can treat protected settlement balances as swap reserves

The exercise helper has the same unused `asset_bits` problem. It requires the two input scripts to match but does not require input0 to contain collateral or input1 to contain premium. The same script also holds received settlement, whose ordinary withdrawal path requires the user signature. Exercise verifies no user signature.

An illustrative balanced asset layout, with both ratios set to 1, uses two same-script settlement UTXOs of amount 100 as the nominal collateral/premium inputs. The counterparty supplies 100 collateral and 100 premium externally. Full exercise produces the required 100 settlement at the covenant and the required collateral/premium outputs, while the remaining 100 settlement can go to an unconstrained extra output. Thus the exercise path can access settlement funds without the normal withdrawal signature. The counterparty still supplies collateral and premium; this is not a claim of cost-free theft.

**Fix direction:** authenticate both reserve inputs by asset ID, not just script. Test an exercise with settlement UTXOs in both nominal reserve positions, executing both covenant inputs and the external funding inputs.

Evidence: [helper](https://github.com/BlockstreamResearch/simplicity-contracts/blob/86ca1c0278346e5d70d5ebe4c1813bffd50ce562/crates/contracts/simf/option_offer.simf#L69), [exercise inputs](https://github.com/BlockstreamResearch/simplicity-contracts/blob/86ca1c0278346e5d70d5ebe4c1813bffd50ce562/crates/contracts/simf/option_offer.simf#L113), [signature-protected withdrawal](https://github.com/BlockstreamResearch/simplicity-contracts/blob/86ca1c0278346e5d70d5ebe4c1813bffd50ce562/crates/contracts/simf/option_offer.simf#L156).

## B04 — C21 can accept a repayment that makes its successor invalid

Let original total debt be `D`, original collateral `C`, and cumulative repayment `paid`. Input validation requires remaining collateral to equal `C - floor(paid*C/D)`. A partial transition instead subtracts `floor(payment*C/D)` from the current collateral. Floors do not generally compose: `floor(a)+floor(b)` can differ from `floor(a+b)`.

Example: principal/total debt 3, interest 0, collateral 2.

| Transition | Payment | Debt after | Collateral released | Collateral remaining |
|---|---:|---:|---:|---:|
| First partial repayment | 1 | 2 | 0 | 2 |
| Second partial repayment | 1 | 1 | 0 | 2 |

Both transitions satisfy the source's local collateral arithmetic. The next validation calculates `floor(2*2/3)=1` already released, then requires `2+1=2`, which fails. Normal partial repayment, full repayment and liquidation all validate the collateral input, so this successor is predicted to have no normal active-loan exit. Other necessary vault/NFT conditions were not executed in this report.

**Fix direction:** derive the successor collateral from updated cumulative repayment, or release the difference between the old and new cumulative rounded entitlements. Test linked sequences of repayments, not only isolated transactions.

Evidence: [input invariant](https://github.com/BlockstreamResearch/simplicity-lending/blob/e83492e7d7ba4f97f5c3bf657bb4dd8fe99c9b17/crates/contracts/simf/lending.simf#L262), [partial transition](https://github.com/BlockstreamResearch/simplicity-lending/blob/e83492e7d7ba4f97f5c3bf657bb4dd8fe99c9b17/crates/contracts/simf/lending.simf#L376), [original-ratio calculation](https://github.com/BlockstreamResearch/simplicity-lending/blob/e83492e7d7ba4f97f5c3bf657bb4dd8fe99c9b17/crates/contracts/simf/lending.simf#L251).

## B05 — C21's honest builder uses a different repayment formula

The host builder releases `floor(payment * current_collateral / current_debt)`. The covenant releases `floor(payment * original_collateral / original_total_debt)`.

In B04's example, after the first payment, debt is 2 and collateral remains 2. A second payment of 1 causes the builder to release 1 and retain 1, while the covenant requires releasing 0 and retaining 2. The builder-generated transaction fails the covenant even though the input state is still valid. This is distinct from B04: it concerns construction of the second transaction, not spendability of its accepted successor.

**Fix direction:** make the builder and contract implement the same corrected cumulative-rounding formula and test the generated transaction against the compiled covenant.

Evidence: [builder formula](https://github.com/BlockstreamResearch/simplicity-lending/blob/e83492e7d7ba4f97f5c3bf657bb4dd8fe99c9b17/crates/contracts/src/programs/lending/core.rs#L290), [covenant formula](https://github.com/BlockstreamResearch/simplicity-lending/blob/e83492e7d7ba4f97f5c3bf657bb4dd8fe99c9b17/crates/contracts/simf/lending.simf#L391).

## B06 — C21 mixes per-installment and cumulative protocol-fee rounding

The protocol share is 10% of interest. Each transition credits `floor(interest_repaid_this_time/10)`, but later accounting reconstructs the prior share as `floor(total_interest_previously_repaid/10)`. Those need not equal the actual sum of prior vault credits.

Use principal 100, interest 20, total debt 120 and collateral 120 so collateral rounding does not interfere. Repay 5, then 5, then the remaining 110. The protocol credits are 0, 0 and 1: the actual protocol vault receives 1, although its total entitlement is 2. The final transition reconstructs the prior share as 1 and adds 1, concludes that 2 has been paid, and selects the finalized vault script despite the actual balance being 1. The lender receives the missing unit. Other installment splits can also leave a protocol vault active after full repayment; this requires lifecycle execution to establish recoverability.

This arithmetic candidate was independently checked here and extends the previous audit's general warning about fee rounding. It has not been validated as a complete linked VM execution.

**Fix direction:** credit the difference between cumulative protocol entitlements before and after repayment, using the same accounting for balance checks and finalization. Test that different installment partitions produce the same final protocol share.

Evidence: [per-payment split](https://github.com/BlockstreamResearch/simplicity-lending/blob/e83492e7d7ba4f97f5c3bf657bb4dd8fe99c9b17/crates/contracts/simf/lending.simf#L255), [reconstructed accounting and finalization](https://github.com/BlockstreamResearch/simplicity-lending/blob/e83492e7d7ba4f97f5c3bf657bb4dd8fe99c9b17/crates/contracts/simf/lending.simf#L281), [vault balance increments](https://github.com/BlockstreamResearch/simplicity-lending/blob/e83492e7d7ba4f97f5c3bf657bb4dd8fe99c9b17/crates/contracts/simf/lending.simf#L311).

## B07 — C23 trusts arbitrary inputs as the other pool positions

Each reserve predicate authenticates its own continuing script, but does not authenticate the sibling reserve input's script. Removal also derives circulating supply from input2's amount without authenticating that input as the real LP reserve. Honest builders select real pool UTXOs; that does not compel a malicious transaction to do so.

Illustrative zero-fee swap: spend a genuine asset0 reserve of 100, use an attacker-owned asset1 input of 100 as the supposed other reserve, and add 10 asset1 externally. Keep 91 asset0 at the genuine reserve script, send 110 asset1 to an attacker-controlled output1, and send the released 9 asset0 to the attacker. The reserve-A inequality passes because `91*110 >= 100*100`. Asset conservation can hold and the genuine reserve-B remains untouched. Its covenant therefore never executes. Fees and actual unlocking of the extra inputs still need validation. The attacker can temporarily recycle its own supposed reserve instead of adding value to the genuine sibling pool.

The related removal weakness lets unauthenticated input2 amounts influence the claimed circulating supply; merely checking the LP asset on input3 does not authenticate the supply denominator.

**Fix direction:** bind every required sibling input to its expected covenant/script and asset role, including the LP reserve, and bind relevant successor scripts. Ensure the expected paired predicates necessarily execute. Test one genuine reserve combined with ordinary wallet-controlled stand-ins.

Evidence: [reserve-A swap](https://github.com/0ceanSlim/anchor/blob/581a61fb362b30b8dcfbe30a0461df7b1ca86189/contracts/pool_a_swap.go#L48), [generated predicate](https://github.com/0ceanSlim/anchor/blob/581a61fb362b30b8dcfbe30a0461df7b1ca86189/build/pool_a_swap.shl#L14), [removal supply derivation](https://github.com/0ceanSlim/anchor/blob/581a61fb362b30b8dcfbe30a0461df7b1ca86189/contracts/pool_a_remove.go#L80), [LP-add sibling amount reads](https://github.com/0ceanSlim/anchor/blob/581a61fb362b30b8dcfbe30a0461df7b1ca86189/contracts/lp_reserve_add.go#L74).

## B08 — C23 cannot reopen an emptied pool as documented

The protocol specification says a pool with both reserves and circulating supply zero can reopen, with LP minted using the initial square-root rule. The LP-add source contains no such branch. Its proportionality test becomes `0 <= 0 < 0` when both input reserves are zero, and therefore rejects every deposit. The initial square-root mint rule is not implemented in that add predicate either.

**Fix direction:** implement an explicit zero-supply/zero-reserve reopening branch with the required creation-style accounting, or remove the reopening guarantee and specify terminal closure. Test a complete drain followed by reopening.

Evidence: [documented reopening](https://github.com/0ceanSlim/anchor/blob/581a61fb362b30b8dcfbe30a0461df7b1ca86189/docs/spec.md#L385), [strict ratio inequality](https://github.com/0ceanSlim/anchor/blob/581a61fb362b30b8dcfbe30a0461df7b1ca86189/contracts/lp_reserve_add.go#L88).

## Conditional candidates

### B09 — C13's hardcoded fee asset may make its ceiling ineffective

The example calls `total_fee` with an all-zero asset ID. If the intended network fee asset has a different ID, the ceiling counts none of the actual miner fees. Output amounts after output0 are not signed, so the intended protection against excessive fee bumping would then be ineffective. The source comment identifies the ID as an explicit fee-asset placeholder; therefore this is a deployment/configuration defect if used unchanged, not proof that an intentionally synthetic asset-zero example is wrong.

Use the actual configured fee asset and test a high fee in that asset, plus an irrelevant second asset. Evidence: [fee selection and ceiling](https://github.com/BlockstreamResearch/SimplicityHL/blob/5e371cff7b0cf2aaec2aaab081507064b34cfbcf/examples/non_interactive_fee_bump.simf#L50).

### B10 — C23's creation predicate does not establish protected pool scripts

Creation verifies deposit assets/amounts, full issuance amount, LP reserve amount and square-root arithmetic. It does not check the pool output scripts, LP-reserve output script, LP-reserve output asset or creator LP payout. A transaction can satisfy those arithmetic checks while sending the supposed pool outputs to creator-controlled scripts.

This is a security defect if other participants accept that predicate alone as proof of a valid pool. It is a host-validation responsibility if every discovery/acceptance path independently authenticates the complete genesis layout. Those downstream paths were not comprehensively audited here. The creator choosing its own destinations is not, by itself, theft from an existing genuine pool.

Fix by enforcing creation destinations/asset roles in the predicate or requiring and testing complete genesis validation at every trust boundary. Evidence: [complete creation predicate](https://github.com/0ceanSlim/anchor/blob/581a61fb362b30b8dcfbe30a0461df7b1ca86189/contracts/pool_creation.go#L43).

## Behaviors I would not currently label implementation bugs

- **C23 one-unit payout/mint tolerance:** bounds permit an exact integer entitlement of 10 to yield 9 or 10. That contradicts an exact-floor benchmark prompt, but the removal comment explicitly says a one-unit tolerance and the specification says rounding favors the pool. This is a policy/documentation alignment question unless strict floor semantics are confirmed as the intended invariant. The LP-add commentary is also inconsistent with the actual bound: the code generally allows floor, or floor-minus-one at exact division, not arbitrary floor/ceiling choice. [Removal comment and checks](https://github.com/0ceanSlim/anchor/blob/581a61fb362b30b8dcfbe30a0461df7b1ca86189/contracts/pool_a_remove.go#L22), [LP-add comments and bounds](https://github.com/0ceanSlim/anchor/blob/581a61fb362b30b8dcfbe30a0461df7b1ca86189/contracts/lp_reserve_add.go#L25).
- **C04/C06 transaction-lock checks, C08 greater-than-or-equal lock:** lower-bound transaction locks are normal semantics. A prompt saying current chain height, or demanding equality, does not make these source checks bugs.
- **C09 preserves script but not asset/value:** its valid hot-key signature commits to the transaction. This is an explicit weaker covenant, not established unauthorized theft. Preserving the balance would be an additional policy.
- **C14–C16 retained commitments limit signature reuse:** all-input issuance absence markers and the tap environment constrain reuse. Overbroad descriptions such as “anyone can add inputs” need qualification; no signature bypass is established.
- **C19 exercise/C20 swaps/C21 repayment/C22 issuance or oracle resolution after expiry:** these references use explicit branches/state transitions rather than an automatic clock switch. C20 expressly documents no exercise time restriction. C21's “before expiry” wording should be reconciled with its unrestricted repayment source; competing repayment/liquidation paths may be intentional. A strict upper confirmation deadline cannot be obtained merely by adding a lower-bound locktime check.
- **C21 NFT authority, fixed protocol rate, unconstrained authorized payouts:** transferable token authority and a hardcoded 10% interest share are design choices. Different benchmark expectations are not proof of bugs.
- **C24 five supplied FORS paths, checksum-140 and variable stateful path:** these are properties of the selected scheme/representation, not ordinary-signature implementation mistakes. Missing index/path bounds deserve a separate cryptographic review against the scheme, but this inspection does not demonstrate a forgery. A standalone verifier also does not itself enforce signer-side one-time-key tracking.

## Recommended validation order

1. Execute B01's cross-input delay and B07's single-reserve transaction with all input programs and ledger constraints. These exercise the most concerning authorization boundaries.
2. Execute linked C21 repayments for B04–B06, including the actual host builder and vault programs. Assert spendability of every accepted successor and installment-independent accounting.
3. Execute C19/C20 wrong-asset full and partial spends, preserving transaction balance.
4. Test C23 empty-pool reopening and genesis validation, and confirm the intended rounding policy before changing its bounds.
5. Verify the actual deployment fee asset for C13.

The complete preceding prompt/source audit is retained in `benchmarks/spec-audit-2026-10-09/`. These findings concern the pinned references, and should remain separate from model mistakes, skill quality and historical benchmark pass rates.
