# Anonymized contract recreation set

These are ordered from easiest to hardest to recreate. IDs are stable. Each request specifies the acceptance predicate of the selected implementation. Stated constants identify the benchmark instance; explicitly configurable deployment parameters remain parameters. Preserve the stated behavior, including unusual omissions and rounding, rather than strengthening the economic policy. Build and test the actual contract with the supplied local skill and CLIs.

## Shared conventions

- Target the Elements/Simplicity transaction environment. Deployment parameters are fixed when constructing the program; witnesses are spender data. Transaction fields and native environment hashes must come from the environment, not from witness assertions. Reject missing required fields or failed native operations. Equivalent role/witness names are allowed; compare acceptance under ABI adaptation, not identical compiled bytes or interchangeable signatures between different program commitments.
- Ordinary spend signatures are 64-byte BIP340 Schnorr signatures over native `jet::sig_all_hash()` with a 32-byte x-only secp256k1 public key. This means the native full-signature digest, not a hash of arbitrary serialized transaction bytes. Report/custom signatures use the exact messages stated below.
- `H` means ordinary SHA-256; `||` means byte concatenation. `BE32`, `BE64` and other explicitly sized integer encodings use unsigned big-endian bytes. Hashes and asset IDs retain their native 32-byte order. All named `*_hash` primitives below mean the exact native jet values, not an invented flattened transcript. `G` is `genesis_block_hash`, `E` is `tap_env_hash`, `i` is `current_index`, `V` is `version`, and `L` is raw `lock_time`. `E` commits to the executing leaf, tap path and internal key.
- `inputs_hash` commits to outpoints/pegin domains, sequences and annexes; `input_utxos_hash` commits to asset/value and script data of all spent outputs. Neither is an issuance commitment. `input_hash(i)` binds that input's outpoint/pegin domain, sequence and annex. `input_utxo_hash(i)` binds its asset/value and script. `output_hash(i)` includes asset/value, nonce, script and range-proof data, excluding surjection proofs. `outputs_hash` aggregates those output fields; `output_scripts_hash` aggregates only scripts. `issuances_hash` covers every input's issuance data, including absence markers; adding an input can change it even with no issuance. `output_surjection_proofs_hash` is separate.
- Effective absolute lock height is raw lock time if it is below `500000000` and at least one input sequence is nonfinal; otherwise it is zero. Effective absolute lock time is raw lock time if it is at least `500000000` and at least one input sequence is nonfinal; otherwise it is zero. Height/time requirements below are lower-bound comparisons on these effective transaction values. They do not inspect the current chain tip or clock. Node inclusion/finality is separate from contract execution. A lower bound of zero does not imply an additional nonfinal or domain check.
- For C05/C07 only, aggregate relative block distance is zero for version below 2; otherwise it is the maximum low-16-bit distance among all inputs whose sequence has bit31 clear and bit22 clear, or zero if none qualify. Another input may satisfy this check. C09 explicitly uses the current input instead.
- Sample fixed keys are `A=79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798`, `B=c6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5`, `C=f9308a019258c31049344f85f89d5229b531c845836f99b08601f113bce036f9`. Use these literals where assigned. A generic template may be instantiated with them, but a different deployment is not the requested instance.
- Do not add signatures, time limits, exact input/output counts, payout destinations, asset checks or fee policies unless the particular request states them. Other inputs execute their own programs and the transaction must separately satisfy ledger consensus. Passing this predicate alone is not proof of the full protocol's economic guarantees.

## C01

I want a single-key authorization contract. It has one deployment public-key parameter; instantiate the benchmark example with key A. Accept exactly when that key's witness signature verifies over the native full-signature digest. There is no alternate path.

## C02

I want single-key authorization with only the expected key hash stored. The witness reveals a 32-byte x-only public key and a signature. Hash exactly those 32 raw key bytes with SHA-256 and require `132f39a98c31baaddba6525f5d43f2954472097fa15265f45130bfdb70e51def`. Then verify the revealed key's signature over the native full-signature digest. The expected hash is fixed, not spender supplied.

## C03

I want a shared account with fixed keys A, B and C. The witness has three optional signature slots in that order. Verify every present signature against its assigned key and the native full-signature digest, then require exactly two present signatures. Zero, one or three present signatures reject; two valid signatures plus an invalid third also reject.

## C04

I want a transfer with sender A and recipient B. Always require the sender signature. The witness selects cooperation by supplying a recipient signature, or recovery by omitting it. Cooperation requires both signatures and has no time restriction. Recovery requires the sender signature and effective transaction lock height at least `1000`. Cooperation remains available after that lower bound.

## C05

I want an escrow with sender A, recipient B and escrow C, and an explicit choice of two paths. Cooperation takes three optional signature slots in that order, verifies every supplied signature, and requires exactly two; it has no time restriction. Recovery takes only a sender signature and requires aggregate relative block distance at least `1000`. Reproduce the aggregate check from the shared conventions: the qualifying sequence may belong to another input, and no current-input age check is imposed. The escrow key has no unilateral path.

## C06

I want a secret-based transfer with recipient A and sender B. Choose either completion, with a 32-byte preimage and recipient signature, or cancellation, with a sender signature. Completion requires SHA-256 of those 32 bytes to equal `66687aadf862bd776c8fc18b8e9f8e20089714856ee233b3902a591d0d5f2925` and verifies the recipient signature. It has no time cutoff. Cancellation verifies the sender signature and requires effective transaction lock height at least `1000`.

## C07

I want a vault with hot key A and cold key B. Choose hot spending with a hot signature and aggregate relative block distance at least `1000`, or cold spending with a cold signature and no time check. Reproduce C05's aggregate distance behavior. There are no explicit output, sweep-destination or amount constraints beyond the signature commitment.

## C08

I want an oracle-gated holding vault with oracle A and owner B. The witness supplies unsigned 32-bit height and price and both signatures. Require report height at least `1000`, effective transaction lock height at least the report height, and report price at least `100000`. Equality of transaction and report heights is not required. Verify the oracle signature over `H(BE32(report_height) || BE32(report_price))`, exactly eight message-preimage bytes, and the owner's signature over the native full-signature digest.

## C09

I want a will-like vault with three action choices: inheritance with key A, unrestricted cold spending with key B, and refresh with hot key C. Each chosen action supplies its assigned full-digest signature.

- Inheritance additionally requires transaction version at least 2, current-input sequence bit31 clear, bit22 clear, and its low16 bits at least `25920`. Do not use an aggregate relative-distance check.
- Cold spending has no further constraint.
- Refresh requires exactly two outputs. Output0's script hash equals the current spent output's script hash. Output1 must satisfy native `output_is_fee`: an empty script with explicit asset and value. Do not additionally preserve output0's asset or amount, cap the fee, or fix a fee asset. The unchanged script is the only covenant-state equality check.

