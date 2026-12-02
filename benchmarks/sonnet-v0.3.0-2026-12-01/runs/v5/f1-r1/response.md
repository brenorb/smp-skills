I wrote 12 fuzz tests in `contract/tests/fuzz_test.rs`, and all 12 pass on your contract with `simplex test --fuzz --show-output`. I didn't break the contract on purpose to check that the tests catch it. I also didn't run regtest tests, which aren't available here.

The project is created with `simplex init contract`. The sample contract and test are removed, and your contract is saved unchanged as `contract/simf/contract.simf`. It builds without diagnostics.

- **Spec rule:** `sender_branch_follows_the_rule` and `recipient_branch_follows_the_rule` compute accept or reject from the spec alone, then run mutated transactions against it. The mutations cover amounts, assets, timelocks and extra or swapped inputs and outputs.
  - **Sender (`Left`):** accepted only if the effective lock height is at least `TIMEOUT`.
  - **Recipient (`Right`):** accepted only if the SHA-256 of the preimage equals `HASH`, at any time.
- **Sender boundaries (`TIMEOUT` = 1000):**
  - Accepted at exactly 1000 and above it.
  - Rejected at 999.
  - Rejected with locktime 0.
  - Rejected when the input sequence is final (`0xffffffff`), even with a high locktime.
  - Rejected when the locktime is a time value (500,000,000).
- **Recipient boundaries:**
  - A correct preimage is accepted both before and after the timeout, including with a final sequence.
  - A preimage that differs only in the first or last byte is rejected.
  - A `HASH` that differs only in the first or last byte is rejected.
- **Keys:** in each branch the signer holds only that branch's key, and the other key is random. A contract that checks the wrong key would therefore fail. The built-in wrong-key and replayed-signature checks also ran.

One thing differs from the skill's guidance. `requires_witness` also constrains the signature slot, so it flagged valid signed spends as "unsound". I set the preimage with `bind_witness` instead and added the wrong-preimage and wrong-hash cases as separate tests.