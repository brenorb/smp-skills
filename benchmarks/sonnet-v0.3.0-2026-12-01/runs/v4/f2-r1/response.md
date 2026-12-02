I wrote 10 fuzz tests in `contract/tests/vault_fuzz.rs`, and all 10 pass on the contract. I ran them with `simplex test --fuzz --show-output`.

The contract is saved unchanged as `contract/simf/contract.simf`. It builds, and the sample contract and test are removed.

**The tests**
- **Specification:** the rule is computed from the transaction, not from the contract's code. A spend is accepted only if:
  - the vault is input 0;
  - output 0 has the same asset and amount as input 0;
  - output 0's script hash equals `DEST`.
- **Randomized checks:** two tests apply random amount, asset and layout mutations (extra and swapped inputs and outputs). One has the vault first, the other has it second.
- **Accept case:** one test spends exactly as the specification allows.
- **Reject cases, one at a time:**
  - vault at input 1;
  - output amount one less, and one more;
  - a different asset, including assets that differ only in the first or last byte;
  - a different output script;
  - a `DEST` parameter that differs from the real script hash in the first or last byte.

**Mutation check:** I removed the `current_index` assertion and rebuilt. The vault-second test then failed with "unsound: the contract accepted a spend the spec rejects". I restored the line, deleted the saved failure, and rebuilt. The final run is green.

**Not covered:**
- I did not mutate the amount, asset or script assertions the same way.
- Confidential (blinded) inputs and outputs are not tested.
- Regtest is unavailable, so nothing ran against a node.

I made no changes to the spec's rules or the contract.