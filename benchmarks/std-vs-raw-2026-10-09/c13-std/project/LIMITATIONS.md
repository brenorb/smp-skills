# Implementation status: incomplete

The compiled program is a partial authorization gate, not the requested fee-bump policy.

## Implemented

- Deployment argument `SIGNER_KEY` (for the requested deployment, bind it to `0x9bef8d556d80e43ae7e0becb3a7e6838b95defe45896ed6075bb9035d06c9964`).
- Spend witness `SIGNATURE`, verified as BIP340 against `jet::sig_all_hash()`.
- Transaction lock time must be at least `1734967235` using `jet::tx_lock_time()`.

## Missing behavior

`sig_all_hash()` is the complete Simplicity transaction digest. It commits to lock time and output amounts as well as the requested fields. The execution test that changes an output amount after signing confirms this program rejects the altered transaction, so fee bumping by reducing change does not work without another signature.

The program also does not calculate total transaction fees and does not enforce `fees < 1000 + (lock_time - 1734967235)`. The local skill documents output inspection jets but no total-fee aggregation or selective signature-hash construction. I did not replace those missing pieces with an approximation and label it as the requested policy.

The fixture's positive signature cases use deterministic test key 1, not the supplied public key. The supplied key has no private signing material here, so a positive execution using that exact key cannot be produced. The exact key is covered only by an invalid-signature rejection case.

The offline fixture executes a synthetic transaction environment; it does not validate network inclusion or consensus behavior.
