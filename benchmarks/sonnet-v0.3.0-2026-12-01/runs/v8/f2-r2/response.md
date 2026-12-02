I wrote 9 fuzz tests for the vault in `contract/tests/vault_fuzz.rs`. All 9 pass on the contract you gave me, using `simplex test --fuzz --show-output`.

**Setup**
- `simplex init contract` created the project. I deleted `p2pk.simf` and `p2pk_test.rs`.
- `contract/simf/contract.simf` holds your contract unchanged, and `simplex build` succeeds.
- I skipped the skill's fixture, `hex` dev-dependency and std dependency. The fixture is for unit tests, and this contract uses only `param::DEST` and jets.

**Tests**
- **Rule-based:**
  - `follows_the_rule_under_mutations` fuzzes the spend with extra and swapped inputs and outputs, and the rule is computed from the transaction.
  - `follows_the_rule_when_vault_is_not_first` does the same with the vault not at input 0.
- **Valid spends are accepted:**
  - `valid_spend_is_accepted` covers the correct spend.
  - `other_destination_is_accepted_when_it_is_the_parameter` checks that a different `DEST` works when output 0 pays that script.
- **Single-field rejections:**
  - `vault_at_other_index_is_rejected` puts the vault at index 1 or 2. Input 0 then has the same asset and amount as the vault, so only the index check can reject it.
  - `amount_off_by_one_is_rejected` tries the vault amount −1, +1 and 1.
  - `wrong_asset_is_rejected` and `wrong_script_is_rejected` change one field of output 0.
  - `dest_differing_in_one_byte_is_rejected` flips one bit in the first, middle and last byte of `DEST`.

**Mutation check**
- I removed the amount check, and the amount test failed with "unsound: accepted a spend the spec rejects".
- I removed the index check, and three tests failed: the mutations test, the not-first test and the other-index test.
- I restored the contract exactly, deleted the saved `fuzz-failures/`, rebuilt, and reran: 9 of 9 pass.
- I did not mutate the asset or script-hash checks. Their tests passed on the real contract but I didn't confirm they'd fail against a broken one.

**Not covered**
- Confidential asset or amount values. The fuzz engine builds explicit values only.
- The fixed-scenario tests run one case each. Only the mutation-based tests generate many cases.
- The contract takes no witness or signature, so authorization is not tested.

**One thing to know:** after editing the `.simf`, run `simplex build` before testing. My first mutant run passed only because the embedded copy was stale.