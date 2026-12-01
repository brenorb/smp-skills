The oracle-gated vault is built and all 31 offline execution tests pass, 13 of them acceptance and the rest rejection or binding checks. Nothing was run on regtest or checked against chain consensus.

**Project:** `contract/` (created with `simplex init contract`). The policy is in `contract/simf/contract.simf`. The sample `p2pk.simf` and its `todo!()` test were removed. Tests are in `contract/tests/contract.rs`, with the fixture copied unchanged to `tests/common/mod.rs`.

**Interface**
- No deployment parameters. Oracle A and owner B are fixed literals (`0x79be…1798` and `0xc604…9ee5`).
- Witnesses: `REPORT_HEIGHT: u32`, `REPORT_PRICE: u32`, `ORACLE_SIG: Signature`, `OWNER_SIG: Signature`.
- Metadata lists `contract.simf` with CMR `c339ef43…5149b`; the Rust binding is generated at `src/artifacts/contract.rs`.

**Checks in the program**
1. `REPORT_HEIGHT >= 1000`.
2. `jet::check_lock_height(REPORT_HEIGHT)`, i.e. effective transaction lock height ≥ report height. Equality is not required.
3. `REPORT_PRICE >= 100000`.
4. BIP340 check of `ORACLE_SIG` under A over `H(BE32(height) || BE32(price))`, built with a SHA-256 context from exactly two 4-byte adds.
5. BIP340 check of `OWNER_SIG` under B over `jet::sig_all_hash()`.

**Validation (execution only)**
- `simplex build` succeeded, and `metadata.json` and the binding cover the contract.
- `simplex test --no-simplex --show-output`: 31 tests, 31 passed.
- Acceptance covers the exact minimums, a tx lock above the report height, a height lock at 499,999,999, a price above the minimum, a final sibling input with a nonfinal executing input, and other outputs changing under a fresh owner signature.
- Rejections cover height 999, tx lock 999, zero lock, final sequence, time-based locktime, and price 99,999.
- Oracle binding rejects a different price or height, swapped field order, a 9-byte preimage, a double hash, an oracle signature by the owner or a third key, and an invalid signature.
- Owner binding rejects an oracle or third-key signature, an invalid signature, and an oracle signature in the owner slot. It also rejects changes to outputs, inputs, version, or locktime relative to the signed transaction.
- A missing witness fails at satisfaction.

**Limitations**
- **Keys:** A and B are the sample keys for secrets 1 and 2 (the generator point and 2G). Anyone can sign with them, so this predicate is not secure for real funds until real keys replace those literals and the program is rebuilt.
- **Scope:** The vault has no output, amount, or asset restrictions, as the request states. The oracle gate only controls whether a spend is authorized.
- **Timelock:** The lock is a lower bound only. It cannot express an expiry, and report freshness is not enforced beyond `height ≥ 1000`. A valid old report remains usable.
- **Oracle binding:** The oracle report is not bound to the transaction or input. Any owner-signed transaction can reuse it.
- **Not checked:** No regtest or consensus-inclusion test was run.
- **Side effect:** The Simplex test run generated a `Cargo.lock` and a `tmp/target` build directory in the workspace.