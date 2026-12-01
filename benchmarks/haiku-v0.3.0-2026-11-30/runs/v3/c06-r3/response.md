The contract is built and all 17 execution tests pass.

**Project:** `contract/` (created with `simplex init contract`). The spending program is `contract/simf/contract.simf`. I removed the generated sample `p2pk.simf` and its dummy test, and copied the bundled fixture unchanged to `tests/common/mod.rs`. Test cases are in `tests/contract.rs`. I added `hex = "0.4"` under `[dev-dependencies]` for the fixture.

**Interface**
- No deployment parameters. A (`79be667e…`), B (`c6047f94…`) and the hash (`66687aad…`) are literals in the program.
- One witness, `PATH: Either<(u256, Signature), Signature>`:
  - `Left((preimage, sig))`, completion: `SHA256(preimage)` must equal H, and `sig` must be a valid BIP340 signature by A over `jet::sig_all_hash()`. No time check.
  - `Right(sig)`, cancellation: `jet::le_32(1000, jet::tx_lock_height())` must hold, and `sig` must be a valid signature by B over `sig_all_hash()`.
- `jet::tx_lock_height()` is the effective transaction height. It is zero when all sequences are final or when the locktime is a time value, so those cases fail the 1000 check.

**Validation**
- `simplex build` exited 0. `metadata.json` lists `contract.simf` with CMR `1cc7a523…`, and `src/artifacts/contract.rs` was generated.
- `simplex test --no-simplex --show-output`: 17 run, 17 passed, 0 failed. This is offline execution in the Elements transaction environment with real Schnorr signatures, not regtest.
- Completion covers: the valid preimage with A's signature at several locktimes and sequences; wrong preimage; B's signature; an invalid signature; and a changed output set.
- Cancellation covers: height 1000 (accept), 1001 and a large locktime (accept), 999 and 0 (reject), a height of 1000 with only final sequences (reject), a time-based locktime of 500000000 (reject), A's signature (reject), an invalid signature (reject), and a changed output set (reject).
- `literals_match` checks that key 1 is A, key 2 is B, and that SHA256 of 32 zero bytes is H.

**Findings and limitations**
- The preimage that satisfies H is 32 zero bytes, so it is public knowledge and is not a real secret. Completion still needs A's signature, but the hash lock adds no protection beyond that signature.
- Cancellation has no expiry. B can cancel at any time once the 1000 height lock is met, and A can complete at any time, so the two paths can race. The request did not ask for a deadline, and a predicate cannot enforce one.
- The program cannot read chain height. The 1000 check only constrains the transaction's own lock, and node inclusion at that height is a consensus matter outside this program.
- I did not run regtest or any consensus-level validation.