# Supervisor-only reference comparison

Sources were selected from `/Users/brenorb/code/PROJECTS/BLOCKSTREAM/anonymized-contract-implementations.md`, then fetched at the exact SimplicityHL commit in `manifest.json`. They were not supplied to Luna, and no benchmark answer was added to its skill. Original upstream licenses are included.

The policy vectors are adapted to upstream witness names and shape, using the same role keys (secrets 1, 2, 3) and transaction settings. Each source signs its own instantiated transaction digest, including its own CMR. Byte identity and source naming are not the comparison criteria. The supervisor's adapters alter only test encoding, not the source.

| Case | Reference checks | Result | Difference from Luna |
| --- | ---: | --- | --- |
| C01 | 5 | All pass | ABI names only. |
| C02 | 6 | All pass | Reference hardcodes the supplied hash; Luna supplies it as a deployment parameter. A changed deployment-hash vector does not apply to an immutable literal. |
| C03 | 13 | All pass | Reference fixes three example keys and takes a witness array; Luna parameterizes the three keys and may use individual slots. |
| C04 | 14 | All pass | Reference fixes example keys and uses a sender signature plus optional recipient signature; Luna uses an Either branch. Both have the disclosed transaction-lower-bound timeout and an always-available cooperative path. |
| C05 | 42 | 41 pass, 1 fail | Reference uses a deprecated transaction-wide relative-lock jet and accepts an unrelated input's delay; Luna checks the current input. |

C05 counterexample: transaction version 2, current input sequence 0, other input sequence 1000, sender-only refund signed over the complete digest. The reference accepts; the requested current-UTXO delay and Luna implementation reject. See `C05-execution.json`. The upstream source itself labels the jet `broken_do_not_use_check_lock_distance`.

These are transaction predicate checks, not a funded-chain/regtest inclusion test. C04's transaction `nLockTime` comparison does not establish availability at exactly current chain height 1000, and C05's sequence predicate does not directly measure live UTXO age. No unsupported automatic expiry is inferred.

Run `python3 scripts/compare_references.py` from the repository root to reproduce the frozen source comparison. Source revisions remain fixed; the script does not download newer references.
