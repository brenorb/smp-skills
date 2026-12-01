The escrow contract is built and all 21 offline execution tests pass. The project is at `contract/` inside the workspace.

**Interface**

- Witness `PATH: Either<(Option<Signature>, Option<Signature>, Option<Signature>), Signature>`. There are no deployment parameters: the sender A, recipient B and escrow C keys are the fixed literals from the shared conventions.
- `Left((sigA, sigB, sigC))` is cooperation. Each present signature must verify over `jet::sig_all_hash()` against its slot's key (A, B, C in order). The count of present signatures must equal exactly 2. There is no time restriction.
- `Right(sig)` is recovery. The signature must verify against A. The aggregate relative block distance must be at least 1000. The escrow key C has no path of its own.

**Aggregate distance**

I reproduced the aggregate in the source rather than calling the `broken_do_not_use_*` jets. A `for_while` loop walks the inputs and uses `jet::parse_sequence` on each. Disabled and time-based sequences contribute nothing, and the maximum is taken over the rest. Transaction version below 2 gives zero, so recovery fails there.

**Validation**

- `simplex build` succeeded. `src/artifacts/metadata.json` lists `contract.simf` with CMR `6f21951e…`.
- `simplex test --no-simplex --show-output` ran 21 tests, all passing. The fixture was copied unchanged to `tests/common/mod.rs`.
- Cooperation: every presence subset of the three slots, checked against the rule "accept iff exactly two present". Also covered: an invalid present signature alongside two valid ones, a signature from the wrong key in a slot, C's signature in slot B, and no dependence on locktime, sequence or version. Output changes are rejected.
- Recovery: the 999/1000/1001 boundary, the low-16-bit distance, the disable bit (bit 31) and time-unit bit (bit 22), version 0 and 1, a qualifying sequence on another input, the maximum across inputs, disabled or time-based sequences on other inputs, wrong signers (B, C, invalid, unknown key), and output changes.
- Rejections were required to fail at the `execution` stage, so a witness or syntax error cannot pass as a rejection.

**Limitations**

- Nothing was run on regtest or checked against consensus. These are execution-environment tests only.
- The loop counter is `u16`, so it can visit at most 65,536 inputs. An input count above that would make the aggregate undercount. That can only cause a false rejection, never a false acceptance. I reasoned this from the semantics but did not test it.
- Cooperation stays spendable indefinitely. Recovery is a lower bound on sequence, not an expiry. The contract cannot read chain height or UTXO age.
- I removed the scaffolded `simf/p2pk.simf` and `tests/p2pk_test.rs`, and added `hex = "0.4"` under `[dev-dependencies]`, which the fixture needs.