# Independent final adversarial review: all 24 requests

Reviewed the corrected candidate's shared conventions, C01–C24, and companion implementation index against the pinned local primary sources. The reviewer was independent of the authors and first reviewers. Main predicates and their included/generated code were read before consulting the C01–C18 first-review report or C24 fixture model. No candidate text was changed by this reviewer.

**Verdict: no outstanding major or minor acceptance-predicate mismatch or reconstruction-specification gap found in any of the 24 cases.** This is a static source and completeness review with a secondary fixture compatibility check, not a formal equivalence proof or a fresh benchmark recreation/rerun.

Candidate SHA-256 identities reviewed:

- `corrected/anonymized-contract-recreation-set.md`: `d4252b5e1a92519bde26686eadc54ee4c16459c015269d4adb0556f4e17eaaf2`.
- `corrected/anonymized-contract-implementations.md`: `4c96c4f5e8a245b7b67f6dc7365405d5406bbb45ddf879ed9d8384fe5fbeabe6` (includes root's final C24 exact-verifier/types-link refinement).

After installation, both actual parent-directory files were independently hashed and match these exact candidate hashes. The reviewer then ran `python3 benchmarks/spec-corrections-2026-10-09/evidence/validate-corrections.py --check-parent`: passed 24 cases, 6 repository pins, 60 pinned source files, 4 native source files, and both parent copies. This checker corroborates artifact identity and scope; it does not replace the independent semantic inspection below.

Line citations below are relative to each named cached repository and to the corrected request file. Native semantic evidence is from the cached `simplicity-sys-0.7.0/depend/simplicity` implementation; it agrees with the referenced jets, and is supplementary to the pinned main program source.

## Pins, scope, anonymity, and available dependencies

Each cached repository's HEAD was independently queried with `git rev-parse HEAD` and matches its companion-index links:

| Cached repository | Verified revision |
| --- | --- |
| `SimplicityHL-validation` | `5e371cff7b0cf2aaec2aaab081507064b34cfbcf` |
| `simplicity-contracts-spec-audit` | `86ca1c0278346e5d70d5ebe4c1813bffd50ce562` |
| `simplicity-lending-spec-audit` | `e83492e7d7ba4f97f5c3bf657bb4dd8fe99c9b17` |
| `deadcat-spec-audit` | `682f446b7c98bf1e59afbd4c8929d56082822a1e` |
| `anchor-spec-audit` | `581a61fb362b30b8dcfbe30a0461df7b1ca86189` |
| `shrincs-validation` | `9d3791a2331928d6596abf922c5125ffec58aeeb` |

The index selects C23's seven canonical split source files and explicitly excludes legacy combined variants. Its generated-code link supplies arithmetic elaboration, not an additional economic specification. For C24 the refined main link selects `shrincs/shrincs.simf`, its reachable includes, and `types.simf`; unrelated root `wots.simf` and Lamport implementations are not accidentally selected. Supporting host material and the unpinned deployment article are explanatory, not authority for new acceptance constraints.

The anonymous request file contains no source-repository/product names or links. Simplicity transaction/jet identifiers and cryptographic technique names are necessary technical vocabulary. The requests supply constants, configurable parameter roles, witnesses or equivalent ABI roles, field widths, branch checks, and special arithmetic/hash rules. Named native primitives are legitimate available dependencies: a worker with the shared conventions, the selected request, and the supplied skill/native CLIs need not receive upstream sources or reinvent native environment hashes, Taproot jets, or elliptic-curve jets. Exact compiled bytes are expressly out of scope; predicate comparison is under role/ABI adaptation, which also avoids promising signature interchangeability across program commitments.

## Shared native behavior

Request lines 7–14 correctly distinguish fixed deployment data, witnesses, transaction-environment data, and ledger/other-input execution. Native full signatures remain `sig_all_hash`; custom signatures use their separately supplied transcripts. Encoding is raw fixed-width big-endian and no invented flattened serialization replaces native hashes.

`elements/elementsJets.c:148–157` defines absolute effective height/time as zero for a final transaction or the wrong raw-locktime domain, otherwise raw locktime. `elements/env.c:409` clears finality for any nonfinal input. The lock assertions compare lower bound to effective value, without chain-tip/clock access or an additional zero-bound check. `elements/env.c:410–416` aggregates the maximum low16 sequence over bit31-clear inputs, split by bit22; version below 2 returns zero. The broken C05/C07 aggregate rule is specified exactly, while C09 uses current-input sequence parsing.

Native `annex_hash` (`elements/elementsJets.c:986–1008`) appends `00` or `01 || hash`. Native `DIV_MOD_` and `DIVIDE_` (`jets.c:989–1019`) successfully return `(0,a)` and zero respectively for divisor zero. These independently confirm the unusual C19–C21 arithmetic descriptions. Native `output_is_fee` uses empty script and explicit asset/value, whereas C22 deliberately performs only a fee-script-hash comparison.

## C01–C18 case evidence

| Case and request lines | Primary main source evidence | Adversarial acceptance boundary / completeness result |
| --- | --- | --- |
| C01, 16–18 | `examples/p2pk.simf:8–10`; benchmark `p2pk.args` instantiates A. | A is now explicitly assigned while the public-key parameter remains a deployment parameter. Valid B authorization alone cannot replace A. One full-digest signature and no alternative path: complete. |
| C02, 20–22 | `examples/p2pkh.simf:9–22`. | Raw32 SHA-256 and fixed `132f…1def`, then revealed-key full-digest verification. No SEC prefix, HASH160, or witness-supplied expected hash. Complete. |
| C03, 24–26 | `examples/p2ms.simf:18–48`. | Every present A/B/C signature verifies before exact count two. Three valid signatures reject; two valid plus invalid third reject. Complete. |
| C04, 28–30 | `examples/transfer_with_timeout.simf:20–39`. | Sender always signs. Present recipient signature selects cooperation and must verify; absent selects height >=1000. Cooperation at effective height zero or after timeout is allowed. Complete. |
| C05, 32–34 | `examples/escrow_with_delay.simf:19–61`. | Two valid optional slots exactly versus sender signature plus broken aggregate distance >=1000. A current final sequence can pass if another input qualifies; version one or distance999 rejects. No escrow-alone path. Complete. |
| C06, 36–38 | `examples/htlc.simf:12–45`. | Completion is A signature plus raw32 preimage under `6668…2925`, without upper deadline; cancellation is B signature plus height>=1000. Complete. |
| C07, 40–42 | `examples/presigned_vault.simf:24–40`. | Hot A uses the same aggregate-distance quirk; cold B is unrestricted by time. No output/sweep covenant appears. Complete. |
| C08, 44–46 | `examples/hodl_vault.simf:16–41`. | Report height>=1000 and effective height>=report, price>=100000. Report message is exactly SHA256 of two BE32 fields. Effective height greater than report passes; equality is not added. A oracle/B owner assignments match. Complete. |
| C09, 48–54 | `examples/last_will.simf:20–25,28–43,46–75`. | Inheritance checks current sequence/version, so a qualifying sibling cannot rescue a disabled/time-domain current sequence. Refresh only repeats output0 script, exactly two outputs, and native output1 fee status: changed output0 amount/asset is not prohibited. A/B/C roles match. Complete. |
| C10, 56–58 | `examples/reveal_collision.simf:15–27`. | Unequal raw32 witnesses and equal SHA256 hashes. Equal inputs reject. No known practical positive witness is not a missing predicate algorithm. Complete. |
| C11, 60–62 | `examples/reveal_fix_point.simf:11–20`. | Raw32 SHA256 equals original raw32. No arbitrary-sized parser/signature alternative. Complete. |
| C12, 64–70 | `examples/ctv.simf:8–21`. | V, raw L, script-sigs hash, input count, sequences hash, output count, outputs hash, current index in exact add4/add32 order; fixed `ae3d…fc5d`. Raw L remains included even if effective height/time is zero. Complete. |
| C13, 72–78 | `examples/non_interactive_fee_bump.simf:18–42,51–72`. | Nested custom digest uses G once and exact T/E/index order. Effective t below1734967235 rejects borrow. At baseline zero-asset fee999 passes, fee1000 rejects. Other output amounts/assets/nonces/proofs and issuance data are not added to the signed transcript. Complete. |
| C14, 80–86 | `examples/sighash_all_anyonecanpay.simf:5–26`. | G twice, V/L/E, indexed current input/UTXO hashes, outputs/issuances/surjection hashes, no index bytes. Ordinary added inputs can alter issuance absence streams: unconditional input addition is not promised. Complete. |
| C15, 88–94 | `examples/sighash_all_anyprevout.simf:5–27`. | Exact C14 prefix then current sequence, native annex encoding, current UTXO, outputs/issuances/surjections. No outpoint/index bytes. Annex absence is one zero byte, not omitted. Complete. |
| C16, 96–102 | `examples/sighash_all_anyprevoutanyscript.simf:5–26`. | C15 transcript without UTXO hash. E is still retained, so arbitrary changed executing leaf/path/internal key is not authorized by the script omission. Complete. |
| C17, 104–110 | `examples/sighash_none.simf:5–24`. | G twice/V/L/E, input identity and UTXO aggregates, BE32 current index. No output, issuance, or surjection commitment is silently restored by using ordinary sig_all. Complete. |
| C18, 112–118 | `examples/sighash_single.simf:5–25`. | C17 input aggregates followed by native indexed output hash and index. Missing indexed output unwrap rejects; no legacy single-signature fallback. Other output/issuance/surjection commitments are absent. Complete. |

## C19–C21 case evidence

**C19 (request lines 122–138):** `options.simf:39–43,53–67,82–86,115–129,178–223,229–415` supplies all five branches, nested selector, witness tuples, explicit reads, and reissuance checks. Funding0/1 share scripts, both issuance amounts equal n, collateral/output option/grantor checks occupy2/3/4, and expected settlement is only a witness arithmetic relation. The withdrawal helper unwraps input0 asset but never compares its ID, enforces current index0, and only with change preserves script plus configured nominal asset and checked difference. Zero change and n=0 remain possible. `exact_ratio(0,0,0)` passes; positivity or multiplication equality would alter the relation. Burn accepts outer `Some`, including inner `None`. Confidential reissuance uses native hash-to-curve and basepoint generation, normalization/decompression, x equality and either y sign; explicit token/amount-one is also accepted. Input/output blindings remain independent. Exercise/settlement use lower-bound START_TIME and expiry uses EXPIRY_TIME, without an upper deadline. No major/minor issue or missing construction information found.

**C20 (request lines 142–150):** `option_offer.simf:19–24,30–43,64–82,113–142,156–199,202–215` confirms independent signature witness, swap at index<=1, input-script equality, explicit input asset reads without nominal-ID comparisons, high-limb-zero premium multiplication, shared change flag, checked subtraction, zero changes, and settlement `divmod(s,multiplier)==(c,0)`. A zero multiplier accepts only c=s=0 in that relation. No swap signature/time bound is present. Withdrawal index0 preserves full explicit settlement amount at an unconstrained destination; reclaim checks expiry and nominal collateral/premium assets/full amounts but no ratio. Each reserve independently dispatches its witness, with no cross-input branch equality. Complete.

**C21 (request lines 154–178):** `lending.simf:171–181,195–230,235–359,376–455,463–599` confirms checked product fitting before division, native divide-zero result, 1000bps protocol rate, total original-interest debt, nested canonical tapdata state root and fixed NUMS tweak. All acceptance/cancellation/partial/full/liquidation input indices, NFT preservation/burn outputs, scripts, and missing recipients match. Repayment validation uses original C/T, not current collateral/debt. Vault algorithm checks or omits exactly the specified positions; when paid>0 and reconstructed protocol_paid>=Q(I), protocol-vault input/output are not inspected. First-repayment zero vault outputs are still checked. Full repayment does not separately require d>0. Independent installment floors can differ from cumulative floors; preserving U(x) versus U(T-d) means a locally accepted successor can fail later collateral validation. Those quirks are explicit, rather than repaired. Standalone predicate scope correctly treats authorization/vault programs and configured script hashes as separate. Complete.

## C22: every branch and state relation

Request lines 182–222 specifies state slot construction (`prediction_market.simf:172–202`), entry script equality and all 12 padding-pair assertions (`634–693`), RT confidential commitments with native quadratic-residue parity (`122–165`), no-issuance options (`107–116`), exact burn/fee-script hashes (`84–104`), safe arithmetic (`212–234,261–268`), and oracle transcript (`241–259`). Fee-script-only checks intentionally differ from native output_is_fee. No inherited outcome-payout, positivity, signature, or extra-issuance conditions are invented.

Every row was compared individually:

| Branches | Source lines | Checked behavior |
| --- | --- | --- |
| 1,2 | 274–314 | Initial primary checks two RTs, equal explicit issuance quantities, RT successors, collateral B(n), fixed fee index5, but no output3/4 outcome checks. Secondary checks its NR input/output and primary dormant slot only. |
| 3,4,5 | 316–372 | Subsequent primary adds B(n) to explicit existing collateral; secondary NR repeats its local checks; collateral secondary checks input CA/no-issuance and output2 script alone. It does not check output2 asset/value. |
| 6,7,8 | 374–428 | Oracle signature appears only on primary; primary burns YES RT and repeats all collateral to resolved slot5/6. NR secondary burns NO RT without oracle verification. Collateral secondary has no terminal-successor check. |
| 9 | 430–468 | Resolved winner selected by slot5/6; payout reduction is B(tokens), not single CPT. Positive remaining preserves CA/self-slot and burns winner at1; zero remaining burns at0. Last fee script required, explicit collateral payout absent. |
| 10,11,12 | 470–514 | Expiry height lower bound appears in all three companion predicates; primary repeats collateral at slot7, while collateral secondary has no successor check. |
| 13 | 516–552 | Expired slot7/index0, expiry/no-issuance, selected burn asset Y or N, checked single-CPT reduction, partial/full layouts, fee script. |
| 14 | 554–574 | Unresolved collateral slot4/index0, checked B(pairs) reduction must leave nonzero, successor0 and Y/N burns1/2, last fee script. |
| 15,16,17 | 576–628 | Full-cancellation primary checks RT sibling scripts but not their input commitments/no-issuance; those are companion checks. Dormant RT successors0/1 and Y/N burns2/3 match; secondary YES/NO run at indices1/2 and slots2/3. |

Selector L/R paths in the request match the entire dispatch at `698–746`, including the deeper final16/17 fork. No cross-input branch-equality condition is added. Unresolved outputs do not become another slot automatically at height E. Complete.

## C23: all seven canonical split predicates

Request lines 226–241 was compared to each canonical Go main function and each generated `.shl` body. Generated amount-only getters discard asset arms while demanding explicit u64 values. Addition/subtraction carry/borrow is discarded except the expressly checked fee helper; full128 comparisons correctly propagate subtraction borrow across both limbs.

| Predicate | Primary/generated evidence | Adversarial acceptance boundary |
| --- | --- | --- |
| Creation | `contracts/pool_creation.go:43–74`, `build/pool_creation.shl:10–43` | Output2 checks amount only; issuance identity, input index, scripts, creator output3 are not protected. Full128 square product and wrapping m+1 are specified. Zero deposits/m=0 can satisfy the ordinary relation. |
| A swap/add | `contracts/pool_a_swap.go:48–70`, generated14–49 | A self-script only; both output asset IDs; sibling input amount but no provenance/asset. F independently compiled. Three fee-helper high limbs and addition carry reject before full128 invariant. No direction or LP guard. |
| B swap/add | `contracts/pool_b_swap.go:47–69`, generated14–49 | Exact mirror, B self-script only and A sibling amount only. No A output script requirement. |
| A removal | `contracts/pool_a_remove.go:57–106`, generated16–58 | Strict n0<r0; both output assets; A script only; LP input3 asset only; supply/burn wrap; inclusive payout+1 upper product. Unused sibling reserve still has an explicit amount getter in generated source. No sibling authentication or LP increase condition. |
| B removal | `contracts/pool_b_remove.go:56–105`, generated16–58 | Same B-specific guard and self-script, input3 LP asset-only check, wrapping and inclusive rounding. |
| LP add | `contracts/lp_reserve_add.go:51–105`, generated11–62 | Strict LP decrease, output LP asset/self-script, wrapping supply/deposits, strict deposit upper bound and inclusive LP mint upper bound. No pool asset/script/increase checks. Both old reserves zero force impossible strict0<0. |
| LP remove | `contracts/lp_reserve_remove.go:44–72`, generated9–27 | Strict LP increase, LP output asset/script, explicit user LP amount at input3 with b<=u. No premint cap or payout/reserve checks; return-to-reserve is not burn destruction. |

Rounding interpretation is accurate: `q*den<=num<=(q+1)*den` permits floor and floor-minus-one only at an integral ratio; it does not permit ceil at a nonintegral ratio. Strict deposit ratio upper bound gives floor in the ordinary domain. Request supplies wrapping exceptions at +1 and supply/deposit differences, not misleading universal floor claims.

Host leaf version0xBE, CMR-as-script, fixed key, single creation leaf, and paired swap/remove leaves are confirmed by `pkg/taproot/taproot.go:18–23,59–76,79–125`. L=2e15 is configured by `pkg/pool/config.go:14`, rather than the source placeholder zero. Host swap/add/remove arrangements and wrapping math are context, not newly enforced covenant predicates; `pkg/pool/state.go:118–144` confirms big.Int swap versus u64 add/removal products, including zero-rate fallback. The request clearly identifies missing sibling-input checks even when honest transactions normally spend actual companions. Complete.

## C24: detailed hash/proof reconstruction

All reachable verifier modules were read: `types.simf`, `utils.simf`, `templates/array_map.simf`, `templates/assert_arrays.simf`, `shrincs/shrincs.simf`, `shrincs/unbalanced_xmss.simf`, and `sphincs/{sphincs,sphincs_wots_tw,sphincs_xmss,fors}.simf`. The array-map macros preserve first-half then second-half iteration and thread the mutable index/checksum context; the unused array-assert definitions add no verifier conditions. Request lines 245–333 supplies the full algorithm rather than relying on the deployment article.

- **Types/order:** `types.simf:21–55` agrees with five forest parts grouped 4+1, 64 chain values, 22-node forest paths, two 12-node tree layers, bounded stateful list 0–511, u32 stateful index, Left/Right selection, and supplied unselected root/message digest. No transaction digest derivation or state-management check is added.
- **Address/encoding/prefix:** `utils.simf:5–33,40–42` packs the exact32-byte address, keeps the high128 hash bits, and applies standard SHA padding. `shrincs.simf:12` precompresses seed16 plus48 real zero bytes: all addressed hashes with that midstate correspond to P plus the stated transcript, not just seed16.
- **One-time chains:** `sphincs_wots_tw.simf:13–56` extracts four digits per big-endian byte, hashes3-d times starting at digit d, and accumulates the actual digit sum. Maximum sum192 means its u8 addition cannot wrap into140. Digit 3 does zero hashes. No checksum chains/complement digits are omitted accidentally. Leaf hashing of64 endpoints uses `sphincs_xmss.simf:7–12`; P64+address32+endpoints1024 totals1120 bytes/8960 bits, matching its terminal length.
- **Stateful:** `unbalanced_xmss.simf:22–41` gives D0 over address/R/seed/root/message128bytes and D1 over address/seed/D0/counter68bytes. Domains4,3,0,1 match. Initial height1/right at q=207, otherwise wrapping207-q/left; fold then hashes at that height and always switches to right while incrementing. `7–19` does not add q<=207 or length consistency. Empty list returns the leaf. Request retains these unusual rules.
- **Stateless digest/index:** `sphincs.simf:40–50` hashes the full F with domain14, extracts B at bits96–127, then native left4/right8 yielding24-bit z. Request's exact discarded-nibble rule, q low12/T high12, and forest tree address z match. `fors.simf:23–29,52–60` extracts the six22-bit groups at shifts234-22j, asserts i_5=0, but maps only five supplied parts and hashes only their five roots. No sixth empty/root is inserted.
- **Forest paths:** `fors.simf:8–20,35–45` uses j in word1, current index in leaf word3, divides before node hashing, and heights1–22 in domain7. Root compression domain8 has P64+address32+roots80=176bytes/1408bits, matching source.
- **Two-layer tree:** `sphincs_xmss.simf:34–43` ignores each WOTS randomness and hashes domain13/address/seed/M/counter before chains10/leaf11, with digit sum140. Nodes domain12 use divided index and height1–12. `sphincs.simf:16–30` advances next key index to old tree/index and next tree to old tree>>12; with extracted T12 the upper layer has q=T, tree0, layer1. No independent expected-root comparisons occur.
- **Composite:** `shrincs.simf:14–25` orders selected root left in stateful, right in stateless and hashes domain16 with P and both roots before high128 expected-root equality. The supplied unused root is not fixed deployment state. No randomness validation or signer-state tracking is implicit.

After this independent derivation, the existing Python fixture model was loaded without executing its file-writing main, and both upstream reference witnesses reconstructed the expected root `0f8fbe02641f3479bd3131c0d5253926` with acceptance true. This is secondary confirmation of ordinary-SHA transcript compatibility; it is not the basis of the static verdict or a Simplicity execution equivalence claim.

## Findings and limits

Major findings: **0**. Minor findings: **0**. All 24 cases were inspected before giving this verdict. Deliberate bugs/omissions, zero-denominator results, wrapping arithmetic, independently selected companion branches, and omitted payouts/signatures remain part of the benchmark acceptance targets. No upstream security/economic fix is recommended as a prompt correction.

This pass does not compile 24 new contracts, rerun historical worker benchmarks, certify costs/ledger inclusion, prove equivalence over all inputs, or establish practical positive witnesses for collision/fixed-point challenges. It checks whether the supplied anonymous request and available native environment specify the pinned acceptance predicate sufficiently for a future recreation. Within that scope, no further correction is required by this reviewer.
