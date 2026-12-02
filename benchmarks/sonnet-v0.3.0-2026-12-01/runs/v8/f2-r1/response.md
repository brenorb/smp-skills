All 15 fuzz tests pass against the real contract, and the contract file is unchanged from the specification.

**Setup**
- I ran `simplex init contract` and removed the sample `p2pk.simf` and its test.
- The contract is saved as `contract/simf/contract.simf`. After the mutation checks below, I restored it, rebuilt, and read it back to confirm it matches.
- The tests are in `contract/tests/vault_fuzz.rs`. I did not add the `hex` dev-dependency, the std library or the test fixture, because these tests don't need them.

**How the tests work**
- A single `rule` function encodes the specification from the transaction alone. It accepts only when the vault is at input 0 and output 0 matches input 0 in asset and amount. Output 0's script hash must also equal `DEST`.
- Each test builds a transaction with plain funding inputs in two assets. Fee outputs keep both assets balanced, so the mutations are valid.
- Most tests use random amount, asset, timelock and input/output layout mutations. The rule decides each outcome.
- Targeted tests cover one wrong field each:
  - output amount ±1 and an amount that is much smaller
  - wrong output asset
  - vault holding a different asset
  - wrong output script and a fee-script output
  - `DEST` differing only in its first byte, only in its last byte, or set to the raw script bytes instead of the hash
  - vault at index 1
- The vault-at-index-1 test puts a plain input at index 0 that mirrors output 0. That way, a contract without the index check would accept the spend.

**Run results**
- `simplex test --fuzz --show-output` ran 15 tests and 15 passed.
- I broke the contract twice, rebuilding with `simplex build` each time:
  - Replacing `eq_64(amount_in, amount_out)` with `eq_64(amount_in, amount_in)` made `amount_one_less_rejected` fail as unsound.
  - Replacing the `current_index` check with `eq_32(0, 0)` made four tests fail, including `vault_at_index_one_rejected`. My first version of the test missed this mutant, so I fixed it.
- I deleted the `fuzz-failures/` directory that the failing runs created.

**Not run**
- I did not test removing the asset check or the script-hash check. The asset and script tests use the same rule-based setup, but I haven't shown them to catch those mutants.
- I did not test confidential (non-explicit) inputs or outputs. The contract rejects them through `unwrap_right`, and the tests only use explicit values.
- Regtest was unavailable.