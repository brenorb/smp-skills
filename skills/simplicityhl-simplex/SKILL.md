---
name: simplicityhl-simplex
description: Write, debug, and audit SimplicityHL contracts and Simplex projects for Liquid, including signatures, witnesses, timelocks, covenants, oracle messages, and asset conservation.
---

# SimplicityHL with Simplex

Write `.simf` spending conditions for Liquid using Simplex. SimplicityHL resembles Rust but has different syntax, types, and consensus semantics. Treat a contract as a predicate on a spending transaction: successful completion authorizes the spend; failed assertions reject it.

Use the user's supplied resources and access restrictions. These references and the local test fixture support development without external research. Use the CLI, compiler, tests, and your own project files when they are available. A restriction on external information does not prohibit these development tools. Do not fetch the source links during a closed-book task.

For an audit, read [audit.md](references/audit.md). Start from the supplied intended behavior and existing source. Preserve the audited source while constructing counterexamples; do not replace an audit with implementing a different policy. Read language, timelock, or testing references only as needed for the relevant checks.

## Workflow

1. Initialize a real project with `simplex init NAME` when the provided environment supports it. Inspect the generated `Cargo.toml`, `src/lib.rs`, and tests together. Edit the existing scaffolding: the initializer already declares `pub mod artifacts;`, so do not append it again. Replace the generated dummy test and sample contract as needed. Identify deployment parameters (`param::NAME`), spend-time witnesses (`witness::NAME`), and the authorization conditions of each branch. Deployment keys must not come from an unbound witness. Preserve exact numeric thresholds and literal hashes.
2. Implement the request literally. Keep exactly its inputs: a value the request fixes is a literal, a value it says the spender supplies is a witness, and only what it calls configurable is a parameter. Every operand of a condition is named in the request: when one looks missing ("equals the value", "the same key"), find which named item the phrase refers to. Never fill a gap with a parameter, and do not bend the request toward a familiar contract it resembles. Do not add a parameter, lock, output or asset check it does not state, and do not change a predicate because it looks unsatisfiable, insecure or unusual; implement it and say so in the report. Before writing code, list each condition with its exact operands, widths and order, and compare the finished source with that list.
   Check that the requested behavior is expressible. The contract cannot read current chain height or UTXO age. Timelocks enforce transaction lower bounds via consensus, not an upper deadline. Explain any mismatch explicitly and label a closest implementation as an approximation. Large is not inexpressible: wide arithmetic, bit extraction, hash chains and tree paths are all available through the casts, limbs and folds in language.md. If a jet does not exist, build the operation; do not stop with no contract.
3. Write a self-contained contract using jets for small predicates. Read [language.md](references/language.md) for syntax, signature/hash patterns, casts, wide integers and loops, and search [jets.md](references/jets.md) for exact jet names and types. Read [timelocks.md](references/timelocks.md) for any height/delay logic. Read [simplex.md](references/simplex.md) for project files, imports, generated bindings, and testing.
4. Build with `simplex build` from the project directory. Fix diagnostics from the project's own compiler. Built-in aliases such as `Pubkey` and `Signature` already exist; do not redeclare them. Build errors carry no line numbers; get them with the diagnostic test in [simplex.md](references/simplex.md). Confirm the intended contract appears in generated metadata.
5. Write and run acceptance/rejection tests with the [execution fixture](assets/contract_test_fixture.rs), as described in [testing.md](references/testing.md): copy it into your project unchanged and write your own cases. It shapes any transaction and signs custom digests. Run them with `simplex test --no-simplex --show-output` and confirm that actual tests ran. Every authorized path needs an executed acceptance test. Where the environment allows a local regtest, testing.md also has the complete fund-and-spend flow. Fix failures yourself, then rerun the affected checks. Distinguish compilation, execution in a transaction environment, and blockchain consensus validation.

Run build/check/test commands sequentially within a project. When wrapping a shell tool, display its `session_id`/`exit_code` as well as output; displaying only `result.output` hides the handle needed to wait. If a command returns a running session or cell ID, wait or poll that same ID until completion; do not launch the same command again. A second Cargo invocation waits on the first build lock and obscures the result. Batch independent file reads and inspect only references relevant to the request; copy the bundled fixture without rereading it in small chunks.

When the environment permits only the Simplex CLI, use `simplex test --no-simplex --show-output` to compile and check the Rust tests/bindings. Omit direct Cargo, Python, `simc`, and HAL commands. For line-numbered source diagnostics, use the diagnostic test in [simplex.md](references/simplex.md), run through `simplex test`; the standalone Python checker is for environments that permit it. Use workspace file operations to copy the fixture and create directories when shell utilities are unavailable.

Keep the implementation small. Prefer fixed tuple/array destructuring and small functions over speculative abstractions. Define callees before callers. Parameterize a key only when the request leaves it open. Do not invent live keys or private keys.

## Authorization

- `jet::bip_0340_verify((pk, jet::sig_all_hash()), sig)` verifies a BIP340 Schnorr signature over the complete Simplicity transaction digest. It returns `()`, failing on an invalid signature. Do not use it as a boolean.
- A `Pubkey` is the 32-byte x-only key (`u256`); `Signature` is a 64-byte value (`[u8; 64]`). Hash a revealed key's 32 bytes, not a compressed 33-byte encoding.
- If the user asks for exactly N signatures, every present signature must verify and the count must equal N. An invalid present signature must reject, even if N other signatures verify. Do not replace equality with a minimum threshold.
- Use `Option<Signature>` for optional signatures and `Either<...>` to encode mutually exclusive spend paths. An explicit `match` is evaluated only on the chosen branch.

## Covenants and state

Transaction outputs can be constrained using jets such as `num_outputs`, `output_script_hash`, and `output_amount`; unwrap optional output values and compare at the correct bit width. Matching only a script hash does not preserve asset or amount. State is carried by UTXOs; changing it requires spending and creating an output with an enforced new commitment. Avoid adding output restrictions when the user requests only a signature gate.

Sources: [provenance.md](references/provenance.md). Tested with Simplex 0.3.0 (SimplicityHL 0.9.0). If the project uses another version, follow the project: keep the `smplx-std` version in its `Cargo.toml` and fix diagnostics from its own tools.