## C10

I want a cryptographic challenge with two witness values of exactly 32 bytes each. Accept precisely when the values differ and SHA-256 of each raw 32-byte string is identical. No signature or other transaction constraint is imposed. No practical successful witness is known.

## C11

I want a cryptographic challenge with one witness value of exactly 32 bytes. Accept precisely when SHA-256 of its raw 32 bytes equals the value. No signature or other transaction constraint is imposed. No practical successful witness is known.

## C12

I want a fixed transaction-structure commitment. Read all components from the transaction environment and require:

`H(BE32(V) || BE32(L) || input_script_sigs_hash || BE32(num_inputs) || input_sequences_hash || BE32(num_outputs) || outputs_hash || BE32(i)) = ae3d019b30529c6044d2b3d7ee2e0ee5db51a7f05ed5db8f089cd5d455f1fc5d`.

There is no spender-provided substitute for those environment fields and no signature witness. Each named hash occupies 32 bytes.

## C13

I want a custom signed transaction with a time-dependent fee ceiling. Use fixed key `9bef8d556d80e43ae7e0becb3a7e6838b95defe45896ed6075bb9035d06c9964` and one signature witness.

- Require output0 to exist. Set `T = H(BE32(V) || inputs_hash || output_hash(0) || output_scripts_hash || input_utxos_hash)` and verify the signature over `H(G || T || E || BE32(i))`. Each hash is 32 bytes. Genesis occurs once here.
- Obtain `t` from effective absolute transaction lock time. Compute unsigned 32-bit `elapsed = t - 1734967235`, rejecting borrow, then unsigned 64-bit `ceiling = 1000 + elapsed`, rejecting overflow. Require native `total_fee` for asset `0000000000000000000000000000000000000000000000000000000000000000` to be strictly less than `ceiling`. Fees in other assets are not included in this ceiling.
- The signature omits lock time. Beyond output0 it commits only to output scripts, allowing other output amounts, assets, nonces and proofs to change subject to ledger validity. Do not add a rule permitting only decreasing change, a fixed output count, or an extra issuance/surjection commitment. The fee bound and this exact digest are the acceptance rules.

## C14

I want a custom signature with fixed key A and one signature witness. Set common prefix `P = G || G || BE32(V) || BE32(L) || E`. Verify over:

`H(P || input_hash(i) || input_utxo_hash(i) || outputs_hash || issuances_hash || output_surjection_proofs_hash)`.

No explicit current-index bytes or other-input identity hash are added. Nevertheless the all-input issuance hash includes absence markers, so adding an otherwise ordinary input can invalidate the signature. Do not promise unconditional input addition or omit that commitment.

## C15

I want the same fixed-key-A signature scheme with current outpoint omitted. Let `P = G || G || BE32(V) || BE32(L) || E` and encode current annex as `00` when absent or `01 || current_annex_hash` when present. Verify over:

`H(P || BE32(current_sequence) || annex_encoding || input_utxo_hash(i) || outputs_hash || issuances_hash || output_surjection_proofs_hash)`.

No outpoint or explicit current-index bytes are included. Reuse is conditional on all retained commitments being equal, including issuance data and execution environment.

## C16

I want fixed key A to sign an even smaller current-input commitment. With the same prefix and annex encoding as C15, verify its witness signature over:

`H(P || BE32(current_sequence) || annex_encoding || outputs_hash || issuances_hash || output_surjection_proofs_hash)`.

Omit the current input's outpoint and UTXO hash entirely, and add no current-index bytes or other-input identity hash. The tap environment remains committed; omitting the UTXO script does not allow arbitrary changes to the executing program, path or internal key. Reuse with changed spent asset/value/script is allowed only when every retained commitment remains equal.

## C17

I want fixed key A to authorize inputs without authorizing outputs. With `P = G || G || BE32(V) || BE32(L) || E`, verify its witness signature over:

`H(P || inputs_hash || input_utxos_hash || BE32(i))`.

Do not add output, issuance or output-surjection commitments. Every input's identity, sequence, annex and UTXO data is retained through the two input hashes.

## C18

I want fixed key A to authorize all inputs and only the output at the current input index. Require that output to exist. With `P = G || G || BE32(V) || BE32(L) || E`, verify its witness signature over:

`H(P || inputs_hash || input_utxos_hash || output_hash(i) || BE32(i))`.

Add no other-output, issuance or output-surjection commitment. The indexed output uses the native output hash, including nonce and range proof as well as asset/value and script.

## C19

Recreate a five-branch collateral-backed option covenant with the precise transaction checks below. All indices are zero-based. Asset IDs and script hashes are 32 bytes; monetary quantities are unsigned 64-bit values. Reading an explicit asset/amount rejects confidential values and missing positions. Do not add signatures, exact transaction counts, payout destinations, expiry cutoffs, or asset checks beyond those specified.

- Immutable parameters: `START_TIME:u32`, `EXPIRY_TIME:u32`, collateral and settlement asset IDs, option and grantor asset IDs, **option and grantor** reissuance-token IDs, `COLLATERAL_PER_CONTRACT:u64`, and `SETTLEMENT_PER_CONTRACT:u64`. The reissuance IDs are for the option/grantor assets, not the collateral/settlement assets. No ordering or positivity checks on these parameters are part of this predicate.
- `exact_ratio(a,b,n)` means execute unsigned 64-bit `div_mod_64(a,b)` and require quotient `n` and remainder zero. For b>0 this is ordinary quotient/remainder; for b=0 the native jet successfully returns `(0,a)`, so this relation passes precisely when a=0 and n=0. Do not replace this with unbounded multiplication or a denominator-positivity check. No branch separately requires a positive contract quantity.
- A burn output is an output for which `output_null_datum(index,0)` returns `Some`, including a `Some(None)` entry. It is not a requirement for one particular OP_RETURN payload.
- The shared withdrawal helper reads an **explicit** input asset and amount at input 0 and requires execution at current input index 0. It does **not** compare the input asset ID to the nominal withdrawn asset. With change flag true, output 0 must have the same script hash as input 0 and the configured nominal asset with amount `input_amount - withdrawn_amount`, rejecting subtraction borrow. Zero change is allowed. With change false, require `withdrawn_amount == input_amount`; there is no corresponding protected change-output requirement. Released collateral/settlement destinations and explicit payout outputs are unconstrained in the branches using this helper.
- Reissuance positions accept either explicit asset ID and explicit amount one, or confidential asset and confidential value commitments verified using witness asset/value blinding factors. For confidential asset construct `A=jet::gej_add((jet::hash_to_curve(token_id),1),jet::generate(abf))`; the pair `(affine_point,1)` embeds the native hash-to-curve point in Jacobian coordinates. For confidential value construct `V=jet::gej_add(jet::scale(1,A),jet::generate(vbf))`. Use the native secp256k1 `generate` and `scale` jets on the full u256 witnesses, including their native scalar interpretation; do not treat `hash_to_curve` as ordinary SHA256 or use the network genesis hash as an elliptic-curve basepoint. Decompress actual commitments and require successful `gej_normalize` of constructed points; require equal x coordinates and actual y equal to constructed y **or its native field negation**. Preserve this sign-insensitive comparison. Input/output blinding factors are independent, so input and output commitments need not be identical.

