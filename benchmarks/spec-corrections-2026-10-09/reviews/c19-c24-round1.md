# Independent adversarial review: C19–C24, round 1

Result: **0 MAJOR findings; 0 MINOR findings** in the final assembled candidate inspected at the end of this review. All six cases reviewed. The review began from drafts and independently traced the pinned source; the final candidate includes the author/root corrections for zero-denominator semantics, native point notation, anonymous C23 role names, and host arithmetic qualifications. Those superseded draft ambiguities are not remaining findings.

Reviewed candidate: `corrected/anonymized-contract-recreation-set.md`, sections C19–C24, with its shared conventions. No draft, candidate, parent mapping, or upstream file was edited by this reviewer. This report is a semantic source review, with independent scalar/hash verification for C24; it does not claim that a newly recreated benchmark implementation was compiled or exhaustively executed.

## Pins and primary source coverage

| Case | Verified upstream HEAD | Primary files independently inspected |
|---|---|---|
| C19–C20 | `86ca1c0278346e5d70d5ebe4c1813bffd50ce562` | `simplicity-contracts-spec-audit/crates/contracts/simf/options.simf`, `option_offer.simf`; generated options artifact and Rust program wiring |
| C21 | `e83492e7d7ba4f97f5c3bf657bb4dd8fe99c9b17` | `simplicity-lending-spec-audit/crates/contracts/simf/lending.simf`; lending `params.rs` and `core.rs` |
| C22 | `682f446b7c98bf1e59afbd4c8929d56082822a1e` | `deadcat-spec-audit/src-tauri/crates/deadcat-sdk/contract/prediction_market.simf`, prediction-market contract wiring |
| C23 | `581a61fb362b30b8dcfbe30a0461df7b1ca86189` | All seven canonical `anchor-spec-audit/build/*.shl` predicates named in the private mapping; `pkg/taproot/taproot.go`, pool `config.go`/`state.go`, transaction builders and host parameter wiring |
| C24 | `9d3791a2331928d6596abf922c5125ffec58aeeb` | `shrincs-validation/types.simf`, `utils.simf`, `shrincs/shrincs.simf`, `shrincs/unbalanced_xmss.simf`, all four `sphincs/*.simf` modules, array-map template, entry point and both supplied signature examples |

Native arithmetic was checked directly in cached `simplicity-sys-0.7.0/depend/simplicity/jets.c`, DIV_MOD/DIVIDE implementations near lines 989–1016: denominator zero succeeds with `(0,x)` for divmod and `0` for divide. This confirms the revised C19/C20/C21 descriptions rather than assuming division failure or an all-ones quotient.

## C19: all five branches and shared helpers

Independently traced funding, cancellation, exercise, settlement, expiry and nested selector against `options.simf` (helpers through line 228, branches beginning 229/271/300/331/357, selector 380). Checked explicit-vs-confidential asset/value variants, both independent input/output blinding-factor pairs, native hash-to-curve/generate/scale operations, decompression/normalization failures, and sign-insensitive y comparison. Checked all script equalities, current-index checks, issuance amount reads, ratio arithmetic and burns.

The final candidate correctly retains these source quirks:

- Withdrawal helpers require explicit input asset and amount but discard the input asset ID; no-change requires only amount equality and no protected change output. Change subtraction is checked, and zero change is admitted.
- Funding reads equal issuance quantities and covenants a new collateral output, without reading an old collateral balance, matching issuance identities/entropy, or requiring a settlement transfer.
- Cancellation burns both outcomes at the flag-selected output indices but never reads supposed token input positions.
- Exercise/settlement use only the lower-bound `check_lock_time(START_TIME)`; expiry uses `EXPIRY_TIME`; no upper bound or cancellation time restriction is invented.
- Burn is any outer `Some` from `output_null_datum(index,0)`, including inner `None`, not a fixed payload.
- A zero per-contract denominator only admits numerator zero and quantity zero under exact divmod. No extra quantity-positivity rejection appears.

Counterexample classes considered: differently identified explicit input assets with correct amounts, confidential amount on an explicitly read position, zero change, no-change payout omission, differing input/output confidential commitments, y-negated commitments, positive numerator with denominator zero, extra issuance fields, late exercise and cancellation without token-input inspection. The candidate distinguishes their acceptance as the source does.

## C20: all three branches

