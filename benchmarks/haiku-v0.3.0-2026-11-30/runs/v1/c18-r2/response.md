The contract compiles, but the test suite does not validate it. Only 4 tests execute, all of them rejection tests, and none of them checks that a valid spend is accepted.

**Contract** (`contract/simf/contract.simf`)

- Build: `simplex build` succeeds, and `contract.simf` appears in `src/artifacts/metadata.json` with a generated binding.
- Interface: no parameters. Key A is the literal `0x79be667e…1798`. The spender supplies one witness, `SIG: Signature`.
- Check: `jet::bip_0340_verify((A, msg), SIG)`, where `msg = H(G || G || BE32(V) || BE32(L) || E || inputs_hash || input_utxos_hash || output_hash(i) || BE32(i))`.
- `output_hash(i)` is wrapped in `unwrap`, so a missing output rejects. Nothing else is committed.
- `P = G || G || …` is implemented literally, with `G` twice, as you wrote it. If you meant a different second field, that is a one-line change.

**Tests** (`contract/tests/`, run with `simplex test --no-simplex --show-output --no-fail-fast`)

- Passing, 4 tests: key A over a different digest is rejected; key 2 over a different digest is rejected; a zeroed signature is rejected; a spend with no output is rejected. The last one is weak because the signature is invalid too, so it does not isolate the `unwrap`.
- `#[ignore]`d, 12 tests: valid-spend acceptance, and rejection after changing the output value, output nonce, input UTXO value, locktime, version, sequence, current index, leaf, or missing output. Acceptance after changing another output is also ignored. These need the native message as a signing input.

**Limitation: the native message cannot be read in this SDK.** A SimplicityHL `main` must return unit, and `dbg!` also requires unit. So the Rust harness cannot read the contract's message value, and it cannot produce a valid signature for the real spend. I tried both options before settling on this. An earlier probe attempt, which I initially left in, silently signed with zeros and made some rejection tests pass for the wrong reason. I removed that path. The shipped harness fails loudly instead.

**Not done**

- No positive acceptance test has executed, so the contract's valid path is not validated.
- The native-message binding of each field is not executed.
- The `BE32` encoding in `sha_256_ctx_8_add_4` is assumed to be big-endian. The compiler accepts it, but nothing tests it.
- Issuance and output-surjection cases are not modeled.
- `cargo check --offline` was not run separately; the test build compiled the generated bindings.

Changing the contract to signing-friendly inputs, or giving me a jet that exposes the native message, would unblock the ignored tests.