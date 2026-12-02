I built the three-path vault in `contract/`. It compiles with `simplex build`, and all 20 tests pass with `simplex test --no-simplex --show-output`.

## Interface
- **No parameters.** Keys A, B and C are fixed literals in `simf/lib/keys.simf`.
- **One witness, `ACTION`**, of type `Either<Signature, Either<Signature, Signature>>`:
  - `Left(sigA)` is **inheritance**. It needs a BIP340 signature by A over `jet::sig_all_hash()`, transaction version ≥ 2, and the current input's sequence (`jet::current_sequence()`) read with `jet::parse_sequence`. That rejects bit31 set and bit22 set, and requires the low 16 bits to be ≥ 25920. No aggregate relative-distance jet is used.
  - `Right(Left(sigB))` is **cold spending**: a signature by B over `sig_all_hash` and nothing else.
  - `Right(Right(sigC))` is **refresh**. It needs a signature by C, `num_outputs == 2`, output 0's script hash equal to `jet::current_script_hash()`, and `unwrap(jet::output_is_fee(1))`.
- **Layout:** `simf/contract.simf` only reads the witness and picks the branch. Each path is in `simf/branches/{inherit,cold,refresh}.simf`, and the keys and signature helper are in `simf/lib/keys.simf`. The standard library supplies `ge_16`, `get_output_script_hash` and `assert_eq_256`.

## Tests (`tests/contract_test.rs`)
- **Keys:** confirms A, B and C are the public keys of test secrets 1, 2 and 3, so the real literals are used in every test.
- **Inheritance**
  - Accepted at exactly 25920, at 25921 and at 0xffff, and when unrelated sequence bits are set.
  - Rejected at 25919 and at 0; when the 25919 is padded with bits above the low 16; with version 0 or 1; with bit31 set (including 0xfffffffe and 0xffffffff); and with bit22 set.
  - Rejected when a *different* input carries the delay; accepted when the executing input has it.
  - Rejected with the B or C signature or an invalid one, and when the signature was made over a different transaction.
- **Cold**
  - Accepted with version 0 or 1, a final sequence, several inputs and three outputs.
  - Rejected with the A or C signature, an invalid one, or one made over different outputs.
- **Refresh**
  - Accepted in the basic case. Also accepted with a different asset and amount on output 0, a large fee in another asset, a different spent script that output 0 matches, and version 1. This confirms nothing beyond the request is enforced.
  - Rejected when output 0's script is different, and when output 0 matches a script from another input rather than the executing one.
  - Rejected with 1 or 3 outputs, when output 1 has a non-empty script, when the fee and covenant outputs are in the wrong order, and when the fee output's value is confidential.
  - Rejected with the A or B signature or an invalid one.

## Limitations
- Only the offline fixture was used. Nothing ran on regtest, and I wrote no fuzz tests.
- Refresh deliberately keeps only output 0's script. The asset and amount can change, and the fee is not capped or tied to an asset, so the hot key C can spend the vault's value on fees, within normal ledger rules. Re-locking to the same script also keeps the same keys, so refresh does not rotate keys.
- The inheritance delay is a lower bound set by the transaction's own sequence field. Whether the coin is actually old enough is enforced by consensus, not by this program.
- The standard library is pulled from git without a `tag`. Pin a release before deploying, because the library's code is part of the address.