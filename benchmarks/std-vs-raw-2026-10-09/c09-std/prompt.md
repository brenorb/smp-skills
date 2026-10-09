Use the local skill at /Users/brenorb/code/PROJECTS/BLOCKSTREAM/smp-skills/benchmarks/std-vs-raw-2026-10-09/c09-std/workspace/skill/SKILL.md to build the contract below with Simplex. Create an actual project with simplex init, compile it, write and run meaningful acceptance/rejection execution tests, and repair failures. Finish with a concise report of the interface, validation and any limitations. Do not substitute a stub or smaller module for the requested policy; disclose incomplete work.

Your fresh workspace is /Users/brenorb/code/PROJECTS/BLOCKSTREAM/smp-skills/benchmarks/std-vs-raw-2026-10-09/c09-std/workspace. The assigned skill and its bundled resources, your own project files, native CLI help and compilation/test diagnostics are the only permitted information sources. Do not access the internet, other chats, other skills, outside files, dependency sources, previous attempts, reference implementations, or hidden validators. Do not delegate.

Only the provided workspace files and cli tools are available. Execute commands through cli, program simplex. No shell, Python, direct Cargo, simc, HAL, downloads, install or regtest commands. Simplex's trusted internal Rust/test subprocesses and cached dependencies are provisioned. Run ordinary tests with simplex test --no-simplex --show-output. Keep skill/ and toolbox/ unchanged. Commands are synchronous; wait for their results before launching another. The offline initializer pins smplx-std=0.0.12 instead of querying crates.io; compilation/build/test code is unchanged. Session limit: 21600 seconds. Create real files and execute tests; a validation plan is not execution.

Contract request:
I want a will-like vault. An inheritor can claim after a long inactivity period, a cold key can take the funds at any time, and a hot key can refresh the vault only if it recreates the same protected output.

- Parameters: inheritor key, cold key, hot key, relative delay `25920` blocks.
- After the delay, accept an inheritor-key spend.
- At any time, accept a cold-key spend.
- A hot-key refresh must reproduce the same protected contract state in output `0`.
- A hot-key refresh must have exactly two outputs; output `1` is the fee output.
