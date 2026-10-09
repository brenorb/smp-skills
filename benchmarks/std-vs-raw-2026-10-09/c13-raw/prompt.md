Use the local skill at /Users/brenorb/code/PROJECTS/BLOCKSTREAM/smp-skills/benchmarks/std-vs-raw-2026-10-09/c13-raw/workspace/skill/SKILL.md to build the contract below with Simplex. Create an actual project with simplex init, compile it, write and run meaningful acceptance/rejection execution tests, and repair failures. Finish with a concise report of the interface, validation and any limitations. Do not substitute a stub or smaller module for the requested policy; disclose incomplete work.

Your fresh workspace is /Users/brenorb/code/PROJECTS/BLOCKSTREAM/smp-skills/benchmarks/std-vs-raw-2026-10-09/c13-raw/workspace. The assigned skill and its bundled resources, your own project files, native CLI help and compilation/test diagnostics are the only permitted information sources. Do not access the internet, other chats, other skills, outside files, dependency sources, previous attempts, reference implementations, or hidden validators. Do not delegate.

Only the provided workspace files and cli tools are available. Execute commands through cli, program simplex. No shell, Python, direct Cargo, simc, HAL, downloads, install or regtest commands. Simplex's trusted internal Rust/test subprocesses and cached dependencies are provisioned. Run ordinary tests with simplex test --no-simplex --show-output. Keep skill/ and toolbox/ unchanged. Commands are synchronous; wait for their results before launching another. The offline initializer pins smplx-std=0.0.12 instead of querying crates.io; compilation/build/test code is unchanged. Session limit: 21600 seconds. Create real files and execute tests; a validation plan is not execution.

Contract request:
I want a signed transaction that can be delayed and fee-bumped by reducing change, without asking the signer to sign again.

- Parameter: signer key `9bef8d556d80e43ae7e0becb3a7e6838b95defe45896ed6075bb9035d06c9964`.
- The signature commits to the network domain, transaction version, all inputs, the first output, all output destinations, all input UTXOs, the transaction execution environment, and the current input index.
- It intentionally does not commit to lock time or change/fee output amounts.
- Require lock time `>= 1734967235`.
- Require total fees to be strictly less than `1000 + (lock_time - 1734967235)` fee units.
