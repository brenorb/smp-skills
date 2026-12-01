The contract builds and 19 offline tests pass, but the signature path is never exercised with a valid signature, so the core acceptance case is unverified.

**Project:** `contract/` (created with `simplex init contract`). The spending program is `contract/simf/contract.simf`. `simplex build` exits 0 and emits `src/artifacts/metadata.json`. I removed the scaffold's `p2pk.simf` and dummy test.

**Interface**
- Deployment parameter: `param::KEY: Pubkey`. The requested instance is `0x9bef8d556d80e43ae7e0becb3a7e6838b95defe45896ed6075bb9035d06c9964`. I kept it as a parameter so tests can instantiate with a fixture key.
- Witness: `witness::SIG: Signature`, a BIP340 signature over `H(G || T || E || BE32(i))`, where `T = H(BE32(V) || inputs_hash || output_hash(0) || output_scripts_hash || input_utxos_hash)`.
- Rules, in order: output0 must exist (`unwrap(jet::output_hash(0))`); the signature must verify; `t = jet::tx_lock_time()` (effective); `elapsed = t - 1734967235` with borrow rejected; `ceiling = 1000 + elapsed` in 64 bits with overflow rejected; `jet::total_fee(0x00…00) < ceiling`. Other assets' fees are not counted.

**Bug found and fixed:** `jet::left_extend_32_64` sign-extends, so any `elapsed` with bit 31 set produced a huge ceiling. I switched to `jet::left_pad_low_32_64` (zero-extension). A boundary test at `elapsed = 2^31` and the 0xFFFFFFFF case now pass.

**Validation:** `simplex test --no-simplex --show-output --no-fail-fast` ran 19 tests, all passing. They cover:
- Effective lock time: below-epoch and height-range values borrow; a final sequence yields zero and rejects; a nonfinal sequence activates the lock.
- Fee ceiling: exact boundaries at 999/1000/1001; 64-bit boundary at 0xFFFFFFFF; the bit-31 case; non-native fees excluded.
- Output0 missing rejects.
- Requested key literal instantiates; a fixture-key signature and a zero signature are rejected; a missing witness fails at satisfaction; a signature over the native `sig_all_hash` is rejected.

**Limitations**
- **No valid-signature acceptance path is tested.** The harness cannot produce a signature over the custom digest. A probe that outputs the digest fails because `main` must be unit, and I found no way to read the value back. Consequently the `T`/`H(G||T||E||i)` construction, the commitment behavior (output-amount changes allowed, output-script changes rejected, lock time not committed), and the positive path are unverified.
- The timing and fee tests run on a derived variant: the real source with the key param, witness and `bip_0340_verify` lines removed. The rest of the code is unchanged, but these tests do not run the exact deliverable.
- The requested key's secret is not available, so no positive test uses it.
- Fee and lock-time behavior was checked only against the fixture's transaction shapes (explicit empty-script fee outputs, one input). `genesis_block_hash`, `tap_env_hash` and the hash jets were not checked semantically.
- `cargo check --offline` was not run, since direct Cargo was not permitted. `simplex test` did compile the generated bindings.