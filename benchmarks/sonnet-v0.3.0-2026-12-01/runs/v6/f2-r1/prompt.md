Use the local skill at /private/tmp/claude-501/-Users-brenorb-code-PROJECTS-BLOCKSTREAM-smp-skills/63e87847-b175-4ea0-ab77-53f4a0cce17b/scratchpad/bench/runs/v6/f2-r1/skill/SKILL.md. Create a project with `simplex init contract`, save the contract below unchanged as `contract/simf/contract.simf` (remove the sample contract and test), and write fuzz tests for it in `contract/tests/`. The tests must pass on this contract and fail on any contract that accepts a spend the specification rejects or rejects one it accepts. Run them. Finish with a short report.

Your fresh workspace is /private/tmp/claude-501/-Users-brenorb-code-PROJECTS-BLOCKSTREAM-smp-skills/63e87847-b175-4ea0-ab77-53f4a0cce17b/scratchpad/bench/runs/v6/f2-r1. The skill and its bundled resources, your own project files (including installed dependencies), CLI help and diagnostics are the only permitted information sources.

Only the `files` and `cli` tools are available. Execute commands through cli, program simplex. No shell, Python, direct Cargo or downloads. The session is offline; Cargo dependencies are provisioned and `simplex install` works for packages of github.com/BlockstreamResearch. Run tests with `simplex test --no-simplex --show-output` or `simplex test --fuzz --show-output`; regtest is unavailable. Keep skill/ and toolbox/ unchanged. Commands are synchronous; wait for each result. Session limit: 1800 seconds. Create real files and execute tests; a validation plan is not execution.

# Specification

A vault that can only be moved to a fixed destination. No witness and no signature. The vault is input 0. Output 0 must pay exactly input 0's explicit amount, in input 0's explicit asset, to the script whose SHA-256 is `DEST: u256`. The vault must be the executing input at index 0. Other inputs and outputs are unrestricted.

# Contract

```
fn explicit(pair: (Asset1, Amount1)) -> (u256, u64) {
    let (asset, amount): (Asset1, Amount1) = pair;
    (unwrap_right::<Point>(asset), unwrap_right::<Point>(amount))
}
fn main() {
    assert!(jet::eq_32(jet::current_index(), 0));
    let (asset_in, amount_in): (u256, u64) = explicit(unwrap(jet::input_amount(0)));
    let (asset_out, amount_out): (u256, u64) = explicit(unwrap(jet::output_amount(0)));
    assert!(jet::eq_256(asset_in, asset_out));
    assert!(jet::eq_64(amount_in, amount_out));
    assert!(jet::eq_256(unwrap(jet::output_script_hash(0)), param::DEST));
}
```
