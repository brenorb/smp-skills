

Complete. Final state verified.

## Report: C05 three-party escrow (`escrow/`)

### Interface

**Contract** `escrow/simf/escrow.simf` (SimplicityHL, compiled by pinned Simplex 0.0.12 / SimplicityHL 0.7.2):

- **Parameters** (deployment arguments): `SENDER: Pubkey`, `RECIPIENT: Pubkey`, `ESCROW: Pubkey`, `DELAY: Distance` (u16; 1000 in tests). Keys never come from witnesses.
- **Witness**: single `SPEND: Either<(Option<Signature>, Option<Signature>, Option<Signature>), Signature>`
  - `Left((s, r, e))` — cooperative agreement: each *present* signature is verified against the full-transaction digest (`jet::sig_all_hash()`, BIP340) **before** counting; the count must equal **exactly 2** (a third present valid signature rejects).
  - `Right(sig)` — refund: `sig` must verify under `SENDER`, and the current input must carry a relative block delay ≥ `DELAY`.
- **Timelock**: tx version ≥ 2; current-input `nSequence` must be non-final (`≤ 0x7fffffff`, so BIP112 disable-bit and final sequences are rejected outright), parse via `jet::parse_sequence` to a block-based distance ≥ `DELAY` (time-based units reject). Only the current input counts; other inputs' sequences are ignored.
- **ABI quirk (verified empirically)**: the pinned literal parser accepts exactly *one* value as a sum-constructor payload, so the agreement witness is `Left((…))` — the tuple needs its own parentheses. `Left(a, b, c)` fails with "Function `Left` was called but not defined".

### Validation (executed)

- `simplex build`: exit 0; `src/artifacts/metadata.json` contains `escrow.simf` (CMR `db1c70b4…`, flattened source) and generated `EscrowProgram` binding — no silently-skipped source.
- `simplex test --no-simplex --show-output` (compiles the whole crate incl. generated artifacts; the permitted stand-in for `cargo check --offline`): **24/24 passed, exit 0** — `escrow/tests/escrow_test.rs` executes the real predicate against a real Elements transaction environment with genuine BIP340 signatures (fixture `tests/common/mod.rs` copied unmodified from the skill asset):
  - Accept: all three 2-of-3 key pairs (agreement, immediate — no sequence gate); refund at exactly 1000 and above (2000).
  - Reject, all at execution stage: agreement with 3 / 1 / 0 signatures, each key alone (incl. **escrow alone**), invalid present signature, extra invalid third signature, altered output after signing; refund below delay (999), standard `0xfffffffe` (254 blocks), time-based sequence, disabled-bit sequence, final sequence, version-1 tx, invalid signature, non-sender key, another input's delay not counting, altered output.

### Limitations

1. **No deadline**: the refund branch is a lower bound only — "after 1000 blocks" is enforced by consensus relative locktime on the encoded sequence (the program cannot read current height or UTXO age). The agreement branch has no time gate at all and remains usable indefinitely after the delay passes, until the UTXO is spent by any authorized path (e.g., the refund). Strict expiry is not expressible in a standalone predicate.
2. **Execution tests ≠ chain inclusion**: tests exercise the program against a synthetic 1-output tx with empty scripts/synthetic UTXOs; they prove the predicate's accept/reject logic, not that a node will include a transaction at a boundary height.
3. **Test keys** are deterministic fixture keys 1–3 (`@PK1..3`); real deployment uses the actual three key pairs as arguments. The "exactly 2" threshold is fixed in the contract as requested (not parameterized); only the delay is a deployment parameter.
4. **No covenant restrictions**: outputs are unconstrained — the spend may send any asset/amount anywhere, since the request asked for signature gating only.
