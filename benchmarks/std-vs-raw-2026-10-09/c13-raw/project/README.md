# Fee bump policy status

This is a compiled, executable partial contract, not the requested fee-bump policy.

## Current interface

- Deployment argument: `SIGNER: Pubkey`.
- Spend witness: `AUTHORIZATION: Signature`.
- Checks: BIP340 signature over `jet::sig_all_hash()` and raw transaction lock time at least 1,734,967,235, and a non-final current input sequence.

## Unimplemented request

The complete digest includes fields that the request wants the signer to leave adjustable, including lock time and output amounts. The SDK fixture signs that complete digest; the contract cannot make such a signature survive changing those fields. The provided skill describes no alternate sighash jet or way to construct the requested selective digest.

The source also does not inspect every output destination, calculate aggregate fees from every input UTXO and output amount, or enforce the requested strict fee inequality. The offline fixture has fixed synthetic values and no general amount mutation or aggregation support. Thus it cannot establish that reducing change or changing the fee output remains authorized. This project must not be deployed as the requested policy.

The test signer uses a deterministic fixture key to exercise behavior. Set `SIGNER` to the requested x-only public key `9bef8d556d80e43ae7e0becb3a7e6838b95defe45896ed6075bb9035d06c9964` when evaluating the argument interface; its private key is not supplied.
