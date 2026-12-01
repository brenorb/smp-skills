# Pending execution tests (not compiled)

`policy_tests.rs` and `common/mod.rs` are the 2-of-3 acceptance/rejection tests and the
offline execution harness copied from the skill's fixture. They are NOT part of the
test suite because the fixture targets SimplicityHL 0.7.2 while the provisioned
Simplex 0.3.0 CLI uses SimplicityHL 0.9.0. Missing in 0.9.0 (per compile diagnostics):
`TemplateProgram::new_with_unstable`, `parameters()`, `witness_types()`, the 1-argument
`instantiate` returning `Arc<Node<WithNames<Commit>>>` (no `satisfy`/`redeem`/`finalize`),
and `BlockHash::all_zeros`. To run them, port `common/mod.rs` to the 0.9.0 API and move
both files back under `tests/` (`tests/contract.rs` and `tests/common/mod.rs`).