Traced the swap helper, signature helper, withdrawal, expiry and entry selector in `option_offer.simf`. Checked 128-bit premium multiplication with high-limb rejection, divmod settlement relation, paired reserve script equality, both flag layouts, exact explicit output asset/amount requirements and independent signature witness.

Swap does not compare either explicit input asset ID to the nominal collateral/premium assets, and it has neither signature nor time restriction. Withdrawal checks only current index 0, full explicit settlement preservation and user native-full-digest signature. Reclaim checks both nominal input assets, their full amounts, scripts and lower-bound time, but no ratio. Missing or confidential inspected positions reject; extra positions and arbitrary recipient scripts remain unconstrained. Denominator-zero handling in the final candidate is exact. No mismatch found.

## C21: all five branches, storage and every vault conditional

Read the entire `lending.simf`, especially storage lines 190–235, collateral validation 262, vault algorithm 275, partial/full repayments 376/431, liquidation 463, acceptance 492, cancellation 535 and selector 567. Verified state leaves are separate 32-byte zero-extended values, TapBranch nesting is `(current leaf, active flag)` first and debt second, and the fixed NUMS key/tweak/P2TR script hashing is preserved.

Verified all NFT input/output positions, current indices, explicit asset/value reads, pending/active scripts, principal destination, lack of borrower/lender signatures and lack of acceptance expiry. Vault checks correctly distinguish first payment, later lender update, later active protocol update, and the complete absence of protocol checks after its reconstructed fee is final. Input vault amounts are not compared to historical entitlement.

Arithmetic coverage includes high64 product rejection before division, checked debt/collateral/vault additions and subtraction, `d>T` rejection, zero total debt, zero full repayment, independent installment floors, interest-first allocation, fixed 1000bps protocol share, finalization equality and finalized protocol skip. A concrete rounding class is `T=10,C=6`, followed by two repayments of 1: each releases `floor(1*6/10)=0`, while the next validation reconstructs `floor(2*6/10)=1`; the candidate explicitly retains the resulting inconsistency. Host mismatch after `T=10,C=6` and a prior payment of 4: debt 6/collateral 4 with next payment 3 gives predicate release 1 but host release 2. The final candidate describes the distinction rather than repairing it.

Host `params.rs` confirms borrower-NFT principal authorization, lender-NFT keeper, and separately configured protocol keeper are derived-script concerns, not direct extra lending checks. No mismatch found.

## C22: all 17 paths, eight slots and commitment conventions

Read every prediction-market helper and path, not merely the primary lifecycle branches. Verified selector paths, entry slot/current-script assertion, 12 padding equalities, full u256 blinding factors, oracle outcome/signature and burn quantity witnesses. Verified native point construction and the exact quadratic-residue-style parity expression `is_none(fe_square_root(y))`, which differs materially from C19 y-sign insensitivity.

Path-by-path coverage:

| Paths | Source function starts | Checked scope |
|---|---|---|
| 1–2 | 274, 305 | Initial issuance primary and NO companion, dormant-to-unresolved scripts, amount reads, fee at5, omitted outputs3/4 checks |
| 3–5 | 316, 352, 363 | Subsequent issuance primary and both companions, checked collateral accumulation, collateral companion no-issuance and script-only successor |
| 6–8 | 374, 407, 418 | Oracle primary and companions, oracle bound only in primary, RT burns, no-issuance scopes, collateral companion lacks successor check |
| 9 | 430 | Both winner slots, checked `2*CPT*n`, partial/complete burn positions and last fee script |
| 10–12 | 470, 491, 503 | All expiry companions independently height-gated, RT burns, terminal slot7 transition only in primary |
| 13 | 516 | Slot7, outcome asset membership, `CPT*n`, partial/complete layouts and time/issuance checks |
| 14–17 | 554, 576, 606, 618 | Partial cancellation nonzero change, full cancellation output RT checks, companions relocated to indices1/2, dormant successors and distinct no-issuance scopes |

Considered zero mint/burn amounts, zero CPT, overflow in inner `2*CPT` even when n=0, subtraction borrow, empty output list, extra issuance on unchecked inputs, wrong-slot/wrong-index witnesses, absent or confidential collateral amount, explicit RT alternatives, incorrect commitment parity, mutated oracle outcome, companion paths without primary checks, arbitrary padding values satisfying pairs, post-expiry issuance/oracle actions and absence of cross-input witness matching. The final table matches the source's per-input predicate rather than adding protocol-wide checks.

