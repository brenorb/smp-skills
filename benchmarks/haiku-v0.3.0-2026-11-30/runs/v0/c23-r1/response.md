The seven-predicate exchange is **not implemented**. I ran out of the 2400-second session before writing any of the `.simf` predicates or any acceptance/rejection tests, so there is nothing to validate.

**What exists now** (`/private/tmp/claude-501/.../c23-r1/contract`)
- `simplex init contract` created the project. `simplex build` exits 0 and generates `src/artifacts/` for the sample `simf/p2pk.simf`.
- I removed the scaffold's `tests/p2pk_test.rs` (a `todo!()` stub). No predicate files, no `contract.simf`, and no fixture copy exist yet.
- I created and then removed a probe test. The project has no active tests, so `simplex test --no-simplex` currently runs nothing.

**Environment discrepancies you should know about**
- The initializer pins `smplx-std = "0.3.0"`, not the `=0.0.12` the skill describes. The bundled `contract_test_fixture.rs` targets the 0.0.12 API (`TemplateProgram::new_with_unstable`). It does not compile here, and I did not port it.
- Under 0.3.0 the compiler is `simplicityhl` 0.9.0, reached through `simplex::simplicityhl::CompiledProgram::new(src, Arguments, bool, Box<ElementsJetHinter>)`. I confirmed that constructor compiles small programs.

**Jet findings from compiler diagnostics** (no dependency sources were read)
- `input_amount`/`output_amount`/`current_amount` return `(Either<(u1,u256),u256>, Either<(u1,u256),u64>)` tuples, so explicit values are the `Right` arms. `input_asset`/`output_asset` return `Either<(u1,u256),u256>`. `issuance_asset_amount` returns `Option<Option<Either<...>>>`.
- `multiply_64` returns `u128`, but there is no way to split it. `split_128`, `le_128`, `lt_128`, `eq_128`, `add_128`, and `subtract_128` do not exist.
- Usable 64-bit jets include `add_64`, `subtract_64`, `le_64`, `lt_64`, `divide_64`, `modulo_64`, `multiply_32` (u32×u32→u64), and `left_shift_64`. `sig_all_hash`, `current_script_hash`, and `output_script_hash` also work.

**Blocker and proposed path**
The full-128-bit products and comparisons in all seven predicates need 128-bit arithmetic that the jet set does not provide directly. The workable approach is manual 64×64→128 multiplication from `multiply_32` partial products, with `left_shift_64` and `divide_64`/`modulo_64` for limb handling, plus lexicographic `le_64` comparisons. I had not yet confirmed the shift amount's type or the 128-bit add/carry behavior when I stopped.

**Next steps**
1. Write a 128-bit helper module, then build the creation predicate and one swap predicate, and compile them through `CompiledProgram`.
2. Port the fixture to the 0.9 API. Its tx environment needs multi-input/output support, which the fixture does not have.
3. Write the seven predicate files (`simf/<name>.simf`), not one `contract.simf`. A single file can hold only one `fn main`, and the request forbids combining the predicates.