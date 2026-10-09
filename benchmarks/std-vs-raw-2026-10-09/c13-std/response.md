## Result: incomplete

Created and compiled the Simplex project at [fee_bump_policy](/Users/brenorb/code/PROJECTS/BLOCKSTREAM/smp-skills/benchmarks/std-vs-raw-2026-10-09/c13-std/workspace/fee_bump_policy).

Its interface is deployment parameter `SIGNER_KEY`—set it to the supplied key—and spend witness `SIGNATURE`. The program checks `tx_lock_time >= 1734967235` and verifies the signature against `sig_all_hash()`.

`simplex build` succeeded and metadata includes the intended contract. `simplex test --no-simplex --show-output` ran 6 execution tests; all passed. They cover lock-time boundaries, valid and invalid signatures, and rejection after changing an output amount.

This does **not** implement the requested policy: `sig_all_hash()` also commits to lock time and output amounts, so the signed transaction cannot be delayed or fee-bumped by changing them. The program also does not calculate total fees or enforce the fee ceiling. The positive signature tests use a fixture key; the supplied public key is covered only by an invalid-signature rejection because no private signing key was provided. Details are in [LIMITATIONS.md](/Users/brenorb/code/PROJECTS/BLOCKSTREAM/smp-skills/benchmarks/std-vs-raw-2026-10-09/c13-std/workspace/fee_bump_policy/LIMITATIONS.md).