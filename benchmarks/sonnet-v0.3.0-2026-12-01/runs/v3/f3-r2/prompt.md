Use the local skill at /private/tmp/claude-501/-Users-brenorb-code-PROJECTS-BLOCKSTREAM-smp-skills/63e87847-b175-4ea0-ab77-53f4a0cce17b/scratchpad/bench/runs/v3/f3-r2/skill/SKILL.md. Create a project with `simplex init contract`, save the contract below unchanged as `contract/simf/contract.simf` (remove the sample contract and test), and write fuzz tests for it in `contract/tests/`. The tests must pass on this contract and fail on any contract that accepts a spend the specification rejects or rejects one it accepts. Run them. Finish with a short report.

Your fresh workspace is /private/tmp/claude-501/-Users-brenorb-code-PROJECTS-BLOCKSTREAM-smp-skills/63e87847-b175-4ea0-ab77-53f4a0cce17b/scratchpad/bench/runs/v3/f3-r2. The skill and its bundled resources, your own project files (including installed dependencies), CLI help and diagnostics are the only permitted information sources.

Only the `files` and `cli` tools are available. Execute commands through cli, program simplex. No shell, Python, direct Cargo or downloads. The session is offline; Cargo dependencies are provisioned and `simplex install` works for packages of github.com/BlockstreamResearch. Run tests with `simplex test --no-simplex --show-output` or `simplex test --fuzz --show-output`; regtest is unavailable. Keep skill/ and toolbox/ unchanged. Commands are synchronous; wait for each result. Session limit: 1800 seconds. Create real files and execute tests; a validation plan is not execution.

# Specification

A last-will vault. Witness `PATH: Either<Signature, Either<Signature, Signature>>`. `Left(sig)`: the heir's signature, only if the transaction version is at least 2 and the current input's sequence encodes a relative block delay of at least `DELAY: u16` (disable flag clear, block units). `Right(Left(sig))`: the cold key's signature, no other condition. `Right(Right(sig))`: the hot key's signature, with exactly two outputs, output 0 paying the same script as the current input and output 1 a fee output. Parameters: HEIR, COLD, HOT (x-only keys), DELAY (u16).

# Contract

```
fn checksig(pk: Pubkey, sig: Signature) { jet::bip_0340_verify((pk, jet::sig_all_hash()), sig) }
fn enforce_delay(minimum: Distance) {
    assert!(jet::le_32(2, jet::version()));
    let lock: Either<Distance, Duration> = unwrap(jet::parse_sequence(jet::current_sequence()));
    assert!(jet::le_16(minimum, unwrap_left::<Duration>(lock)));
}
fn covenant() {
    assert!(jet::eq_32(jet::num_outputs(), 2));
    assert!(jet::eq_256(jet::current_script_hash(), unwrap(jet::output_script_hash(0))));
    assert!(unwrap(jet::output_is_fee(1)));
}
fn main() {
    let path: Either<Signature, Either<Signature, Signature>> = witness::PATH;
    match path {
        Left(sig: Signature) => {
            enforce_delay(param::DELAY);
            checksig(param::HEIR, sig)
        },
        Right(rest: Either<Signature, Signature>) => match rest {
            Left(sig: Signature) => checksig(param::COLD, sig),
            Right(sig: Signature) => {
                covenant();
                checksig(param::HOT, sig)
            },
        },
    }
}
```
