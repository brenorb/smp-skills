I created the project, saved the contract unchanged as `contract/simf/contract.simf`, and removed the sample contract and test. The fuzz tests are in `contract/tests/vault_fuzz.rs`, and all 11 pass on this contract under `simplex test --fuzz`.

**What the tests cover**
- **Specification rule:** two tests run generated spends with extra and swapped inputs and outputs, amount and asset mutations, and with and without an extra plain input. They compare each result with a rule written from the specification.
- **Accepted spends:** the exact spend, and extra inputs and outputs, which the specification leaves unrestricted.
- **Vault position:** the vault at input 1, behind a plain input that has the vault's asset and amount. Only the index check can reject that spend.
- **Amount:** output 0 off by one in each direction, a very small amount, and an amount that includes the extra input.
- **Asset:** a different asset, differing only in the first byte, and differing only in the last byte.
- **Destination script:** a different script, an empty script, and a different OP_RETURN script.
- **`DEST` argument:** flipping the first, middle or last byte of the hash, and passing the raw script bytes instead of their hash. Also a contract built with another `DEST` accepts that script and rejects the original one.

**Mutation check:** I removed the `current_index` assertion, rebuilt, and ran the tests. At first all 11 still passed, because my plain input at index 0 had a different amount and was rejected anyway. After I gave it the vault's amount and asset, `vault_not_at_index_zero_is_rejected` failed with "unsound: the contract accepted a spend the spec rejects". I restored the contract exactly, rebuilt, and cleared `fuzz-failures/`. The final run is 11 of 11 passing.

**Not done:** I did not mutate the other assertions, such as amount, asset and destination. The wrong-amount, wrong-asset and wrong-destination tests should catch those, but I didn't confirm it. Confidential (blinded) values and regtest are untested.

**Setup quirks:**
- Every scenario needs at least two outputs of the same asset, or the fuzz engine reports a broken setup. Because of that, there is no single-input, single-output case; every scenario has an extra plain input and split change outputs.
- After editing the `.simf` file you have to run `simplex build` before `simplex test`. Otherwise the tests run against the old copy under `src/artifacts`.