The branch selector is `Either<Either<Funding,Either<Exercise,Settlement>>,Either<Expiry,Cancellation>>`. Funding witness is `(expected_settlement_amount, input_option_abf, input_option_vbf, input_grantor_abf, input_grantor_vbf, output_option_abf, output_option_vbf, output_grantor_abf, output_grantor_vbf)`. Exercise witness is `(change:bool,n:u64,collateral:u64,settlement:u64)`; the other three nonfunding witnesses are `(change:bool,n:u64,withdrawal:u64)`.

1. **Funding:** current input index must be 0 or 1. Verify input/output 0 as one option reissuance token and input/output 1 as one grantor reissuance token. Require script(input 0)=script(output 0), script(input 1)=script(output 1), script(output 0)=script(output 1), and script(output 2)=script(output 0). Read explicit issuance asset amounts at inputs 0 and 1; both must equal `n`. Output 2 is explicit collateral with quantity `c`, `exact_ratio(c,COLLATERAL_PER_CONTRACT,n)` holds, and `exact_ratio(expected_settlement_amount,SETTLEMENT_PER_CONTRACT,n)` holds. Output 3 contains explicit option asset amount `n`; output 4 contains explicit grantor asset amount `n`; their scripts are unconstrained. The settlement quantity is only a witness arithmetic check: no funding settlement input/output is required. This locks a new collateral UTXO and does not consume or add an older collateral balance. There are no issuance entropy/asset-ID/no-other-issuance checks in this branch.
2. **Cancellation:** use the withdrawal helper for nominal collateral and witness amount `c`; require `exact_ratio(c,COLLATERAL_PER_CONTRACT,n)`. With change true, outputs 1 and 2 burn explicit option and grantor assets, each amount `n`; with change false, those burns occupy outputs 0 and 1. Input token positions, quantities, and scripts are not explicitly inspected by this branch. No time condition applies.
3. **Exercise:** require the time-lock jet `check_lock_time(START_TIME)` (a transaction inclusion lower bound, not a current-time oracle or upper deadline). Use the withdrawal helper for nominal collateral `c`, and require `exact_ratio(c,COLLATERAL_PER_CONTRACT,n)` and `exact_ratio(s,SETTLEMENT_PER_CONTRACT,n)`. With change true, output 1 burns option asset amount `n` and output 2 is explicit settlement asset amount `s` at input 0's script. With change false these occupy outputs 0 and 1. No upper expiry check applies.
4. **Settlement claim:** require `check_lock_time(START_TIME)`; use the withdrawal helper for nominal settlement amount `s`; require `exact_ratio(s,SETTLEMENT_PER_CONTRACT,n)`. Burn explicit grantor asset amount `n` at output 1 with change, output 0 without change. No upper expiry check applies.
5. **Expiry reclaim:** require `check_lock_time(EXPIRY_TIME)`; use the withdrawal helper for nominal collateral `c`; require `exact_ratio(c,COLLATERAL_PER_CONTRACT,n)`. Burn explicit grantor asset amount `n` at output 1 with change, output 0 without change.

Host construction establishes the shared covenant scripts and issuance identities and obtains external funds/token inputs. A transaction spending both reissuance positions executes both input predicates; no predicate binds another input's branch witness to its own. The covenant has no serialized aggregate collateral/settlement balance. Unspecified inputs, outputs, fees, issuances, and recipients remain governed only by the other input programs and transaction consensus.

## C20

Recreate a three-branch collateral-plus-premium offer covenant. Parameters are collateral, premium, and settlement asset IDs, `COLLATERAL_PER_CONTRACT:u64` (an integer settlement-per-collateral multiplier), `PREMIUM_PER_COLLATERAL:u64`, `EXPIRY_TIME:u32`, and a 32-byte x-only user public key. No positivity, rate, asset-distinctness, or time-ordering checks are added. The reserves share one script; settlement accumulates as separate UTXOs rather than one serialized balance.

- All asset/amount pairs inspected below must be explicit; missing positions reject. Scripts are SHA256 script hashes. Amount addition/subtraction and multiplication have the exact rules below.
- Selector is `Either<(collateral_to_exchange:u64,change:bool),Either<(),()>>`, choosing swap, settlement withdrawal, or expiry reclaim. There is also a separate 64-byte `USER_SIGHASH_ALL` signature witness. Read it independently of selector; verify it only for withdrawal/reclaim. Signature verification is BIP340 under the configured user key over the transaction's `sig_all_hash` jet.
- **Swap:** current input index is 0 or 1. Input 1 must have the same script as input 0. Read explicit input amounts `c_available` and `p_available`, but **do not compare their input asset IDs** to collateral/premium. For exchange amount `c`, calculate `p=c*PREMIUM_PER_COLLATERAL` as a 128-bit product and reject unless the high 64-bit limb is zero. A single change flag controls both reserves. With change, output 0 must have input 0's script, configured collateral asset and `c_available-c`; output 1 must have input 1's script, configured premium asset and `p_available-p`. Both subtractions reject borrow; zero changes are allowed. Without change require `c==c_available` and `p==p_available` without requiring reserve change outputs. With change, outputs 2/3/4 are settlement/collateral/premium; without change they are 0/1/2. The settlement output has input 0's script and explicit settlement quantity `s`, and unsigned `div_mod_64(s,COLLATERAL_PER_CONTRACT)` must yield `(c,0)`. For a zero multiplier the native jet returns `(0,s)` successfully, so this check requires c=0 and s=0; do not add division-zero rejection. Collateral/premium recipient outputs must have configured assets and quantities `c,p`; their scripts are unconstrained. Do not require a signature or any lower/upper time restriction for swaps, including after expiry.
- **Settlement withdrawal:** current input index is 0; input 0 must be explicit settlement asset amount `s`. Verify user signature. Output 0 must be explicit settlement asset amount `s`, at any script. There is no change branch, no time check, and no requirement to consume every other settlement UTXO at this covenant.
- **Expiry reclaim:** require `check_lock_time(EXPIRY_TIME)`; current input index is 0 or 1; input 1's script equals input 0's. Input 0 is explicit configured collateral amount `c`; input 1 is explicit configured premium amount `p`. Verify user signature. Outputs 0 and 1 must carry those assets and full amounts `c,p`, with unconstrained scripts. No collateral/premium ratio check applies here.

