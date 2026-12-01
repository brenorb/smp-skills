Use the local skill at /private/tmp/claude-501/-Users-brenorb-code-PROJECTS-BLOCKSTREAM-smp-skills/63e87847-b175-4ea0-ab77-53f4a0cce17b/scratchpad/bench/runs/v3/c16-r2/skill/SKILL.md to build the contract below with Simplex. Read it first, then the references it points to as needed. Create an actual project with `simplex init contract`, put the spending program in `contract/simf/contract.simf`, compile it, write and run meaningful acceptance/rejection execution tests, and repair failures. Finish with a concise report of the interface, validation and any limitations. Do not substitute a stub or smaller module for the requested policy; disclose incomplete work.

Your fresh workspace is /private/tmp/claude-501/-Users-brenorb-code-PROJECTS-BLOCKSTREAM-smp-skills/63e87847-b175-4ea0-ab77-53f4a0cce17b/scratchpad/bench/runs/v3/c16-r2. The assigned skill and its bundled resources, your own project files, native CLI help and compilation/test diagnostics are the only permitted information sources. Do not use the internet, other skills, outside files, dependency sources or reference implementations.

Only the `files` and `cli` tools are available. Execute commands through cli, program simplex. No shell, Python, direct Cargo, downloads, install or regtest commands. Run tests with `simplex test --no-simplex --show-output`. Keep skill/ and toolbox/ unchanged. Commands are synchronous; wait for each result. The session is fully offline; dependencies are already provisioned. Session limit: 2400 seconds. Create real files and execute tests; a validation plan is not execution.

# Shared conventions

- Target the Elements/Simplicity transaction environment. Deployment parameters are fixed when constructing the program; witnesses are spender data. Transaction fields and native environment hashes must come from the environment, not from witness assertions. Reject missing required fields or failed native operations. Equivalent role/witness names are allowed; compare acceptance under ABI adaptation, not identical compiled bytes or interchangeable signatures between different program commitments.
- Ordinary spend signatures are 64-byte BIP340 Schnorr signatures over native `jet::sig_all_hash()` with a 32-byte x-only secp256k1 public key. This means the native full-signature digest, not a hash of arbitrary serialized transaction bytes. Report/custom signatures use the exact messages stated below.
- `H` means ordinary SHA-256; `||` means byte concatenation. `BE32`, `BE64` and other explicitly sized integer encodings use unsigned big-endian bytes. Hashes and asset IDs retain their native 32-byte order. All named `*_hash` primitives below mean the exact native jet values, not an invented flattened transcript. `G` is `genesis_block_hash`, `E` is `tap_env_hash`, `i` is `current_index`, `V` is `version`, and `L` is raw `lock_time`. `E` commits to the executing leaf, tap path and internal key.
- `inputs_hash` commits to outpoints/pegin domains, sequences and annexes; `input_utxos_hash` commits to asset/value and script data of all spent outputs. Neither is an issuance commitment. `input_hash(i)` binds that input's outpoint/pegin domain, sequence and annex. `input_utxo_hash(i)` binds its asset/value and script. `output_hash(i)` includes asset/value, nonce, script and range-proof data, excluding surjection proofs. `outputs_hash` aggregates those output fields; `output_scripts_hash` aggregates only scripts. `issuances_hash` covers every input's issuance data, including absence markers; adding an input can change it even with no issuance. `output_surjection_proofs_hash` is separate.
- Effective absolute lock height is raw lock time if it is below `500000000` and at least one input sequence is nonfinal; otherwise it is zero. Effective absolute lock time is raw lock time if it is at least `500000000` and at least one input sequence is nonfinal; otherwise it is zero. Height/time requirements below are lower-bound comparisons on these effective transaction values. They do not inspect the current chain tip or clock. Node inclusion/finality is separate from contract execution. A lower bound of zero does not imply an additional nonfinal or domain check.
- For C05/C07 only, aggregate relative block distance is zero for version below 2; otherwise it is the maximum low-16-bit distance among all inputs whose sequence has bit31 clear and bit22 clear, or zero if none qualify. Another input may satisfy this check. C09 explicitly uses the current input instead.
- Sample fixed keys are `A=79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798`, `B=c6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5`, `C=f9308a019258c31049344f85f89d5229b531c845836f99b08601f113bce036f9`. Use these literals where assigned. A generic template may be instantiated with them, but a different deployment is not the requested instance.
- Do not add signatures, time limits, exact input/output counts, payout destinations, asset checks or fee policies unless the particular request states them. Other inputs execute their own programs and the transaction must separately satisfy ledger consensus. Passing this predicate alone is not proof of the full protocol's economic guarantees.

# Contract request

I want fixed key A to sign an even smaller current-input commitment. With the same prefix and annex encoding as C15, verify its witness signature over:

`H(P || BE32(current_sequence) || annex_encoding || outputs_hash || issuances_hash || output_surjection_proofs_hash)`.

Omit the current input's outpoint and UTXO hash entirely, and add no current-index bytes or other-input identity hash. The tap environment remains committed; omitting the UTXO script does not allow arbitrary changes to the executing program, path or internal key. Reuse with changed spent asset/value/script is allowed only when every retained commitment remains equal.

# Referenced definitions (C15)

Only for the definitions the request above refers to; do not implement this contract.

I want the same fixed-key-A signature scheme with current outpoint omitted. Let `P = G || G || BE32(V) || BE32(L) || E` and encode current annex as `00` when absent or `01 || current_annex_hash` when present. Verify over:

`H(P || BE32(current_sequence) || annex_encoding || input_utxo_hash(i) || outputs_hash || issuances_hash || output_surjection_proofs_hash)`.

No outpoint or explicit current-index bytes are included. Reuse is conditional on all retained commitments being equal, including issuance data and execution environment.
