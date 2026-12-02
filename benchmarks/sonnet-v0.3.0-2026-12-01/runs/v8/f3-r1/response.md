I created the project, saved your contract unchanged as `contract/simf/contract.simf`, and wrote the fuzz tests. They pass on the contract, but they can't test the version-at-least-2 rule.

The fuzz API has no way to set the transaction version. The `le_32(2, version)` assert in the heir path is therefore not exercised, so a contract that drops it would pass these tests. I tried `FinalTransaction::set_version`, and it doesn't exist.

**What ran**
- I removed `simf/p2pk.simf` and `tests/p2pk_test.rs`, then ran `simplex build` successfully.
- The tests are in `contract/tests/vault_fuzz.rs`: 11 `#[simplex::fuzz]` tests. `simplex test --fuzz --show-output` gave 11 passed, 0 failed. The last run took about 95 seconds, with one slow test at about 64 seconds.
- In every test the signer holds only the key for the branch under test. The other two keys are random, so a branch that checked the wrong key would be caught.

**What the tests cover**
- **Expected result:** each test computes it from the spec using the generated transaction, not from the contract's code.
- **Heir:**
  - It must accept exactly when the input sequence has the disable flag clear, the time flag clear, and a 16-bit value of at least `DELAY`.
  - Sequences tested include `DELAY-1`, `DELAY`, and `DELAY+1`.
  - They also include `0xffff`, extra high bits, the time flag, the disable flag, and `0xffffffff`.
  - Outputs are irrelevant on this branch.
- **Cold:** it accepts in every case. I varied the sequence, the output layout and the engine's other changes.
- **Hot:**
  - It must accept exactly when there are two outputs, output 0 pays the input's script, and output 1 is a fee output.
  - Rejected cases include a non-fee output 1, a foreign script on output 0, three outputs, one output, and the fee and vault outputs swapped.
  - The sequence is irrelevant on this branch.
- **Engine checks:** these also covered a wrong key and a replayed signature, and redirecting output 0 on the hot path.

**Mutation check:** I deleted the `num_outputs == 2` assert, and `hot_bad_layouts` failed with "unsound: the contract accepted a spend the spec rejects". I then restored the contract, rebuilt, deleted the saved failure in `fuzz-failures/`, and reran everything. I did not try other mutants.

One warning remains in the test file: an unused `Hash` import.