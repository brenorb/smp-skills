## C01
One committed owner key may spend with a valid signature over the complete transaction digest. No output restrictions beyond that signature are intended.

## C05
Either any two of SENDER, RECIPIENT and ESCROW sign the full transaction, with exactly two present valid signatures, or SENDER alone signs after this UTXO has a 1000-block relative delay. Cooperation remains valid after the delay. Another input must not lend its delay. Offline predicates validate transaction lock fields; consensus enforces actual age.

## C08
OWNER signs the full transaction. ORACLE signs SHA256 of the ordered 4-byte big-endian height followed by 4-byte big-endian price. Report height >=1000, report price >=100000, effective transaction lock height equals the report height. No maximum report age, market identifier or oracle timestamp beyond these requirements is intended.

## C09
INHERITOR may spend after a 25920-block current-UTXO relative delay; COLD may exit at any time; HOT may refresh only with a full-transaction signature and exactly two outputs. Output 0 preserves current script, explicit asset and full current amount; output 1 is a fee. A separate input pays the fee. In this benchmark preserving value and asset is explicit policy, stronger than a script-only covenant.

## C19
Reduced option exercise module, not the entire options protocol. Explicit inputs: collateral reserve at 0, option tokens at 1, settlement funding thereafter. The caller provides n>0 option tokens, collateral release and settlement payment. Release = 11*n, payment = 7*n exactly. Output 0 keeps reserve minus release in COLLATERAL with current script; output 1 burns n OPTION tokens in OP_RETURN; output 2 pays SETTLEMENT with current script; output 3 pays released COLLATERAL to any destination. This is permissionless exercise with no upper expiry. Check input 1 token asset and quantity. All amounts fit u64 and narrowing must reject overflow.

## C22
Reduced resolved prediction-market redemption module, not the entire market protocol. Permissionless holder burns n>0 WINNING tokens in OP_RETURN output 1. Output 0 keeps the collateral reserve remainder under the same script and COLLATERAL asset. Output 2 pays exactly 2*CPT*n COLLATERAL to any destination. CPT=1000 for the deployment. Full-width multiplication, no overflow on narrowing, and no subtraction borrow. Output 1 burn asset and quantity are essential: arbitrary assets or a smaller burn cannot redeem collateral. No oracle/issuance/expiry branch is in this module.
