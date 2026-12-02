I built the five-branch option covenant in `contract/simf/contract.simf`. It compiles cleanly with `simplex build`, and `simplex test --no-simplex --show-output` ran 22 tests, all of which passed (each test covers several transactions). I did not run fuzz or regtest.

## Interface

**Parameters:**
- `START_TIME`, `EXPIRY_TIME`: `u32`
- `COLLATERAL_ASSET_ID`, `SETTLEMENT_ASSET_ID`, `OPTION_ASSET_ID`, `GRANTOR_ASSET_ID`, `OPTION_REISSUANCE_TOKEN_ID`, `GRANTOR_REISSUANCE_TOKEN_ID`: `u256`
- `COLLATERAL_PER_CONTRACT`, `SETTLEMENT_PER_CONTRACT`: `u64`

**Witness:** one value, `PATH`, with the selector type you specified:
```
Either<Either<Funding, Either<Exercise, Settlement>>, Either<Expiry, Cancellation>>
Funding    = (u64 expected_settlement, u256 ×8 blinding factors: in-option abf/vbf, in-grantor abf/vbf, out-option abf/vbf, out-grantor abf/vbf)
Exercise   = (bool change, u64 n, u64 c, u64 s)
Settlement/Expiry/Cancellation = (bool change, u64 n, u64 amount)
```

**Files:**
- `simf/contract.simf` only reads the witness and dispatches.
- Each branch has its own file in `simf/branches/`.
- `simf/lib/math.simf` holds `exact_ratio` (raw `div_mod_64`; quotient must be `n`, remainder 0).
- `simf/lib/outputs.simf` holds the shared withdrawal helper, the burn check (the standard library's `output_null_datum(i,0)` is `Some` check, plus explicit asset and amount) and the output-slot shift that depends on `change`.
- `simf/lib/reissuance.simf` checks the reissuance tokens. A token is accepted as either explicit (ID, 1) or as confidential asset and value commitments rebuilt with `hash_to_curve`, `generate`, `scale` and `gej_add`. The comparison requires equal x and accepts y or its field negation.

In funding, `n` is read from input 0's explicit issuance amount, because the funding witness has no `n`, and input 1's issuance amount must equal it.

## What the tests check
- **Accepted for every branch:** spends with and without change. Also accepted:
  - zero change;
  - funding run from input 0 and from input 1;
  - exercise and settlement after the expiry time (there is no upper bound);
  - cancellation with lock time 0;
  - a bare `OP_RETURN` burn (`Some(None)`);
  - input 0 holding an asset other than the nominal one, since the helper deliberately doesn't compare them.
- **Confidential tokens:** accepted with correct blinding factors, with negated actual commitments, and with explicit and confidential tokens at different positions. Rejected when any one of the 8 blinding factors is changed, when a confidential asset has an explicit value, and when the token is wrong.
- **Byte order:** a test with a token ID whose bytes all differ is accepted, and the same test with the ID's bytes reversed is rejected.
- **Rejected, one requirement at a time:**
  - lock time below `START_TIME` or `EXPIRY_TIME`, or all input sequences final;
  - each ratio's quotient or remainder wrong;
  - a zero denominator, which passes only when the amount and `n` are both 0;
  - mismatched or missing issuance amounts;
  - token ID or amount wrong;
  - each script equality broken;
  - wrong asset or amount on outputs 2, 3, 4, the change output, the burns, and exercise's settlement payment;
  - change that would go below zero;
  - spending without change when the amount isn't the full input;
  - a missing output;
  - running at an input index other than the one allowed;
  - burns in the wrong order;
  - one branch's transaction presented under another branch.

## Limitations
- **Test values:** tests use invented asset IDs and amounts, not real deployment values.
- **Confidential test data:** commitments were built with the `elements`/secp256k1-zkp library on a mock transaction. Range and surjection proofs aren't included because the contract doesn't read them.
- **Consensus:** the tests exercise this contract only, not full transaction consensus (balance, real reissuance nonces and entropy).
- **What the contract leaves open:** as you specified, there are no signatures, payout destinations, upper deadlines, issuance-identity checks or checks on the input asset. The funding settlement amount is only checked arithmetically against the witness. Nothing links the predicates of two covenant inputs spent in the same transaction. A spend that passes this contract therefore doesn't by itself prove the protocol's economic guarantees.
- **Library version:** the standard library is pulled from git without a `tag`. Pin a tag before deploying, because the library's code becomes part of the contract's address.