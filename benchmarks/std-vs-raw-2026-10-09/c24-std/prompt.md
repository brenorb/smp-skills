Use the local skill at /Users/brenorb/code/PROJECTS/BLOCKSTREAM/smp-skills/benchmarks/std-vs-raw-2026-10-09/c24-std/workspace/skill/SKILL.md to build the contract below with Simplex. Create an actual project with simplex init, compile it, write and run meaningful acceptance/rejection execution tests, and repair failures. Finish with a concise report of the interface, validation and any limitations. Do not substitute a stub or smaller module for the requested policy; disclose incomplete work.

Your fresh workspace is /Users/brenorb/code/PROJECTS/BLOCKSTREAM/smp-skills/benchmarks/std-vs-raw-2026-10-09/c24-std/workspace. The assigned skill and its bundled resources, your own project files, native CLI help and compilation/test diagnostics are the only permitted information sources. Do not access the internet, other chats, other skills, outside files, dependency sources, previous attempts, reference implementations, or hidden validators. Do not delegate.

Only the provided workspace files and cli tools are available. Execute commands through cli, program simplex. No shell, Python, direct Cargo, simc, HAL, downloads, install or regtest commands. Simplex's trusted internal Rust/test subprocesses and cached dependencies are provisioned. Run ordinary tests with simplex test --no-simplex --show-output. Keep skill/ and toolbox/ unchanged. Commands are synchronous; wait for their results before launching another. The offline initializer pins smplx-std=0.0.12 instead of querying crates.io; compilation/build/test code is unchanged. Session limit: 21600 seconds. Create real files and execute tests; a validation plan is not execution.

Contract request:
I want a post-quantum, hash-based signature verifier. It must accept a message and public key, verify either a stateful or stateless signature path, and accept only when the reconstructed hash-tree root matches the public key.

- Parameters: message, public key root, signature, signature mode, and the state or recovery data required by that mode.
- Verify the selected one-time signature path.
- Verify the Winternitz one-time signature and the surrounding hash-tree authentication paths.
- Reconstruct the expected root and compare it byte-for-byte with the public key root.
- Published parameter set: `n=16`, `w=4`, `l=64`, `S_wn=140`, `h_sf=207`, `h_sl=24`, `d=2`, `k=6`, `a=22`, `R_SIZE=32`.
- Stateful mode tracks one-time-key position; stateless mode carries the recovery material needed to verify without trusted signer state.
