## Implemented

Created the Simplex project with `SENDER` and `RECIPIENT` public key parameters, and an `AUTHORIZATION` witness:

- `Left((sender_signature, recipient_signature))` requires valid signatures from both keys.
- `Right(sender_signature)` requires the sender’s valid signature and transaction lock height of at least `1000`.

The contract is in [payment.simf](/Users/brenorb/code/codex/2026-10-01/luna-simplex-w1-c04/contract/simf/payment.simf); executable acceptance and rejection cases are in [contract.rs](/Users/brenorb/code/codex/2026-10-01/luna-simplex-w1-c04/contract/tests/contract.rs).

**Validation passed:** `simplex build` generated metadata and a binding for `payment.simf`; all 7 offline execution tests passed; `cargo check --offline` passed.

## Deadline limitation

Simplicity cannot read current chain height or enforce an upper deadline. The sender’s refund path is enforced as a minimum transaction lock height, while the two-signature path remains usable after height `1000`. So this implements the closest expressible design, but cannot make cooperative spends expire at the deadline.

The tests execute the contract against transaction environments; they do not validate blockchain inclusion. Consensus separately governs when a height-locked transaction can be included, including the active locktime requirements.
