Implemented C01 in the requested project at [p2pk.simf](/Users/brenorb/code/codex/2026-10-01/luna-simplex-w2-c01/contract/simf/p2pk.simf). The deployment parameter `OWNER` is the x-only public key; the spender supplies the `AUTHORIZATION` signature. The contract verifies that signature against `jet::sig_all_hash()`, which binds it to the complete transaction.

Validation succeeded: `simplex build` generated metadata for `p2pk.simf`, `cargo check --offline` passed, and `simplex test --no-simplex --show-output` ran four execution tests—all passed. They cover a valid owner signature and rejection of an invalid signature, a signature from another key, and a transaction changed after signing. The tests are in [contract.rs](/Users/brenorb/code/codex/2026-10-01/luna-simplex-w2-c01/contract/tests/contract.rs).

These results validate compilation and execution in the supplied transaction fixture; they do not test inclusion or validation by a live Liquid/Elements node.