Host creation funds collateral/premium UTXOs at the shared script. Each swap creates a new settlement UTXO; it does not read or merge prior settlement balances. Honest paired spends execute the corresponding branch at both reserve inputs, but the predicates do not explicitly compare their witnesses or bind another input's branch selection. Do not add exact input/output counts, miner-fee policy, issuance prohibitions, reserve provenance checks, or additional destination restrictions.

## C21

Recreate a stateful lending **spending predicate**, with the exact checks and arithmetic below. Authority uses transferable borrower/lender asset units, not fixed identity signatures. The standalone predicate takes configured asset IDs and script hashes; accompanying authorization/vault programs and host construction are separate components.

- Immutable parameters: collateral asset `CA`, original collateral `C:u64`, principal asset `PA`, original principal `P:u64`, interest basis points `R:u64`, expiration height `E:u32`, borrower NFT asset `BN`, lender NFT asset `LN`, principal-output script hash `PH`, active/finalized lender-vault script hashes `LA,LF`, and active/finalized protocol-fee-vault hashes `FA,FF`. Host derives `PH` for a principal payment authorized by one borrower NFT, derives lender vaults using one lender NFT as keeper, and derives protocol vaults using the configured protocol-keeper asset. The protocol-keeper asset is host configuration used in deriving hashes, not directly read by this lending predicate. No borrower/lender public-key signature is required here.
- All inspected assets/amounts are explicit. Checked u64 addition/subtraction rejects carry/borrow; index addition is checked u32. Define `M(x,y,z)` by multiplying x,y to u128, rejecting nonzero high64, then using unsigned `divide_64(low,z)`. For z>0 this returns floor(low/z); for z=0 the native jet successfully returns zero. Thus quotient fit alone is insufficient: the **product** must fit u64, but denominator zero does not itself reject. Define `I=M(P,R,10000)`, `T=checked_add(P,I)`, `Q(x)=M(x,1000,10000)`, and `U(x)=M(x,C,T)`. Protocol rate is fixed at 1000bps of interest; there is no configurable fee-share parameter or interest/rate cap.
- State consists of active flag `a:bool` and outstanding **total debt including original interest** `d:u64`. For each state field make a tapdata leaf by adding its zero-extended 32-byte unsigned big-endian representation to `tapdata_init()` and finalizing SHA256. Build `root=build_tapbranch(build_tapbranch(current_tapleaf_hash,leaf(a)),leaf(d))`. `build_tapbranch` has canonical lexicographic child ordering. Tweak fixed internal x-only key `50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0` with this root through `build_taptweak`; define `S(a,d)=SHA256(0x5120 || tweaked_x)`. Each branch verifies its input script against this computed state. No extra serialized balance or sequence number is used.
- Collateral validation at a state with debt `d` reads input collateral `c`, requires asset `CA`, computes `already_paid=checked_sub(T,d)` and requires `checked_add(c,U(already_paid))==C`. It does not instead calculate collateral from a current-debt/current-collateral ratio.
- A burn below means an output with `output_null_datum(index,0)=Some`; the output must explicitly preserve the specified NFT asset and amount from the named input. No fixed burn payload is required.

Selector is `Either<Either<(),()>,Either<Either<(d:u64,x:u64),d:u64>,d:u64>>`, choosing acceptance/cancellation, partial/full repayment, or liquidation.

1. **Acceptance:** current input index 0. Input/output 0 are collateral asset `CA`, quantity `C`, with scripts `S(false,T)` and `S(true,T)` respectively. Input 1/output 2 are explicit `LN` amount one; their scripts are unconstrained by this predicate. Output 1 is explicit `PA` amount `P` at `PH`. Acceptance preserves and unlocks an already existing lender NFT; it does not mint one. There is no expiration check, borrower-NFT input check, principal-funding-input check, or issuance check.
2. **Cancellation:** current input index 0; input 0 is `CA` amount `C` at `S(false,T)`. Input 1/output 0 burn `LN` amount one; input 2/output 1 burn `BN` amount one. No explicit collateral payout/destination, deadline, or signature is checked.
3. **Partial repayment:** current input index 1; input 1 is validated collateral at `S(true,d)`. Require `x>0` and `x<d`. Output 1 is `CA` amount `checked_sub(c,U(x))` at `S(true,checked_sub(d,x))`. Input 0/output 0 preserve `BN` amount one; scripts are unrestricted. Validate lender-vault input/output indices `(2,2)` and protocol-fee-vault indices `(3,3)` using the vault rules below. There is no time condition or explicit output paying the unlocked collateral.
4. **Full repayment:** current input index 1; validate input 1's collateral at `S(true,d)`. Input 0/output 0 burn `BN` amount one. Apply vault rules with repayment `x=d`, lender indices `(2,1)` and protocol indices `(3,2)`. Do not add a `d>0` check, a loan successor, or explicit collateral payout/destination. No time condition applies, including after expiration.
5. **Liquidation:** current input index 0, validate collateral at `S(true,d)`, and require `check_lock_height(E)`. Input 1/output 0 burn `LN` amount one. No explicit collateral payout/destination, borrower-NFT burn, vault update, or signature is checked. This lower-bound lock permits equality at the configured threshold under jet semantics; it is not a current-height oracle.

For each repayment, implement this vault algorithm exactly. Let `paid=checked_sub(T,d)`, `fee_paid=min(I,paid)`, `protocol_paid=Q(fee_paid)`, `fee_left=checked_sub(I,fee_paid)`, `fee_this=min(fee_left,x)`, `protocol_this=Q(fee_this)`, `protocol_total=checked_add(protocol_paid,protocol_this)`, and `lender_this=checked_sub(x,protocol_this)`. The lender successor script is `LF` iff `d==x`, otherwise `LA`. The protocol successor script is `FF` iff `protocol_total==Q(I)`, otherwise `FA`.

- If `paid==0`, create lender output `PA/lender_this` at the selected lender script and protocol output `PA/protocol_this` at the selected protocol script. Do not inspect vault inputs; zero-valued vault outputs are still required.
- If `paid>0`, the lender input must be `PA` at `LA`; successor amount is checked input amount plus `lender_this`, at the selected lender script. There is no check that its input amount equals a reconstructed cumulative lender entitlement.
- If `paid>0` and `protocol_paid<Q(I)`, the protocol input must be `PA` at `FA`; successor amount is checked input amount plus `protocol_this`, at the selected protocol script. If `protocol_paid>=Q(I)`, perform **no protocol-vault input/output checks** in this branch. Do not force a finalized protocol vault to be consumed or recreated.

