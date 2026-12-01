The contract compiles and the project's test target passes, but I did not get the acceptance/rejection execution tests running, so the policy's behavior is verified only by reading the source.

**Project:** `contract/` (created with `simplex init contract`)

**Interface**
- Deployment parameters: `SENDER: Pubkey` and `RECIPIENT: Pubkey`. The intended instance is A and B.
- Spend witnesses: `SENDER_SIG: Signature` and `RECIPIENT_SIG: Option<Signature>`.
- The contract's logic is in `simf/contract.simf`:
  - `SENDER_SIG` is always verified as a BIP340 signature by A over `jet::sig_all_hash()`.
  - `RECIPIENT_SIG = Some(sig)` (cooperation) also requires B's signature over the same digest, with no time or height restriction.
  - `RECIPIENT_SIG = None` (recovery) calls `jet::check_lock_height(1000)`, a lower bound on the effective absolute transaction height. Effective height is zero when all sequences are final or the lock time is a timestamp, so those fail.

**Validation performed**
- `simplex build` exits 0. `src/artifacts/metadata.json` covers `contract.simf`, and the binding `src/artifacts/contract.rs` is generated.
- `simplex test --no-simplex --show-output` passes 1 test, `generated_binding_embeds_transfer_contract`. It only checks that the generated source contains the expected witnesses and the height check. It is not an execution test.

**Not done: execution acceptance/rejection tests**
- The installed CLI is Simplex 0.3.0 with SimplicityHL 0.9.0, not the 0.0.12 documented in the skill. The bundled fixture (`assets/contract_test_fixture.rs`) does not compile against this API: `TemplateProgram::new_with_unstable`, `parameters()`, `witness_types()` and the two-argument `instantiate` are all missing or different.
- Compiler probing found no offline satisfy-and-execute path. The SDK's `Program::finalize` needs a PSET and a network setting.
- I ran out of session budget on API discovery and stopped. Nothing here was run.
- The drafted cases are saved but not compiled: `drafts/contract_execution_cases.rs.txt` (positive and negative cases, including height 999/1000 boundaries, final sequence, time locktime, invalid and swapped signatures, and altered transactions) and `drafts/common_fixture_mod.rs.txt` (the unmodified fixture). Both were written against the 0.0.12 fixture API.

**Limitations of the policy itself**
- Recovery's height check is a lower bound only, so the sender-only branch stays spendable at any height at or above 1000. Cooperation is also always available.
- The contract does not constrain outputs, amounts, or assets, since the request did not ask for that.
- `Cargo.toml` adds an unused `hex` dev-dependency, which the drafted fixture needs.