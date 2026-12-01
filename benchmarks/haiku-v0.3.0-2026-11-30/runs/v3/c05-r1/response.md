The escrow is built and all 26 execution tests pass on the first run. The source is at `contract/simf/contract.simf`.

**Interface**
- No deployment parameters. Keys are fixed literals: A `79be667e…1798`, B `c6047f94…09ee5`, C `f9308a01…36f9`.
- One spender witness, `witness::PATH: Either<(Option<Signature>, Option<Signature>, Option<Signature>), Signature>`.
  - `Left((sigA, sigB, sigC))` is cooperation. Each present signature is verified as a BIP340 signature over `sig_all_hash()` with its slot's key. Exactly two slots must be present, and any invalid present signature rejects. There is no time restriction.
  - `Right(sigA)` is recovery. It requires `broken_do_not_use_tx_lock_distance() >= 1000` and a valid sender signature. No current-input age check is applied.
- Key C has no path of its own.

**Validation**
- `simplex build` succeeded. `src/artifacts/metadata.json` lists `contract.simf`, and `contract.rs` was generated.
- `simplex test --no-simplex --show-output`: 26 tests run, 26 passed, 0 skipped. The fixture from `skill/assets/contract_test_fixture.rs` was copied unchanged to `tests/common/mod.rs`.
  - Cooperation (12 tests): every two-signature pair accepts. Three signatures, zero, one, escrow-only, wrong-slot, and invalid-present-signature cases all reject. Acceptance holds across sequence 0, version 1 and large locktimes. Outputs are not constrained, but the signature covers them.
  - Recovery (14 tests): distance 1000 and above accepts, 999/1/0 rejects, disabled and time-based sequences reject, version 1 rejects. A qualifying sequence on another input accepts, and a sub-threshold or time-based or disabled one on another input rejects. The executing input's own age is not required. Wrong signer and invalid signature reject, and the signature covers outputs.

**Limitations and notes**
- Recovery uses the jet `broken_do_not_use_tx_lock_distance`. Its name says "do not use", but the request explicitly asks for the aggregate convention, so I used it. Execution tests cover the cases above; I did not check it against consensus.
- Execution tests run in the offline transaction environment only. No regtest or on-chain inclusion was tested.
- The contract imposes no deadline on cooperation, so both parties can still cooperate after recovery becomes available. It also places no restrictions on outputs or amounts, as the request does not state any.
- I edited `Cargo.toml` by hand to add `hex = "0.4"` as a dev-dependency, because `cargo add` was not available. The build and tests ran after that edit.
- I removed the scaffold `simf/p2pk.simf` and `tests/p2pk_test.rs`. I uncommented `[build]` in `Simplex.toml`. `skill/` and `toolbox/` were not modified.