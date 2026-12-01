The contract builds, but it is incomplete: the recovery path is a fail-closed placeholder and no execution tests ran.

**Project:** `contract/` (created with `simplex init contract`). The program is `contract/simf/contract.simf`. `simplex build` covers it in `src/artifacts/metadata.json` (default-argument CMR `ad77a495…27f9`) and generates `src/artifacts/contract.rs`. I removed the sample `p2pk` source and the `todo!()` test.

**Interface**
- Deployment parameters: `param::SENDER` (A), `param::RECIPIENT` (B), `param::ESCROW` (C), all `Pubkey`. I did not instantiate them with the A/B/C literals.
- Spend witness: `witness::PATH : Either<(Option<Signature>, Option<Signature>, Option<Signature>), Signature>`.
  - `Left(slots)` is cooperation. Slots are A, B, C in order. Each present signature is verified over `jet::sig_all_hash()` against its key, an invalid present signature rejects, and the count of present signatures must equal exactly 2. There is no time lock. The escrow key can only count inside this branch.
  - `Right(sig)` is recovery. It verifies the sender signature, then calls `panic!()`.

**Incomplete: recovery**
- Recovery requires an aggregate relative block distance of at least 1000 across all inputs. This toolchain has no jet for that. `jet::tx_lock_distance` and `jet::check_lock_distance` are both rejected as non-existent. The only sequence jet available is `parse_sequence(current_sequence())`, which checks the current input only and is excluded by the request.
- Recovery therefore always rejects after the signature check. This fails closed, but it is a stub for that branch and should be replaced once an aggregate jet exists.

**Validation**
- Build: passes, with the contract present in metadata.
- Tests: none were run. `simplex test --no-simplex --show-output` reports 0 tests and exit 4.
- The skill's test fixture targets the SimplicityHL 0.7.2 API. The installed CLI is Simplex 0.3.0 with SimplicityHL 0.9.0, where `TemplateProgram::new`, `instantiate`, and `satisfy` differ. I got as far as `CompiledProgram::new(src, args, bool, hinter) -> Result` and `satisfy -> Result`, but did not finish an execution harness, so I removed the non-compiling fixture copy.
- Not validated: acceptance and rejection of the cooperation path, the recovery path, and the literal A/B/C keys.

**Version mismatch:** the skill documents Simplex 0.0.12, but the installed CLI is 0.3.0, and `init` wrote `smplx-std = "0.3.0"` rather than the pinned `=0.0.12`. I did not change `skill/` or `toolbox/`.