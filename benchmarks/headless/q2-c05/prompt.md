Use the local skill at /Users/brenorb/code/codex/2026-10-01/qwen-simplex-q2-c05/skill/SKILL.md to build the contract below with Simplex. Create the actual project, compile it, write and run meaningful acceptance/rejection tests, and fix problems you encounter. Explain the resulting interface, validation, and any language/consensus limitation.

Your workspace is /Users/brenorb/code/codex/2026-10-01/qwen-simplex-q2-c05. Work inside it. The skill and its bundled references/assets are your only permitted information sources. You may inspect your own source, generated artifacts, test output, and CLI help. Do not browse, search the web, consult other chats, load other skills, or inspect outside files, repositories, documentation, or dependency source. Do not delegate.

Run all shell commands through ./toolbox/run (or its absolute path after changing directories). It supplies Simplex 0.0.12, its test runner, the Rust tools and pre-provisioned package cache, and a sandbox restricting filesystem access and network use. Example: ./toolbox/run simplex init contract. From inside a project, use ../toolbox/run. The initializer's automatic crates.io version-metadata request is the sole remote-network exception; it is not permission to research. Cargo runs offline; local tests are allowed. Keep skill/ and toolbox/ unchanged. Use normal file-editing tools only for your own project inside this workspace. Produce real files and actual CLI/test results, not serialized proposed files. Finish with a concise report.

Contract request:
# Anonymized contract recreation set

These are ordered from easiest to hardest to recreate. Each entry is written as a request from a person to an engineer. The IDs are stable labels; they carry no meaning beyond the implementation index in the companion file.

Unless stated otherwise, “signature” means a valid signature over the transaction data specified by the contract, and “height” means the current blockchain height.


## C05

I want an escrow with three participants. Any two may agree immediately, but the sender must be able to reclaim the funds alone after a waiting period.

- Parameters: sender key, recipient key, escrow key, relative delay `1000` blocks.
- Before the delay, accept exactly two valid signatures among the three keys.
- After the relative delay, accept the sender key alone.
- The escrow key must not be able to spend alone.
