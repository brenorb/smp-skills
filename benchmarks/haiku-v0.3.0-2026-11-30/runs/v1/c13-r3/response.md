The contract compiles and its 24 offline execution tests pass. The custom signed digest from the spec is implemented but not verified by any test, so treat the spending path as unverified.

**Project:** `contract/` (created with `simplex init contract`). The spending program is `contract/simf/contract.simf`, and `simplex build` lists it in `src/artifacts/metadata.json`. I removed the scaffold's `p2pk.simf` and `p2pk_test.rs`.

**Interface**
- Deployment parameter: `SIGNER: Pubkey`. It must be instantiated with `9bef8d556d80e43ae7e0becb3a7e6838b95defe45896ed6075bb9035d06c9964`. I did not hardcode the literal, because the tests need a key whose secret they hold.
- Witness: `SIG: Signature`, a 64-byte BIP340 signature.
- No output count, payout, asset or fee-policy rules beyond what you specified.

**Implemented rules**
- `output_hash(0)` must exist (`unwrap`).
- `T = H(BE32(V) || inputs_hash || output_hash(0) || output_scripts_hash || input_utxos_hash)`, built with streaming SHA-256 jets.
- `M = H(genesis_block_hash || T || tap_env_hash || BE32(current_index))`, checked with `bip_0340_verify((SIGNER, M), SIG)`.
- `t = tx_lock_time()`. `elapsed = t - 1734967235` is 32-bit with borrow rejected. Widened to u64 with `multiply_32(elapsed, 1)`, then `ceiling = 1000 + elapsed` with overflow rejected.
- Requires `total_fee(asset 0) < ceiling`. Other assets are ignored.

**Validation (`contract/tests/contract.rs`, 24 tests, all passing via `simplex test --no-simplex --show-output --no-fail-fast`)**
- Fee ceiling: acceptance one below the ceiling, rejection at and above it, ceiling growth with lock time, fee sums across outputs, a fee in another asset ignored, and values past 2^32 at the u32 maximum lock time.
- Lock time: borrow below the epoch, zero lock, the height-lock range, and all-final sequences all reject.
- Output0 missing rejects.
- Real contract: a signature over the native sighash, an invalid signature, and a fixture-key signature against the deployed key all reject.
- Primitives: streaming SHA-256 with a BE32 prefix matches native SHA-256, and `multiply_32` widens correctly.

**Limitations**
- **Custom digest `M` is not tested.** I have no secret for `9bef…`. The native jets for `T` and `E` aren't exposed to Rust, and a probe can't return a `u256` because `main` must produce no output. So no test produces a valid signature for the real contract's digest.
- Acceptance tests use a test-only variant of the contract. Its one BIP340 check signs `jet::sig_all_hash()` instead of `M`. It exercises the fee, lock-time and output0 rules with valid signatures, but nothing about `M` itself.
- Not tested at all: that output1+ amounts can change freely, that output scripts are committed, that the version and input set are committed, and that the lock time is omitted from the digest. Those properties come from the digest, which is untested.
- The "missing output0" test runs against the variant, so it isolates the output0 rule. Against the real contract it would only reject because the signature is invalid.
- `simplex test` compiled the generated bindings. I did not run `cargo check --offline`, since you limited me to the Simplex CLI.