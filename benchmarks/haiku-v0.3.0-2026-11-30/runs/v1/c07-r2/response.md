The vault is built and tested: `simplex build` succeeds and all 22 offline execution tests pass.

**Project:** `contract/` (created with `simplex init contract`)
- `simf/contract.simf`: the spending program.
- `Simplex.toml`: `src_dir = "./simf"`, `simf_files = ["*.simf"]`, `out_dir = "./src/artifacts"`.
- `tests/common/mod.rs`: copied unchanged from the bundled fixture.
- `tests/contract.rs`: my acceptance/rejection cases.
- Removed the initializer's `simf/p2pk.simf`, its generated `p2pk.rs` binding, and the `todo!()` dummy test.
- `Cargo.toml`: added `hex = "0.4"` under `[dev-dependencies]`, as the fixture requires.

**Interface**
- Deployment parameters: `param::HOT_KEY: Pubkey` and `param::COLD_KEY: Pubkey`. Tests instantiate them with A and B.
- Witness: `witness::SPEND_PATH: Either<Signature, Signature>`.
  - `Left(sig)` is the hot path: a BIP340 signature by A over `jet::sig_all_hash()`, plus `jet::broken_do_not_use_check_lock_distance(1000)`.
  - `Right(sig)` is the cold path: a BIP340 signature by B over `jet::sig_all_hash()`, with no time check.
- The program has no output, destination, amount, or fee constraints.

**Choices I made**
- I used the aggregate distance jet, not the current-input workaround. You asked for C05's aggregate behavior, and the skill allows that jet only when the spec asks for it. Its name carries the `broken_do_not_use_` prefix.
- Consequence: another input in the same transaction can satisfy the hot path's 1000-block delay. This is covered by a test.

**Validation**
- `simplex build`: exit 0. `metadata.json` lists `contract.simf`, and the generated binding is `src/artifacts/contract.rs`.
- `simplex test --no-simplex --show-output`: exit 0, 22 tests run, 22 passed.
  - Hot path (14 tests): accepts at 1000 and 1001. Rejects at 999, a final sequence, a disabled sequence with the distance bits set, a time-based sequence, version 1, a cold signature, an invalid signature, and an output mutated after signing. Accepts when another input supplies distance 1000. Rejects when the other input is at 999 or time-based.
  - Cold path (7 tests): accepts with a final sequence, version 1, a zero or 999 distance, and a time-based sequence. Rejects a hot signature, an invalid signature, and an output mutated after signing.
  - Key binding (1 test): confirms the fixture's keys 1 and 2 produce A and B, so the literal-key tests are meaningful.
- Every rejection asserts `stage == "execution"`, so it fails for the signature or lock check rather than for a malformed fixture.

**Limitations**
- Execution tests only. Nothing was run against a regtest node or chain, so consensus inclusion is untested.
- The 1000-block check is a transaction-field lower bound, not an age check on the UTXO. Any spender who sets a qualifying sequence on any input passes it.
- Nothing constrains where funds go. Any spend that carries a valid signature is accepted, as the request specified.
- I did not run `cargo check --offline` separately. The test run compiles the crate and its generated bindings, and the rules I was given do not permit direct Cargo.