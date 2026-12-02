Use the local skill at /private/tmp/claude-501/-Users-brenorb-code-PROJECTS-BLOCKSTREAM-smp-skills/63e87847-b175-4ea0-ab77-53f4a0cce17b/scratchpad/bench/runs/v3/f4-r1/skill/SKILL.md. Create a project with `simplex init contract`, save the contract below unchanged as `contract/simf/contract.simf` (remove the sample contract and test), and write fuzz tests for it in `contract/tests/`. The tests must pass on this contract and fail on any contract that accepts a spend the specification rejects or rejects one it accepts. Run them. Finish with a short report.

Your fresh workspace is /private/tmp/claude-501/-Users-brenorb-code-PROJECTS-BLOCKSTREAM-smp-skills/63e87847-b175-4ea0-ab77-53f4a0cce17b/scratchpad/bench/runs/v3/f4-r1. The skill and its bundled resources, your own project files (including installed dependencies), CLI help and diagnostics are the only permitted information sources.

Only the `files` and `cli` tools are available. Execute commands through cli, program simplex. No shell, Python, direct Cargo or downloads. The session is offline; Cargo dependencies are provisioned and `simplex install` works for packages of github.com/BlockstreamResearch. Run tests with `simplex test --no-simplex --show-output` or `simplex test --fuzz --show-output`; regtest is unavailable. Keep skill/ and toolbox/ unchanged. Commands are synchronous; wait for each result. Session limit: 1800 seconds. Create real files and execute tests; a validation plan is not execution.

# Specification

A fixed-price swap. No signature; anyone may take it. Witness `TAKE: (u64, bool)` is the amount of the locked asset to take and whether change stays. The offer is input 0 and must be the executing input. It must hold explicit asset `BASE: u256`. Output 0 must pay explicit asset `QUOTE: u256`, amount exactly `take * PRICE: u64` (rejecting if that product does not fit in 64 bits), to the script whose SHA-256 is `MAKER: u256`. With change, output 1 must return explicit BASE, amount `input amount - take` (rejecting underflow), to input 0's own script. Without change, `take` must equal the whole input amount.

# Contract

```
fn explicit(pair: (Asset1, Amount1)) -> (u256, u64) {
    let (asset, amount): (Asset1, Amount1) = pair;
    (unwrap_right::<Point>(asset), unwrap_right::<Point>(amount))
}
fn output_is(index: u32, asset: u256, amount: u64, script: u256) {
    let (a, v): (u256, u64) = explicit(unwrap(jet::output_amount(index)));
    assert!(jet::eq_256(a, asset));
    assert!(jet::eq_64(v, amount));
    assert!(jet::eq_256(unwrap(jet::output_script_hash(index)), script));
}
fn main() {
    let (take, change): (u64, bool) = witness::TAKE;
    assert!(jet::eq_32(jet::current_index(), 0));
    let (asset, available): (u256, u64) = explicit(unwrap(jet::input_amount(0)));
    assert!(jet::eq_256(asset, param::BASE));
    let (high, cost): (u64, u64) = <u128>::into(jet::multiply_64(take, param::PRICE));
    assert!(jet::is_zero_64(high));
    output_is(0, param::QUOTE, cost, param::MAKER);
    match change {
        true => {
            let (borrow, left): (bool, u64) = jet::subtract_64(available, take);
            assert!(<u1>::into(jet::complement_1(<bool>::into(borrow))));
            output_is(1, param::BASE, left, jet::current_script_hash())
        },
        false => assert!(jet::eq_64(take, available)),
    }
}
```
