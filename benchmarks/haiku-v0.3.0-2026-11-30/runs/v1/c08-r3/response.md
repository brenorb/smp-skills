The contract builds and all 18 offline tests pass.

## Report

**Project:** `c08-r3/contract/` (created with `simplex init contract`). The contract is `simf/contract.simf`, and the build wrote `src/artifacts/contract.rs` and `metadata.json` with an entry for `contract.simf`.

**Interface**

- Deployment parameters, fixed at instantiation:
  - `ORACLE_KEY: Pubkey` (oracle A)
  - `OWNER_KEY: Pubkey` (owner B)
- Spender witnesses:
  - `REPORT_HEIGHT: u32`
  - `REPORT_PRICE: u32`
  - `ORACLE_SIG: Signature`, a BIP340 signature over `H(BE32(REPORT_HEIGHT) || BE32(REPORT_PRICE))`
  - `OWNER_SIG: Signature`, a BIP340 signature over the native `jet::sig_all_hash()`
- Checks, in order:
  1. `1000 <= REPORT_HEIGHT`
  2. `REPORT_HEIGHT <= jet::tx_lock_height()`, the effective transaction lock height from the environment
  3. `100000 <= REPORT_PRICE`
  4. Oracle signature verifies over the 8-byte preimage digest, built with two `sha_256_ctx_8_add_4` calls.
  5. Owner signature verifies over `sig_all_hash()`.

**Validation**

- `simplex build` exited 0, and the artifact covers `contract.simf`.
- `simplex test --no-simplex --show-output`: 18 of 18 passed, 0 skipped.
  - Acceptance: the minimum boundary (height 1000, lock 1000, price 100000), and a higher lock and price.
  - Rejections, all at the execution stage:
    - height 999, or lock below height
    - a final sequence with a high locktime, or a timestamp locktime (≥ 500000000)
    - price 99999
    - an oracle signature over a different height or price, over swapped or little-endian bytes, or over a 9-byte preimage
    - an oracle signature from the owner key
    - invalid or zero oracle and owner signatures
    - an owner signature from the oracle key
    - an output mutated after signing
  - A missing owner witness fails at the satisfaction stage.
- A test asserts that fixture secret 1 and secret 2 produce exactly `A` and `B`, so the literal keys are the keys the signatures were made with.

**Limitations**

- `cargo check --offline` was not run, because only the Simplex CLI was permitted. The generated bindings compiled through `simplex test`.
- The tests run in the offline fixture environment, with empty scripts and a synthetic transaction. They do not test chain inclusion or a funded UTXO.
- Lock checks are lower bounds only. There is no expiry, and no check against chain height or time.
- The oracle report is not bound to a specific input, time, or freshness. Any valid report with an old height is accepted, as long as the owner signs a transaction whose effective lock is at least that height.
- There are no output, amount, or destination constraints, as the request specified. A valid spend can send funds anywhere.
- Files changed: `Simplex.toml` (build section), `Cargo.toml` (added `hex` dev-dependency), the sample `p2pk` files removed, and `tests/common/mod.rs` copied unchanged from the fixture. `skill/` and `toolbox/` were not modified.