Preserve installment rounding as written: the current installment's protocol share is floored independently and then added to the share reconstructed from cumulative earlier interest payments. Partial collateral is also released as `U(x)` per installment while later validation uses `U(T-d)` cumulatively. Floors need not compose: a sequence of locally accepted repayments can leave collateral inconsistent with the next validation. Do not repair this behavior by using cumulative differences or retaining all collateral.

Host creation constructs the pending collateral UTXO, publishes loan metadata, and locks the already created lender NFT under an accompanying authorization program; there is no creation branch in this spending predicate. The host repayment builder computes its partial collateral release as `floor(x*current_collateral/current_debt)`, which can differ from this predicate's `U(x)` after prior rounding. Recreate the predicate above, and identify that host mismatch rather than changing its checks. Exact transaction counts, all unspecified destinations, and miner fees are outside this predicate.

## C22

Recreate a binary collateral-backed prediction-market covenant with eight physical script slots and 17 spending branches. Parameters: 32-byte oracle x-only key, collateral asset `CA`, YES asset `Y`, NO asset `N`, YES/NO reissuance-token IDs `YR,NR`, `CPT:u64`, and expiry height `E:u32`. No positivity, asset-distinctness, or issuance/oracle upper-expiry checks are added.

For slot `s:u8`, create `slot_leaf=SHA256_final(tapdata_init() + bytes(0x01,s))`; combine it with the **current** tapleaf hash through canonical `build_tapbranch`, apply `build_taptweak` using internal key `50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0`, and define `S(s)=SHA256(0x5120 || tweaked_x)`. Slot assignments: 0 dormant YES RT; 1 dormant NO RT; 2 unresolved YES RT; 3 unresolved NO RT; 4 unresolved collateral; 5 resolved-YES collateral; 6 resolved-NO collateral; 7 expired collateral. At entry, witness `SLOT` must give `S(SLOT)==script(current_input)`. The branch additionally restricts the slot and current index as listed below. Economic states are not automatic height-based state changes.

Common checks and witnesses:

- Inspected collateral/outcome asset/amount pairs are explicit and missing positions reject. Reissuance positions require **confidential asset and confidential value**, committing to the named RT asset with amount one. Given full u256 witnesses `abf,vbf`, construct `A=jet::gej_ge_add(jet::generate(abf),jet::hash_to_curve(token_id))` and `V=jet::gej_add(A,jet::generate(vbf))`, using the native secp256k1 jets and their scalar interpretation. Here `hash_to_curve` is the jet's elliptic-curve mapping, not ordinary SHA256; `generate` uses the secp256k1 basepoint, not a network hash. Require successful `gej_normalize(A)` and `gej_normalize(V)`. For each stored commitment require stored x equal constructed x and stored parity equal `is_none(jet::fe_square_root(constructed_y))`. Preserve this precise parity convention rather than substituting the C19 sign-insensitive test. Separate input/output blinding factors are allowed.
- Safe multiply is u64×u64→u128 with high64 zero; safe addition/subtraction reject u64 carry/borrow. `B(n)=safe_multiply(n,safe_multiply(2,CPT))`; expired redemption uses `safe_multiply(n,CPT)`. There is no separate positive n requirement.
- `no_issuance(i)` requires the existing input's issuance asset amount, token amount, and entropy options all absent. It is enforced only at the explicitly named inputs below.
- Burn script hash is exactly `cb87c4abf1ab1968f184f55a0ddbbb54a4da8123c05437a4fcc71c5bc2cab8c9`; fee-script hash is exactly SHA256(empty), `e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855`. A fee check only compares script hash, not fee asset or amount. Last-output fee index means checked u32 `num_outputs-1`; underflow rejects.
- Oracle market ID is `SHA256(Y || N)` and signature message is `SHA256(market_id || outcome_byte)` with YES=0x01, NO=0x00. Verify BIP340 under the configured oracle key. No transaction signature is used for oracle resolution.
- Entry also reads 24 u256 padding witnesses A through X and requires each consecutive pair equal: A=B, C=D, …, W=X. Their values are otherwise arbitrary. Read the eight YES/NO input/output blinding factors, oracle signature and outcome, `TOKENS_BURNED:u64`, `BURN_TOKEN_ASSET:u256`, and `PAIRS_BURNED:u64`; each branch uses only its indicated values.

Implement these **individual** branch relations. `RT in/out` means confidential commitment checks with corresponding input/output factors; `burn RT` checks output commitment and burn script. An output `CA/c at S(s)` checks both explicit asset/amount and script.

