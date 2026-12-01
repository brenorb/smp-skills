The contract compiles and its artifacts are covered, but I did not run any acceptance or rejection tests. The 2-of-3 policy has no execution coverage, so it is unverified beyond compilation.

**Project:** `contract/` (created with `simplex init contract`)
- `simf/contract.simf`: the policy. Witnesses `SIG_A`, `SIG_B`, `SIG_C` are `Option<Signature>`. Each present signature is checked with `jet::bip_0340_verify((pk, jet::sig_all_hash()), sig)` against the fixed key literal A, B or C. The total of present slots must equal 2 (`jet::eq_8`). A present invalid signature fails verification and rejects.
- Keys are fixed literals in the source, not parameters. The contract takes no deployment arguments.
- I removed the sample `p2pk` contract and test.

**Validation:**
- `simplex build` exited 0. `src/artifacts/metadata.json` lists `contract.simf` with CMR `e7a4c77f…2c52`, and the Rust binding was generated.
- `simplex test --no-simplex --show-output`: 2 passed, 0 failed. The tests in `tests/artifacts.rs` check that the binding embeds the 2-of-3 source and that its CMR matches the build metadata. They do not execute the predicate.

**Not done:**
- No acceptance/rejection execution tests. The skill's offline fixture (`tests/common/mod.rs`) targets SimplicityHL 0.7.2, but the CLI provides 0.3.0, which uses SimplicityHL 0.9.0. Compile probes showed `TemplateProgram::new_with_unstable`, `parameters()`, `witness_types()`, and `BlockHash::all_zeros` are missing. The instantiated node has no `satisfy`, `redeem`, or `finalize`, and I could not find a satisfy/execute path before the time budget ran out.
- The drafted policy tests are in `contract/pending/policy_tests.rs` with the adapted-but-broken harness in `pending/common/mod.rs`. They cover all 8 presence subsets, invalid-signature and wrong-key cases, and a mutated-output case. They are not compiled. `pending/README.md` explains what to port.
- The skill's references describe Simplex 0.0.12. The provisioned CLI is 0.3.0, and I kept the initializer's `smplx-std = "0.3.0"` to avoid breaking offline resolution.
- I did not modify `skill/` or `toolbox/`.