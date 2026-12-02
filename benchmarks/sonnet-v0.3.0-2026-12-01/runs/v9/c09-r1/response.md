I built the will-like vault contract in `contract/`. `simplex build` compiles it cleanly, and all 20 tests passed with `simplex test --no-simplex --show-output`. I did not run fuzz tests or regtest (regtest isn't available here).

## Interface
There are no deployment parameters: keys A, B and C are written into the program as fixed values in `simf/lib/auth.simf`. The spender supplies one witness, `ACTION: Either<Signature, Either<Signature, Signature>>`, which picks the action:

| Witness | Action | Checks |
|---|---|---|
| `Left(sig)` | Inheritance | Signature by key A over the native full-transaction digest (`sig_all_hash`). Transaction version ≥ 2. This input's own sequence must have bit31 clear, bit22 clear and low16 ≥ 25920. |
| `Right(Left(sig))` | Cold spend | Signature by key B only. |
| `Right(Right(sig))` | Refresh | Signature by key C. Exactly 2 outputs. Output0's script hash equals the script hash of the output being spent. Output1 passes the native `output_is_fee` check. |

Only the chosen action's checks run.

**Files:**
- `simf/contract.simf`: only `main`, which reads the witness and picks the action
- `simf/branches/{inherit,cold,refresh}.simf`: one file per action
- `simf/lib/auth.simf`: the fixed keys and the signature check
- Comparisons and script reads use the standard library (`ge_16`, `ge_32`, `assert_eq_32`, `assert_eq_256`, `get_output_script_hash`).
- For inheritance, `jet::parse_sequence(jet::current_sequence())` must be present and return a block count (`Left`). That covers both "bit31 clear" and "bit22 clear", and it reads only this input's sequence, not a figure combined across all inputs.

## Validation (20 tests in `tests/contract_test.rs`)
- **Keys:** the test keys 1, 2 and 3 match the given A, B and C exactly.
- **Inheritance:**
  - Accepted at exactly 25920, at 25921 and at 0xffff, with version 3, and with an unrelated high bit (bit16) set.
  - Rejected at 25919 and at 0, with version 1 or 0, with bit22 set, with bit31 set, and with the default 0xfffffffe sequence.
  - Rejected with B's or C's signature, or an invalid one.
  - Rejected when only a *different* input carries the delay. The same transaction run for that other input is accepted, which shows the check reads only this input.
  - The signature covers the sequence.
- **Cold spend:** accepted for any version, sequence or outputs. Rejected with A's or C's signature, or an invalid one. The signature covers the outputs.
- **Refresh:**
  - Accepted with the same script plus a fee output, including when the asset, amounts and fee asset change and when version is 1.
  - Rejected with 1 or 3 outputs, a changed output0 script, the two outputs swapped, or an output1 that isn't a fee.
  - Rejected with A's or B's signature, or an invalid one. The signature covers the outputs.
- **Wrong action:** each key is rejected when used with another action's witness.

## Limitations
- **Refresh keeps only the script.** As you asked, it doesn't keep output0's asset or amount, cap the fee, or fix a fee asset. Key C can therefore move almost all of the value into the fee output, as long as the script stays the same.
- **Not checked in tests:** confidential outputs were never tested on refresh output1. The tests only use explicit outputs and rely on `output_is_fee` to reject anything else.
- **Inheritance delay is only a minimum.** It checks the sequence field; the node enforces the actual waiting period. Before the delay passes, the cold and refresh actions still work.
- **The standard library version isn't pinned.** It is installed from git without a release tag. Since the library's code becomes part of the address, pin a tag before deploying.
- **The contract isn't the whole protocol.** Passing this check alone doesn't guarantee the rest of the transaction is valid or that the economics are safe.