| Branch | Slot/current input | Exact additional checks |
|---|---|---|
| 1 initial issuance primary | 0 / 0 | Input 1 at S(1); inputs 0/1 are YR/NR RTs; explicit issuance asset amounts at 0/1 equal n. Outputs 0/1 are YR/NR RTs at S(2)/S(3); output 2 is CA/B(n) at S(4); output 5 has fee script. **No outcome-output asset/amount checks at outputs 3/4.** |
| 2 initial issuance secondary | 1 / 1 | Input 0 at S(0); input/output 1 verify NR RT; output 1 at S(3). |
| 3 subsequent issuance primary | 2 / 0 | Inputs 1/2 at S(3)/S(4); verify inputs 0/1 YR/NR RTs; explicit issuance asset amounts 0/1 equal n. Input 2 explicit CA/c; outputs 0/1 RTs at S(2)/S(3); output 2 CA/checked_add(c,B(n)) at S(4); fee script at output 5. No outcome-output checks. |
| 4 subsequent issuance NO secondary | 3 / 1 | Input 0 at S(2); input/output 1 verify NR RT; output 1 at S(3). |
| 5 subsequent issuance collateral secondary | 4 / 2 | Input 0 at S(2); input 2 explicit CA with unrestricted amount; no_issuance(2); output 2 at S(4), without checking its asset/amount. |
| 6 oracle resolution primary | 2 / 0 | Inputs 1/2 at S(3)/S(4); oracle signature; input 0 YR RT; no_issuance(0); burn YR at output 0. Input 2 CA/c; output 2 CA/c at S(5) for YES, S(6) for NO. Last output fee script. |
| 7 oracle resolution NO secondary | 3 / 1 | Input 0 at S(2); input 1 NR RT; no_issuance(1); burn NR at output 1. No oracle-signature check here. |
| 8 oracle resolution collateral secondary | 4 / 2 | Input 0 at S(2); input 2 explicit CA; no_issuance(2); last output fee script. No terminal successor check here. |
| 9 resolved redemption | 5 or 6 / 0 | no_issuance(0); input 0 CA/c. Winner asset is Y in slot5, N in slot6. Compute remaining=checked_sub(c,B(TOKENS_BURNED)). If remaining>0, output 0 CA/remaining at S(SLOT), output 1 winner/TOKENS_BURNED at burn script. Otherwise output 0 winner/TOKENS_BURNED at burn script. Last output fee script. No explicit collateral payout/destination check. |
| 10 expiry transition primary | 2 / 0 | Inputs 1/2 at S(3)/S(4); check_lock_height(E); input 0 YR RT; no_issuance(0); burn YR output0. Input 2 CA/c; output 2 CA/c at S(7); last output fee script. |
| 11 expiry NO secondary | 3 / 1 | Input 0 at S(2); check_lock_height(E); input 1 NR RT; no_issuance(1); burn NR output1. |
| 12 expiry collateral secondary | 4 / 2 | Input 0 at S(2); check_lock_height(E); input 2 explicit CA; no_issuance(2); last output fee script. |
| 13 expired redemption | 7 / 0 | check_lock_height(E); no_issuance(0); input 0 CA/c; BURN_TOKEN_ASSET must be Y or N. remaining=checked_sub(c,safe_multiply(TOKENS_BURNED,CPT)). With positive remaining, output0 CA/remaining at S(7), output1 chosen outcome/TOKENS_BURNED at burn script; otherwise outcome burn at output0. Last output fee script. No explicit collateral payout/destination check. |
| 14 partial cancellation | 4 / 0 | no_issuance(0); input0 CA/c; remaining=checked_sub(c,B(PAIRS_BURNED)) must be nonzero. Output0 CA/remaining at S(4); output1 Y/PAIRS_BURNED and output2 N/PAIRS_BURNED at burn script; last output fee script. |
| 15 full cancellation primary | 4 / 0 | Inputs1/2 at S(2)/S(3); no_issuance(0); input0 CA/c with c==B(PAIRS_BURNED). Output0 YR RT at S(0), output1 NR RT at S(1); output2 Y/PAIRS_BURNED and output3 N/PAIRS_BURNED at burn script; last output fee script. The primary does not verify input RT commitments or their no-issuance flags. |
| 16 full cancellation YES secondary | 2 / 1 | Input0 at S(4); input1 YR RT; no_issuance(1); output0 YR RT at S(0). |
| 17 full cancellation NO secondary | 3 / 2 | Input0 at S(4); input2 NR RT; no_issuance(2); output1 NR RT at S(1). |

The selector uses these Left/Right paths (L/R): 1 LLLL, 2 LLLR, 3 LLRL, 4 LLRR, 5 LRLL, 6 LRLR, 7 LRRL, 8 LRRR, 9 RLLL, 10 RLLR, 11 RLRL, 12 RLRR, 13 RRLL, 14 RRLR, 15 RRRL, 16 RRRRL, 17 RRRRR. Every terminal payload is unit.

Host creation is a plain issuance transaction placing one YES and one NO RT at dormant slots 0/1, without outcome minting or collateral; no covenant creation branch validates this ancestry. Honest lifecycle spends execute the applicable primary **and** companion input predicates: branches 1+2; 3+4+5; 6+7+8; 10+11+12; 15+16+17. Preserve the per-input relations above, rather than copying primary checks into every secondary. Each covenant independently selects its witness branch; no explicit cross-input branch-equality check exists. Issuance, cancellation, and oracle resolution have no upper expiry cutoff; unresolved UTXOs remain eligible until a spending transition changes them. Unspecified outcome inputs, collateral payouts, extra inputs/outputs, issuance fields and fee amounts are not additional requirements of this predicate.

## C23

Recreate a two-asset exchange as **seven separate predicates**: creation, reserve-A swap/add, reserve-B swap/add, reserve-A removal, reserve-B removal, share-reserve addition, and share-reserve removal. The swap/add and removal leaves for each of A, B, and LP reserve share a two-leaf Taproot output script. Creation is a separate single-leaf script. Construct these host scripts from their Simplicity CMR leaves (leaf version 0xBE), canonical TapBranch hashing, and fixed internal key `50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0`; ordinary script hashes are SHA256 of `0x5120 || tweaked_x`. Do not combine these predicates into one runtime operation selector or add sibling-authentication checks.

- Compile asset0/asset1 IDs, LP asset ID where used, and premint `L=2,000,000,000,000,000` into the appropriate predicates. Compile fee numerator `N`, denominator `D`, and **separate** difference `F` into both swap predicates; host sets `F=D-N`. The predicate does not itself verify this parameter relation, positivity, or a fee-rate range. Default positional parameters are input A=0, input B=1, LP reserve input=2, user LP input=3, output A=0, output B=1, LP reserve output=2. Position constants are compile parameters where read by a predicate.
- Each read amount is explicit u64; inspected asset IDs are explicit. Amount-only reads do not require the input asset to be explicit or equal a nominal reserve asset. Products below are full unsigned 128-bit products and comparisons compare all 128 bits. **Ordinary u64 `+` and `-` discard carry/borrow and wrap modulo 2^64**, including supply/deposit calculations and the `+1` endpoints. Do not silently change these to checked arithmetic. Only the fee helper has the extra overflow rejection described below.
- Each predicate covenants only its own successor to `current_script_hash`. None verifies its current input index, sibling input script, sibling input asset ID, LP-reserve provenance, exact transaction counts, recipients, no-issuance condition, or miner-fee policy unless explicitly specified below. When real A/B/LP inputs are spent, each input's selected predicate executes under consensus, but the individual predicates do not require those real sibling positions to participate.

