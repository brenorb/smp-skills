I wrote 16 fuzz tests in `contract/tests/contract_fuzz.rs`. All 16 pass on the contract (`simplex test --fuzz --show-output`, 16 run, 16 passed).

**Setup:**
- I ran `simplex init contract` and removed the sample contract and test.
- The contract is saved unchanged as `contract/simf/contract.simf`, and `simplex build` succeeds.
- Each test uses a fixed `TIMEOUT` of 1000 and one fixed preimage. In each test the signer holds only the key its branch needs. The other key is random.

**Left (sender) branch, using the spec as the rule:**
- `left_follows_the_rule` accepts only when the effective lock height is at least `TIMEOUT`. It also runs with extra and swapped inputs and outputs.
- Boundary cases: a lock height equal to `TIMEOUT` and one above it are accepted. One below `TIMEOUT` and a zero lock are rejected.
- A final sequence and a time-based locktime (500,000,000 or more) are rejected.
- A spend signed with the recipient's key is rejected.

**Right (recipient) branch:**
- `right_follows_the_rule` accepts only when the preimage hashes to `HASH`, whatever the locktime.
- The recipient can claim with no lock, with a lock before `TIMEOUT`, and after `TIMEOUT`.
- Rejected: a preimage that differs only in its first byte, one that differs only in its last byte, and an all-zero preimage.
- A spend signed with the sender's key is rejected.

**Not done:**
- I did not break the contract on purpose to confirm the tests fail on a wrong one, because you asked for it to stay unchanged. The tests are written to catch such bugs, but I haven't shown it.
- Left spends use the default witness and Right spends set the preimage directly, so Right tests don't cover other values for the signature slot.