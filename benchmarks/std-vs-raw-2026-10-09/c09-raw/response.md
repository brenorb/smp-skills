Created the project at [will_vault](</Users/brenorb/code/PROJECTS/BLOCKSTREAM/smp-skills/benchmarks/std-vs-raw-2026-10-09/c09-raw/workspace/will_vault>).

**Interface:** `INHERITOR_KEY`, `COLD_KEY`, and `HOT_KEY` are deployment parameters. `SPEND` selects the cold key, delayed inheritor, or hot refresh branch. The inheritor branch requires a version 2+ transaction with a block-based relative sequence of at least 25,920. The hot branch requires exactly two outputs, output 0’s script hash to match the current script hash, and output 1 to be a fee.

**Validation:** `simplex build` succeeded, and generated metadata includes `contract.simf`. `simplex test --no-simplex --show-output` ran six acceptance/rejection tests; all passed. Tests are in [contract.rs](/Users/brenorb/code/PROJECTS/BLOCKSTREAM/smp-skills/benchmarks/std-vs-raw-2026-10-09/c09-raw/workspace/will_vault/tests/contract.rs).

**Limitations:** Output 0’s script commitment is preserved, but its asset and amount are not constrained; if “same protected output” means preserving those too, that part is incomplete. Relative-lock tests check transaction fields; they do not prove block inclusion or actual UTXO age.