1. **Creation:** read deposits `d0,d1` from outputs0/1 and require their explicit assets asset0/asset1. Read explicit issuance asset amount at input0 and require `L`. Witness `m:u64` is the proposed initial LP allocation. Output2's explicit **amount** must be `(L-m) mod 2^64`; do not check its asset. Require `m*m <= d0*d1 < ((m+1) mod 2^64)^2`, using full128 products. In the ordinary domain this gives floor(sqrt(d0*d1)); there is no positive-m or deposit check. The predicate does not check output0/1/2 scripts, output3 or its LP allocation, issuance asset identity/entropy, creation input index, or other issuance fields.
2. **Pool A swap/add:** old reserve `r0=current_amount`, `r1=input_amount(1)`; new reserves `n0=output_amount(0)`, `n1=output_amount(1)`. Outputs0/1 require asset0/asset1 respectively; output0's script must equal current script. Compute `t1=r0*F`, `t2=n0*N`, `t3=r0*D`; reject any nonzero high64 limb of these products. Add the low64 limbs of t1,t2 and reject carry, giving `adjusted`. Require full128 `adjusted*n1 >= low64(t3)*r1`. There is no swap direction/mode guard, no LP-reserve check, and no requirement for output1's script.
3. **Pool B swap/add:** mirror A: `r1=current_amount`, `r0=input_amount(0)`; same output-asset checks; output1's script equals current script. With the same checked fee helper require `(r1*F+n1*N)*n0 >= (r1*D)*r0`, rejecting nonzero high limbs and addition carry before the final products. Do not require output0's script. When `F=D-N` and the corresponding reserve increases by input amount, the input-side formula equals `(r_in*D + amount_in*N)*new_r_out >= r_in*D*r_out`; this does not add a direction check to either predicate.
4. **Pool A remove:** read `r0=current_amount`, `r1=input_amount(1)`, outputs n0/n1. Both output assets must match asset0/asset1; output0 script equals current script; require `n0<r0`. Read LP reserve `l=input_amount(2)` and `l'=output_amount(2)`; calculate `s=(L-l) mod 2^64` and `b=(l'-l) mod 2^64`. Require **input3's asset** equal LP asset ID, but do not inspect its amount here. Set `p0=r0-n0` and require full128 `p0*s <= b*r0 <= ((p0+1) mod 2^64)*s`. There is no LP-reserve increase, asset or script check in this predicate, and no payout-output check. The sibling reserve amount is read but imposes no additional removal constraint.
5. **Pool B remove:** mirror A with `r1=current_amount`, sibling r0 from input0, output1 self-script, strict `n1<r1`, and `p1=r1-n1`; require `p1*s <= b*r1 <= ((p1+1) mod 2^64)*s` with the same LP amount reads and input3 LP-asset check. Do not require output0 script or explicit payout outputs.
6. **LP reserve add:** `l=current_amount`, `l'=output_amount(2)`; output2 must have LP asset ID and current script. Require `l'<l`; let `m=l-l'` (therefore m>0) and `s=(L-l) mod 2^64`. Read r0/r1 from inputs0/1 and n0/n1 from outputs0/1; let `d0=(n0-r0) mod 2^64`, `d1=(n1-r1) mod 2^64`. Require full128 `d1*r0 <= d0*r1 < ((d1+1) mod 2^64)*r0`. Also require `m*r0 <= d0*s <= ((m+1) mod 2^64)*r0`. No pool input/output asset or script checks occur in this predicate, no explicit increase guards apply to n0/n1, and there is no depositor LP output check.
7. **LP reserve remove:** `l=current_amount`, `l'=output_amount(2)`; output2 must have LP asset ID and current script; require `l<l'` strictly. Set `b=l'-l`. Input3 must have explicit LP asset and explicit amount `u`, and require `b<=u`. There is no premint cap, pool reserve/payout check, or LP-change recipient/amount check in this predicate. Tokens are returned to the undistributed reserve, not destroyed by a burn output.

Preserve inclusive upper bounds for LP minting/removal: in a nonwrapping positive-denominator case, the inequalities `q*den <= numerator <= (q+1)*den` allow floor(numerator/den), and also floor-1 when the ratio is integral. They do **not** allow ceil at a nonintegral ratio. Deposit ratio has a strict upper bound and gives `d1=floor(d0*r1/r0)` when r0>0 in the nonwrapping domain, rather than exact rational proportionality. There is no empty-pool reopening branch; with both old reserves zero the strict deposit bound requires `0<0` and rejects.

Host construction chooses authentic pool UTXOs and companion predicates: swaps spend A/B swap leaves without spending the LP reserve; adds spend A/B swap leaves plus LP add; removals spend A/B remove leaves plus LP remove. The swap host outputs reserves at0/1 and trader payout at2; LP reserve is untouched. Add host outputs reserves0/1, LP reserve2, and minted LP to depositor at3. Remove host returns LP into reserve2, pays floor(b*r0/s) and floor(b*r1/s) to user output scripts, and returns any extra user LP as change. These host recipients and exact-floor choices are not additional predicate checks. The host appends an explicit fee-asset output with empty script and wallet change; none of the seven predicates enforces that fee policy.

Host creation obtains deterministic LP asset ID from the issuance input0 outpoint using standard Elements issuance entropy with zero contract hash and the asset derivation from that entropy; the spending predicate checks only the issuance quantity. Host places outputs0/1 at the pool scripts, output2's remaining LP at the LP-reserve script, and output3's m LP at creator change script. Its creation builder calculates the initial square-root input as a u64 deposit product (wrapping on overflow), whereas the predicate tests a full128 product. Host add/removal helpers similarly use wrapping u64 products before division (`deposit0*s/r0`, `b*r0/s`, `b*r1/s`); exact-floor descriptions above refer to the nonoverflow domain. Its swap helper uses arbitrary-width integer arithmetic, with numerator `reserve_out*amount_in*N` and denominator `reserve_in*D+amount_in*N`, flooring the quotient; if N or D is zero its host calculation substitutes N=D=1, without changing the compiled predicates. Preserve these host/predicate distinctions if recreating host behavior. No administrator signature or privileged withdrawal path exists, and the missing sibling checks must remain missing.

## C24

Implement a hash-based signature verifier with the exact predicate below. It accepts a supplied 32-byte message digest, a public key consisting of a 16-byte seed and 16-byte expected composite root, a selected stateful or stateless proof, and the 16-byte root of the unselected branch. The message digest is an input; do not derive it from the transaction. The verifier reconstructs the selected branch root and checks the composite root. The term “stateful” identifies a signature format: this verifier does not read, maintain, advance, or enforce uniqueness of signer state.

The parameters are `n=16`, `w=4`, `l=64`, `S_wn=140`, `h_sf=207`, `h_sl=24`, `d=2`, `k=6`, `a=22`, and `R_SIZE=32`. Implement the conventions stated here, including the five supplied forest paths, exact digit-sum condition, and unusual stateful tree arithmetic.

Input shape and ordering:

- A one-time signature is `(randomness: u256, counter: u32, chain_values: [u128; 64])`.
- A stateful signature is `(one_time_signature, authentication_path: List<u128, 512>, key_index: u32)`. The list has anywhere from zero through 511 entries, in leaf-to-root order.
- A forest part is `(secret_value: u128, authentication_path: [u128; 22])`. A forest signature is `(randomness: u256, (first_four_parts: [forest_part; 4], fifth_part: [forest_part; 1]))`.
- A stateless tree-layer signature is `(one_time_signature, authentication_path: [u128; 12])`. A stateless signature is `(forest_signature, [tree_layer_signature; 2])`, ordered from lower to upper layer.
- The whole proof is `(message_digest: u256, (seed: u128, expected_root: u128), Either<stateful_signature, stateless_signature>, unselected_root: u128)`. `Left` selects stateful and `Right` selects stateless. These are typed integers, tuples, arrays, and the bounded list, rather than a separate byte-stream parser.