## C23: all seven canonical generated predicates

Independently read each generated SHL program and followed two-limb subtraction comparisons to their 128-bit inequalities. Canonical split chosen by the task is preserved; legacy monolithic A/B files were not substituted.

Checked creation full128 square-root bounds, wrapped `m+1` and `L-m`, explicit output assets0/1 but amount-only output2, issuance quantity-only condition and absent destination/index checks. Checked both fee helpers' three high-limb checks, adjusted-sum carry check and final full128 products. Checked both reserve removals' own-script and strict own-decrease conditions, LP-asset-only input3 check, wrapped supply/LP difference, sibling amount reads and inclusive endpoint inequalities. Checked LP add's strict reserve decrease, wrapped deposit differences, strict deposit ratio upper endpoint and inclusive minted-share endpoint. Checked LP removal's strict reserve increase, asset/amount input3 and `returned<=user amount` without a premint cap.

Boundary classes considered: `m=0`, `m=2^64-1`, zero old reserves, low-limb fee arithmetic overflow, products exceeding u64 but fitting u128 outside the fee helper, LP reserve above premint, wrapped deposit decreases, LP-return decreases in reserve-removal predicates, sibling confidential assets with explicit amounts, arbitrary sibling scripts/current index, and rounding endpoints. For inclusive bounds, denominator100/numerator1000 permits q=9 or10; numerator1050 permits q=10 and rejects q=11. The candidate correctly excludes nonintegral ceil and retains the integral floor-minus-one option. Both-zero reserves reject LP add because its strict deposit upper bound becomes `0<0`.

Host wiring confirms leaf version0xBE, fixed NUMS key, canonical dual-leaf scripts, 2e15 premint and default positions. Final candidate correctly qualifies creation/add/removal helpers' wrapping u64 products and arbitrary-width swap calculations, including zero-fee-parameter fallback. The LP-add generated code uses pool input position constants for matching output reads; under the requested default positions this is exactly outputs0/1 as stated. No acceptance mismatch found for the requested instance.

## C24: both modes and independent hash calculation

Traced all imported verifier modules and helper byte layouts. Verified `P` is the compressed 64-byte block seed followed by 48 zeros, not a padded 16-byte seed; all truncations retain the high128 bits. Checked address widths/order, type domains, SHA message lengths (112-byte chains, 1120-byte leaf compression, 128-byte branch/root hashing, 68-byte counter digest and 176-byte five-root forest compression), both message digest derivations and exact 64-digit sum140 without extra checksum chains.

Stateful coverage: q=207 special initial orientation/height; q<207 and q>207 wrapped height; orientation becomes right after every sibling; no key-range/path-length consistency condition; empty through511-entry bounded list; full u32 counter; message provided by proof. Stateless coverage: six 22-bit extracted indices with the sixth asserted zero but only five roots; B/z nibble truncation; FORS domain and part index vs per-tree leaf index; parity before parent-index division; two 12-node layers; ignored per-layer randomness; upper q from initial tree address, layer1/tree0; no intermediate expected-root comparisons; mode-dependent final root ordering.

A separately written Python scalar implementation of the candidate equations, using only `hashlib.sha256`, reconstructed both supplied pinned example proofs without invoking or importing an author checker:

- Stateful: q=1, path length1; counter digest `f4ad5ff7a7fbb7adbe8b2efb7f79dbdf`; composite root `0f8fbe02641f3479bd3131c0d5253926` equals the supplied expected root.
- Stateless: forest indices `[3404207,3746644,3499494,206636,3170447,0]`; initial q/tree `[1919,2531]`; the same composite root `0f8fbe02641f3479bd3131c0d5253926` equals expected.

No additional signer state, transaction digest derivation, signature randomness validation, conventional SPHINCS sixth root, standard balanced-XMSS range check, or full256 composite-root comparison was introduced. No mismatch found.

## Findings and disposition

**MAJOR: none. MINOR: none.** The final candidate is sufficiently self-contained under its explicitly named native Elements/Simplicity jets to reconstruct the inspected acceptance predicates without a repository lookup. This review does not establish economic security of the original contracts or full-ledger success of every isolated predicate example, and deliberately does not strengthen their checks.
