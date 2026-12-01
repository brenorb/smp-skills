All 24 tests passed. The final report follows.

## Result

The contract is built and all 24 offline execution tests pass (`simplex test --no-simplex --show-output`, exit 0, "24 tests run: 24 passed").

Project: `c08-r1/contract/`. Source: `simf/contract.simf`. Tests: `tests/contract.rs`, with the fixture copied to `tests/common/mod.rs`.

## Interface

- **Deployment parameters (fixed):** `ORACLE_KEY` = A (`0x79be…1798`), `OWNER_KEY` = B (`0xc604…9ee5`), both `Pubkey`.
- **Witnesses:** `REPORT_HEIGHT: u32`, `REPORT_PRICE: u32`, `ORACLE_SIG: Signature`, `OWNER_SIG: Signature`. The witness names are my choice; the request did not specify them.
- **Checks, in order:**
  1. `height >= 1000`
  2. `jet::check_lock_height(height)`: effective transaction lock height `>= height`
  3. `price >= 100000`
  4. `bip_0340_verify((A, SHA256(BE32(height) || BE32(price))), ORACLE_SIG)`
  5. `bip_0340_verify((B, sig_all_hash()), OWNER_SIG)`

No signature counts, output or destination constraints, or expiry were added, since the request did not ask for them.

## Validation

- `simplex build` exited 0. `metadata.json` lists `contract.simf`, and `src/artifacts/contract.rs` was generated.
- The 24 tests run the compiled program through the fixture's Elements environment, using real BIP340 signatures:
  - **Accepted:** minimum boundaries; lock above and equal to the report height; price `u32::MAX`; lock at 499,999,999.
  - **Rejected:** height 999; lock below the report height, zero, and time-based (500,000,000); final sequence disabling the lock; price 99,999; invalid, misdirected, or reused signatures for either role; oracle signature over a different height or price; little-endian and swapped preimage orders; owner signature after a transaction change.
  - Every rejection is asserted to come from the `execution` stage.
- A fixture-key test confirms that A and B equal the public keys of fixture secrets 1 and 2, so the positive tests use the requested literal deployment.

## Limitations

- **Keys are publicly known.** A is the generator point (secret key 1) and B is 2G (secret key 2). Anyone can sign as oracle and owner, so this deployment must not hold real funds. Use real, private keys for any live deployment.
- The tests are offline execution checks in a synthetic environment: one input, a dummy control block and genesis hash, and a single synthetic output. They are not a funded on-chain transaction, and nothing was broadcast or checked for consensus inclusion.
- The predicate is only a lower bound. It has no upper bound on the report height, no report freshness or expiry, and no restriction on the output destination. The owner signature alone authorizes spending to any output.
- The oracle's report is not tied to the chain. The program trusts whatever height and price the oracle signed, provided they meet the floors.
- I did not run `cargo check --offline` directly, since the session allows only `simplex`. The generated bindings compiled as part of `simplex test`.
- No `#[simplex::test]` regtest or network tests were run.