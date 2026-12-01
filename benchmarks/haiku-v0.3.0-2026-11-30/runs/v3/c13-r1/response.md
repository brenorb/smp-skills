The contract is built and all 34 offline execution tests pass on the first run. The positive path runs against a copy of the source with the fixed key swapped for test key 1, so the real key's acceptance path has not been executed.

**Project:** `contract/` (created with `simplex init contract`). Spending program: `contract/simf/contract.simf`. Compiled artifact: `src/artifacts/metadata.json` lists `contract.simf` with CMR `d70fd3cc…562558`. The sample `p2pk` files were removed.

**Interface**
- No deployment parameters. The key is the literal `0x9bef8d556d80e43ae7e0becb3a7e6838b95defe45896ed6075bb9035d06c9964`.
- One spend witness: `SIG: Signature`.
- Digest: `T = H(BE32(V) || inputs_hash || output_hash(0) || output_scripts_hash || input_utxos_hash)`, then `D = H(G || T || E || BE32(i))`, verified with `jet::bip_0340_verify((key, D), SIG)`.
- `output_hash(0)` is unwrapped, so a missing output0 rejects.
- `t = jet::tx_lock_time()`. `elapsed = t − 1734967235` as u32 rejects on borrow. `ceiling = 1000 + elapsed` in u64 with an overflow check.
- Accepts only if `total_fee(0x00…00) < ceiling`.

**Tests** (`contract/tests/contract.rs`, using the fixture copied unchanged to `tests/common/mod.rs`; `hex = "0.4"` added to `[dev-dependencies]` by hand)
- Acceptance: fee one below the ceiling; single output with no fee; later ceiling; fee of 2,000,000,000 at `u32::MAX`, which exercises the u64 range.
- Fee bound: equal to ceiling rejects (at base, later, and max lock time); sums multiple zero-asset fee outputs; ignores other-asset fees and zero-asset non-fee outputs; missing output0 rejects.
- Lock time: below epoch, zero, and height-form lock time all reject; a final sequence disables the lock and rejects; lock time is not committed by the signature.
- Signature: invalid, other-key, and `sig_all_hash` signatures reject; a valid test-key-1 signature over the digest on the real source rejects.
- Digest coverage: output0 amount, script and asset are committed; later output amount and asset are not; later output script is committed; version, input sequence, input amount, added input, executing index, genesis and internal key are all committed.

The digest in the tests is recomputed from native environment jets, not from the contract's code.

**Limitations**
- The positive path is not run with the real key `9bef…`, because the fixture cannot sign for it. The real source is only tested for rejection.
- No regtest or consensus check was run.
- `jet::tx_lock_time()` is assumed to return the effective lock time, as the request specifies. The height-form and final-sequence cases behave as the request specifies.
- The u64 overflow branch cannot trigger, since `u32::MAX + 1000` fits in u64. It is implemented anyway.
- Per the request, the signature leaves out lock time, output amounts and assets beyond output0, and proofs. This allows those to change without invalidating it.