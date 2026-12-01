The covenant compiles and the project builds, but it is not validated. I wrote no execution tests, and six of the 17 branches always reject because I could not implement `safe_multiply`.

**Project:** `contract/`, with the policy in `contract/simf/contract.simf`. `simplex build` exits 0 and generates `src/artifacts/contract.rs` (`ContractProgram`) plus `metadata.json`. I removed the sample `p2pk` files.

**Interface**
- Deployment parameters: `ORACLE_KEY: Pubkey`, `CA`, `Y`, `N`, `YR`, `NR: u256`, `CPT: u64`, `E: u32`.
- Witnesses:
  - `SLOT: u8`
  - `PAD_A`…`PAD_X: u256`, with pairs equal (A=B, …, W=X)
  - `Y_IN_ABF/Y_IN_VBF`, `N_IN_ABF/N_IN_VBF`, `Y_OUT_ABF/Y_OUT_VBF`, `N_OUT_ABF/N_OUT_VBF: u256`
  - `ORACLE_SIG: Signature`, `OUTCOME: u8`
  - `TOKENS_BURNED: u64`, `BURN_TOKEN_ASSET: u256`, `PAIRS_BURNED: u64`
  - `ISSUE_N: u64`, which I added because the spec uses `n` in branches 1 and 3 without naming its source
  - `BRANCH`: nested `Either` tree of unit payloads, with the L/R paths from the spec

**Validation actually run**
- `simplex build`: exit 0, bindings generated.
- `tests/diagnose.rs` (`source_compiles`) passes, so the source type-checks under the project's own compiler.
- `simplex test --no-simplex --show-output`: exit 0, 1 test passed. That test is only the compile check, not behaviour.

**Not done / limitations**
1. **`safe_multiply` is fail-closed.** This build exposes `multiply_64` only as `u128`, with no `u128` comparison or extraction jet, so I could not implement the high-64-bit check. Every `B(n)` and `safe_multiply` call panics. Branches 1, 3, 9, 13, 14 and 15 therefore always reject, and the issuance and resolution lifecycles cannot complete.
2. **No acceptance or rejection tests.** The bundled fixture handles only one input and one output with explicit values. Covenant tests need a multi-input environment with confidential commitments, which I did not build.
3. **Unverified semantics.** Jet names and signatures were inferred from compiler diagnostics. The tapleaf/tapbranch/taptweak derivation, the `Left`=confidential and `Right`=explicit mapping, and the commitment parity convention are all unchecked against test vectors.
4. **Interpretation choices.** The eight blinding factors are read as YES/NO input and output pairs, used by whichever input or output holds that token. `ISSUE_N` is the extra witness noted above.