All hashes use ordinary SHA-256, with its standard padding, over exactly the byte strings specified below. Write `E_b(x)` for the unsigned integer `x` encoded in exactly `b` bytes, big-endian, and `||` for concatenation. Treat every hash output as a big-endian integer when extracting bits. Write `H(X)` for the first 16 bytes of `SHA256(X)`, interpreted as `u128`; truncation always keeps the high half. This local definition of `H` overrides any shared definition of `H` as full SHA-256. Let `P = E_16(seed) || 48 zero bytes`. Thus `P` is exactly 64 bytes, including all 48 zero bytes; those bytes are part of each hash message, not SHA padding.

The 32-byte address is

`A(L,T_high,T_low,type,u,v,w) = E_4(L) || E_4(T_high) || E_8(T_low) || E_4(type) || E_4(u) || E_4(v) || E_4(w)`.

All address arguments not explicitly populated are zero. Arithmetic on stored `u32` heights wraps modulo `2^32` wherever specified. Array and path iterations follow input order.

One-time reconstruction, used by both modes:

Given a 16-byte digest `D`, key index `q`, layer `L`, tree address `(T_high,T_low)`, chain-domain type `c`, and leaf-domain type `p`, split `D` into 64 base-four digits `d_0,...,d_63` in big-endian order. Equivalently, `d_j = (D >> (126-2j)) & 3`. Require `sum(d_j) = 140`. There are exactly 64 chains and no extra checksum chains or conventional complement-checksum digits.

For each signature chain value `s_j`, start with `x=s_j`. For each integer `t` from `d_j` through `2`, inclusive, replace

`x = H(P || A(L,T_high,T_low,c,q,j,t) || E_16(x))`.

When `d_j=3`, perform no hashes. Denote the resulting endpoints by `x_0,...,x_63`. The reconstructed leaf is

`H(P || A(L,T_high,T_low,p,q,0,0) || E_16(x_0) || ... || E_16(x_63))`.

Stateful branch:

Let its one-time signature be `(R,C,S)`, its key index be `q`, and its supplied path be `b_0,...,b_(m-1)`. First compute

`D0 = H(A(0,0,0,4,0,0,0) || E_32(R) || E_16(seed) || E_16(expected_root) || E_32(message_digest))`,

then

`D1 = H(A(0,0,0,3,q,0,0) || E_16(seed) || E_16(D0) || E_4(C))`.

Use `D1` and chain values `S` for one-time reconstruction with `L=0`, both tree address components zero, chain type `0`, and leaf type `1`. Let that leaf be `v`. Initialize `h=1` and `right=true` if `q=207`; otherwise initialize `h=(207-q) mod 2^32` and `right=false`.

For each supplied sibling `b`, use `(left,right_node)=(b,v)` if `right=true`, and `(v,b)` otherwise. Replace

`v = H(P || A(0,0,0,2,0,h,0) || E_16(left) || E_16(right_node))`,

then set `h=(h+1) mod 2^32` and `right=true`. Return `v` after the entire supplied list. With an empty list, return the leaf. Do not add an index-range assertion or require the path length to agree with `q` or `207`: all `u32` indices are admitted to this calculation, including those greater than 207.

Stateless branch:

Let the forest randomness be `R`. Compute the full 32-byte digest

`F = SHA256(A(0,0,0,14,0,0,0) || E_32(R) || E_16(seed) || E_16(expected_root) || E_32(message_digest))`.

For `j=0,...,5`, set `i_j = (F >> (234-22j)) & 0x003fffff`. Require `i_5=0`. Only five forest parts, for `j=0,...,4`, are provided. Do not synthesize or hash a sixth part or append a sixth root.

Extract `B=(F >> 96) & 0xffffffff` and `z=(((B << 4) mod 2^32) >> 8)`. Set `q=z & 0x0fff` and `T=z >> 12`. In particular, `z` is 24 bits, and this exact extraction discards the high four and low four bits of `B`.

For forest part `j` with secret value `s` and its 22 siblings, initialize `i=i_j` and

`v = H(P || A(0,0,z,6,j,0,i) || E_16(s))`.

For sibling number `r=1,...,22`, use `(left,right_node)=(v,b)` when `i` is even and `(b,v)` when `i` is odd. Set `i=floor(i/2)` before hashing and replace

`v = H(P || A(0,0,z,7,j,r,i) || E_16(left) || E_16(right_node))`.

Let the five resulting roots be `v_0,...,v_4`, in part order. The forest public value is

`M = H(P || A(0,0,z,8,0,0,0) || E_16(v_0) || ... || E_16(v_4))`.

Now process the two tree-layer signatures in order. Initially `L=0`, key index `q` and tree address `T` are as extracted above, and the message is `M`. For the layer's one-time signature `(_,C,S)`, ignore its 32-byte randomness field entirely. Compute

`D = H(A(L,0,T,13,q,0,0) || E_16(seed) || E_16(M) || E_4(C))`.

Reconstruct the one-time leaf from `D` and `S`, using key index `q`, layer `L`, tree address `(0,T)`, chain type `10`, and leaf type `11`; enforce the same digit sum of 140. Initialize `i=q`. For each of the 12 siblings, numbered `r=1,...,12`, choose `(left,right_node)=(v,b)` if `i` is even and `(b,v)` if odd, then set `i=floor(i/2)` and replace

`v = H(P || A(L,0,T,12,0,r,i) || E_16(left) || E_16(right_node))`.

After the layer, set `M=v`, set the next key index to the old `T`, set `T=(old T >> 12) & 0x0fff`, and increment `L`. Therefore the upper layer has key index equal to the originally extracted 12-bit `T`, tree address zero, and layer address one. Return the upper layer's `M`. Do not compare either layer's root separately against the expected composite root.

Final acceptance:

For stateful mode set `(left_root,right_root)=(selected_branch_root,unselected_root)`; for stateless mode set `(left_root,right_root)=(unselected_root,selected_branch_root)`. Compute

`root = H(P || A(0,0,0,16,0,0,0) || E_16(left_root) || E_16(right_root))`.

Accept exactly when all the applicable digit-sum and sixth-index assertions passed and `root=expected_root` byte-for-byte. The unselected root is supplied proof data. The verifier includes no additional state tracking, signature-randomness validation, parameter negotiation, or rejection conditions beyond this predicate and the stated input types.
