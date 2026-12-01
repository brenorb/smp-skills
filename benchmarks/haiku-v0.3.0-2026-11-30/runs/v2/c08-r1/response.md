The contract builds and all 26 offline execution tests pass. Everything is in `/private/tmp/claude-501/-Users-brenorb-code-PROJECTS-BLOCKSTREAM-smp-skills/63e87847-b175-4ea0-ab77-53f4a0cce17b/scratchpad/bench/runs/v2/c08-r1/contract`.

## Interface

Source: `simf/contract.simf`. The generated artifact is `src/artifacts/contract.rs`, and it is listed in `metadata.json`.

- **Fixed in the program:** oracle A `0x79be667e…1798` and owner B `0xc6047f94…9ee5`, as literals. No deployment parameters.
- **Witnesses:**
  - `REPORT_HEIGHT: u32`
  - `REPORT_PRICE: u32`
  - `ORACLE_SIG: Signature`, a BIP340 signature by A over `SHA256(BE32(REPORT_HEIGHT) || BE32(REPORT_PRICE))`, using `sha_256_ctx_8_add_4` twice.
  - `OWNER_SIG: Signature`, a BIP340 signature by B over `jet::sig_all_hash()`.
- **Checks, in order:**
  1. `REPORT_HEIGHT >= 1000`
  2. `jet::check_lock_height(REPORT_HEIGHT)`, which requires the effective transaction lock height to be at least the report height
  3. `REPORT_PRICE >= 100000`
  4. The oracle signature verifies
  5. The owner signature verifies

Nothing else is restricted: no outputs, amounts, version, input count or fee checks.

## Validation

- `simplex build` exited 0, and the artifact coverage was confirmed.
- `simplex test --no-simplex --show-output` reported 26 tests run, 26 passed.
- The tests use the bundled fixture, copied unchanged to `tests/common/mod.rs`. They cover:
  - **Acceptance:** the exact boundaries; a lock above the report height; higher height and price; `u32::MAX` price; a nonfinal sequence on another input; and altered outputs, version and extra inputs.
  - **Rejection, each checked at the execution stage:** height 999 and 0; price 99999; lock below the report height; zero lock; a time-based locktime; all sequences final; an oracle signature for another height or price; a little-endian preimage; a non-oracle key or the owner's signature in the oracle slot; an invalid oracle signature; an invalid owner signature, a key other than B, or the oracle key as owner; and an owner signature over a different locktime, outputs or inputs.

I added `hex = "0.4"` under `[dev-dependencies]` and removed the sample `p2pk` program and test.

## Limitations

- **The keys are public sample keys.** A and B are the generator point and 2G, so anyone can produce valid signatures for them. The vault must not hold real funds with these keys.
- The contract cannot check the current chain height or the age of the report. The lock check is a lower bound on the transaction's own locktime, which is enforced by consensus, not a deadline.
- Execution tests check the transaction fields. They do not prove node inclusion at a particular height.
- No regtest spend was run, so the funded-spend path is untested.