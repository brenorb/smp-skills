---
name: simplicityhl-simc-hal
description: Write, compile, and debug Liquid SimplicityHL contracts using simc and hal-simplicity, with offline transaction execution and jet traces.
---

# SimplicityHL with simc and HAL

Implement `.simf` spending predicates using `simc` and `hal-simplicity`. Deployment parameters belong in `param::NAME`; spend-time values belong in `witness::NAME`. A successful execution authorizes a spend. Failed assertions reject it.

Use supplied local resources and respect the environment's tool restrictions. This skill supports an offline CLI workflow without Simplex, Cargo, Python, a node, or web research. Workspace file editing and CLI help are sufficient. Keep development keys and synthetic transactions separate from production assets.

1. Identify authorized branches, deployment parameters, witness types, and exact thresholds. Read [language.md](references/language.md) for syntax and common signature/hash/count patterns; read [timelocks.md](references/timelocks.md) when locks are required. Compile a small first implementation promptly and use real diagnostics before expanding tests.
2. Write the source and a JSON arguments file. Run `simc SOURCE -a ARGS --json`. `simc "0.7.2";` at the top declares the verified compiler version. Fix parser/type errors on the actual target; preserve that source throughout debugging. Read [cli.md](references/cli.md) for JSON schemas, compilation outputs, and the offline execution recipe.
3. Instantiate with actual deployment arguments before deriving its CMR/address. Create a synthetic PSET, attach its input UTXO and contract commitment, then use HAL to sign the transaction digest. Write a witness file and compile it with `simc SOURCE -a ARGS -w WITNESS --json`.
4. Run `hal-simplicity simplicity pset run` with the resulting program and serialized witness. Inspect JSON `success`, `error`, and jet traces; a zero process exit does not establish acceptance. Write test records with transaction configuration, parameters, witnesses, expected outcome, actual result, and reproducible CLI invocations. Exercise authorized paths and the requested rejection conditions with actual signatures. Tests must execute the contract; source-string checks or prose plans do not establish correctness.
5. On a failing test, distinguish source compilation, argument/witness encoding, PSET/environment setup, and execution rejection. Check the failing jet and its input/output values. Repair the cause and rerun affected cases. State the interface and any untested consensus or deployment properties in the final report.

`jet::bip_0340_verify((pk, jet::sig_all_hash()), sig)` returns unit and fails for an invalid BIP340 signature; it is not boolean. Verify every supplied signature before counting it. “Exactly N” requires equality, and an extra invalid supplied signature must reject. Match only the selected sum branch. Keys controlling spending must be fixed by deployment arguments, not supplied solely as witnesses.

Relative block locks inspect transaction version and the current input's sequence. They do not reveal real UTXO age. Absolute locks constrain a transaction's lower bound; current chain height and an automatic upper expiry are unavailable. Explain a requested behavior that cannot be expressed instead of claiming full equivalence.

Keep the implementation small and concrete. Define functions before use, use typed tuple/array destructuring, and use jets instead of Rust operators. `Either<(A, B), C>` has one tuple-valued left payload: a witness is `Left((a, b))`, not `Left(a, b)`. Give `match` a typed payload variable, then destructure that variable with a typed `let` when needed.

Sources, licenses, and pinned tools: [provenance.md](references/provenance.md). No benchmark contract solution or expected policy vector is bundled.
