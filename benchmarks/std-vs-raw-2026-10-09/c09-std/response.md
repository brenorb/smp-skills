Created [the Simplex project](/Users/brenorb/code/PROJECTS/BLOCKSTREAM/smp-skills/benchmarks/std-vs-raw-2026-10-09/c09-std/workspace/will_vault). Its parameters are `INHERITOR_KEY`, `COLD_KEY`, and `HOT_KEY`; `PATH` selects the inheritor, cold, or hot signature branch.

The inheritor branch requires a block based relative sequence of at least 25,920 and transaction version 2 or later. The cold key can spend without a delay. The hot branch requires output 0’s script hash to match the current contract, exactly two outputs, and a fee output at index 1.

`simplex build` succeeded, and generated metadata includes `contract.simf`. `simplex test --no-simplex --show-output` ran six tests, all passing. They cover authorized spends, the delay boundary and invalid sequence cases, wrong role keys, and hot refresh output restrictions.

**Limitations:** The hot branch preserves the contract script commitment, but does not require output 0 to retain the input’s asset or amount. Relative delay is enforced through transaction sequence rules and consensus; these execution tests do not verify blockchain inclusion or UTXO age.