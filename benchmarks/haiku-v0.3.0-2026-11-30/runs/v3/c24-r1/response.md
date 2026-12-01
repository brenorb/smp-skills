The verifier is implemented in `contract/simf/contract.simf`, compiles, and passes all 18 offline execution tests (`simplex test --no-simplex --show-output`, exit 0, 85 s).

**Interface**
- No `param::` values. One witness, `PROOF`, typed exactly as the request's proof tuple: `(u256 digest, (u128 seed, u128 expected_root), Either<Stateful, Stateless>, u128 unselected_root)`.
- `Left` = stateful, `Right` = stateless. The stateful and stateless shapes are the `type` aliases `Stateful`, `Stateless`, `Ots`, `Part`, `Forest`, `Layer`.
- Acceptance is `assert!` on `H(P || A(0,0,0,16,…) || left || right) == expected_root`, with left/right ordered as the request specifies.

**Validation**
- Build: `simplex build` succeeded and `src/artifacts/metadata.json` contains `contract.simf` with the full program.
- Tests, all executed in the transaction environment:
  - Stateful acceptance: q=0 with an empty path, q=5 with 3 siblings, q=207 (the `h=1, right=true` branch), q=300 (the wrapped `207-q` branch).
  - Stateful rejection: wrong digest, tampered counter, tampered chain value, tampered path, wrong unselected root, wrong seed, wrong expected root, wrong key index.
  - Stateless acceptance, plus rejection for wrong digest, tampered layer path, tampered forest secret, wrong unselected root, and a nonzero sixth index.
- The test file contains its own signer, written independently of the SimplicityHL code. It uses the counter grinding needed for digit sum 140 and a real 4096-leaf upper-layer tree, which the stateless branch requires.

**Limitations and decisions**
- **Public key is spender-supplied.** The request puts `(seed, expected_root)` inside the proof tuple, so I kept it as witness. A deployment that needs a fixed key would have to move those two values to parameters. I did not make that change.
- **Signer shares my reading of the spec.** The tests check that the program and my signer agree. A misreading shared by both would not be caught.
- **Not tested:** digit-sum rejection as an isolated case, the 511-entry stateful path, multi-level stateless trees beyond the one honest structure, and any regtest or chain inclusion.
- **Project changes:** rewrote `Simplex.toml` with the `[build]` section, removed the scaffold `p2pk.simf` and dummy test, and added `hex = "0.4"` as a dev-dependency, which the fixture requires.
- `skill/` and `toolbox/` are unchanged.