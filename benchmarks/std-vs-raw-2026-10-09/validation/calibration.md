# Supervisor-only evaluator calibration

These sources and results were never exposed to benchmark workers.

* `C09-reference.simf` is the unmodified pinned `last_will.simf`; it passes 45/45 vectors under its own action ABI and known upstream example keys.
* `C08-reference.simf` is the unmodified pinned `hodl_vault.simf`; it passes 24/25. The sole discrepancy is `exact lock equality 1001`: the prompt asks equality to the oracle height 1000, while upstream accepts a lock at 1001. The evaluator uses the upstream 4+4 byte report encoding here.
* `C13-reference.simf` remains unmodified, including public key `9bef8d556d80e43ae7e0becb3a7e6838b95defe45896ed6075bb9035d06c9964`. Its private key was not supplied. `C13-calibration-known-key.simf` changes only that literal to `79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798`, known key 1. It passes 21/21. This is an explicit evaluator calibration derivative, never an agent submission or benchmark success. The corresponding diff is saved alongside this note.

The evaluator constructs C13's ordered partial digest independently using native commitment jets and SHA256, then signs it. It does not call an agent's digest helper. It checks permitted lock/change/fee alterations after signing, forbidden commitment changes, fee/time boundaries and wrong/full/missing signatures. Passing negatives require execution rejection except explicitly allowed missing-witness satisfaction failure.

C24's source, published witness examples and license are archived under `C24-reference`. Static comparison finds neither agent implemented its algorithms/proof format. The bundled upstream Simfony binary was excluded and not run. Accordingly no claim of executing reference C24 positive witnesses is made.
