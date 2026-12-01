The contract compiles, but I did not get the execution tests to run. The test suite currently fails to compile, so no acceptance or rejection case has been executed.

**Interface** (`contract/simf/contract.simf`, compiled by `simplex build`; `src/artifacts/metadata.json` lists `contract.simf` with CMR `1b29324c…4d1940`)
- Deployment parameters: `param::KEY_A` (inheritance), `param::KEY_B` (cold), `param::KEY_C` (refresh). Pubkey type.
- Witness: `witness::PATH: Either<Signature, Either<Signature, Signature>>`.
  - `Left(sig)`: inheritance, verified with KEY_A.
  - `Right(Left(sig))`: cold spend, verified with KEY_B.
  - `Right(Right(sig))`: refresh, verified with KEY_C.
- Every branch verifies a BIP340 signature over `jet::sig_all_hash()`.
- Inheritance: `jet::version() >= 2`; `jet::parse_sequence(jet::current_sequence())` must be `Left(blocks)` with `blocks >= 25920`. A disabled sequence (bit31) or time-based one (bit22) is rejected. No aggregate distance check.
- Cold: no further constraint.
- Refresh: `num_outputs == 2`; `output_script_hash(0) == current_script_hash()`; `output_is_fee(1) == true`. No asset, amount, or fee checks.

**Validation done**
- `simplex build` exited 0 and `metadata.json` covers `contract.simf`; the generated binding is `src/artifacts/contract.rs`.
- `simplex test --no-simplex --show-output` fails to compile `tests/contract.rs` and `tests/common/mod.rs`. No tests ran.

**Limitations and what broke**
- The installed CLI is Simplex 0.3.0 (`smplx-std = "0.3.0"` from `init`), while the skill describes 0.0.12. I kept the CLI's own version.
- The bundled fixture targets an older SimplicityHL API. Against the provisioned SimplicityHL 0.9.0, `TemplateProgram::new_with_unstable`, `parameters()`, `witness_types()`, `instantiate(args, bool)` and `BlockHash::all_zeros` do not exist.
- Probing found: `CompiledProgram::new(src, args, false, Box::new(ElementsJetHinter))`, `commit()`, `satisfy(...) -> Result<SatisfiedProgram, String>`, `.redeem()`, `BitMachine::for_program(&Node<Redeem>)`, `Value::parse_from_str(&str, &ResolvedType)`, and `ResolvedType::u256()`.
- Still unresolved: how to build `Arguments` and `WitnessValues` from named values (`From<HashMap>` does not exist) and the `ElementsEnv::new` argument list. The test harness depends on these.
- I did not write any acceptance or rejection cases I could not run. The planned cases are in `tests/contract.rs` but are unverified.
- Not covered: confidential (blinded) outputs for `output_is_fee`, and the ledger/consensus side of timelocks.

Next step: resolve `Arguments`/`WitnessValues` construction and `ElementsEnv::new` in `tests/common/mod.rs`, then rerun `simplex test --no-simplex --show-output`.