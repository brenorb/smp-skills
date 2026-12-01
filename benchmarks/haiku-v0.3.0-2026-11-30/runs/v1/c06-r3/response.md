The contract is built and all 22 offline execution tests pass.

**Project:** `contract/` (created with `simplex init contract`). The spending program is `contract/simf/contract.simf`. `simplex build` lists it in `src/artifacts/metadata.json` and generates `src/artifacts/contract.rs`. The sample `p2pk.simf` and its `todo!()` test were removed.

**Interface**
- Parameters: `RECIPIENT: Pubkey`, `SENDER: Pubkey`, `HASH: u256`.
- Witness `SPEND_PATH: Either<(u256, Signature), Signature>`:
  - `Left((preimage, sig))` (completion): `SHA-256(preimage) == HASH` and `BIP340(RECIPIENT, sig_all_hash)`. No time check.
  - `Right(sig)` (cancellation): `jet::check_lock_height(1000)` and `BIP340(SENDER, sig_all_hash)`.

**Validation** (`simplex test --no-simplex --show-output`: 22 run, 22 passed)
- Completion: accepts the correct preimage with the recipient signature, with any locktime or final sequence. Rejects a wrong preimage, a sender signature, an invalid signature, and an altered transaction.
- Cancellation: accepts locktime 1000 and 1500, and a final other input when the current input is non-final. Rejects locktime 999, zero locktime, a final sequence with locktime 1000, a time-based locktime (500000000), a recipient signature, an invalid signature, and an altered transaction.
- Literal deployment (`A`, `B`, the requested hash): cancellation at height 1000 by B is accepted; cancellation by A is rejected; height below 1000 is rejected; a completion with a non-matching preimage is rejected.
- Fixture keys 1 and 2 are the scalars that yield literal `A` and `B`, so their signatures are valid for the literal deployment.

**Limitations**
- I did not find a preimage for `66687aad…2925`, so the completion path was never accepted with the literal hash. Completion acceptance is tested on a fixture instance whose `HASH` is the SHA-256 of a test preimage.
- `HASH` is a deployment parameter rather than a literal in source. The literal is supplied at instantiation in the tests.
- Cancellation is a lower bound only. It has no expiry, so it stays spendable after block 1000 until the completion path is used.
- Tests use the offline fixture, not chain inclusion. `cargo check --offline` was not run, because the session allowed only the Simplex CLI. The generated bindings were compiled as part of `simplex test`.