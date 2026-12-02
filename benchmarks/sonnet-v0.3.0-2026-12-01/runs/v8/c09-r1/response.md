The will-vault is built in `contract/`. It compiles with `simplex build`, and all 20 tests pass with `simplex test --no-simplex --show-output --no-fail-fast`.

## Interface
- **Entry point:** `contract/simf/contract.simf` holds only `main`.
- **Witness:** `ACTION: Either<Signature, Either<Signature, Signature>>`.
  - `Left(sig)` is inheritance.
  - `Right(Left(sig))` is cold spending.
  - `Right(Right(sig))` is refresh.
- **Parameters:** none. The keys are fixed literals A, B and C, as requested.
- **Signatures:** each path checks `bip_0340_verify((key, sig_all_hash()), sig)` with its own key. Inheritance uses A, cold uses B and refresh uses C.
- **Inheritance:** it also requires:
  - version at least 2;
  - the current input's sequence parses as a block distance, which fails if bit31 or bit22 is set;
  - low16 of that sequence at least 25920.
  
  It does not use the aggregate distance, so other inputs cannot satisfy the delay.
- **Cold:** the signature is the only requirement.
- **Refresh:** it requires:
  - exactly 2 outputs;
  - output0's script hash equal to `current_script_hash()`;
  - `output_is_fee(1)` true.
  
  It does not check output0's asset or amount, the fee amount or the fee asset.
- **Layout:** the branches are in `simf/branches/`. The helpers are in `simf/lib/`: `auth`, `delay` and `refresh_outputs`.

## Validation
- **Inheritance:**
  - It accepts at sequence 25920 and above, and ignores bits above 16 other than 22 and 31.
  - It rejects at 25919 and 0, with bit22 or bit31 set, and with version 1.
  - Another input's sequence does not help the current input.
  - A bad sequence on another input does not hurt it.
  - Signatures from keys B and C and an invalid signature are rejected.
  - A transaction that differs from the signed one is rejected.
- **Cold:** it accepts with version 1, a final or disabled sequence, a locktime, and three outputs. It rejects signatures from keys A and C, an invalid signature, and a changed transaction.
- **Refresh:**
  - It accepts the baseline spend.
  - It accepts with a different amount, asset, fee, version and sequence.
  - It rejects with 0, 1 or 3 outputs, a changed script, a non-fee output1, and a fee output in the wrong position.
  - It rejects wrong-key and invalid signatures.
  - The script comparison follows the spent input's script.
- **Helpers:** `tests/helpers.rs` tests every `pub fn` in `simf/lib/` directly. The key literals match the samples, and `pubkey(1..3)` equals A, B and C.
- **First run:** one test failed because my assertion left out the `0x` prefix on the key strings. I fixed the test and the contract did not change.

## Limitations
- I ran no fuzz tests (`--fuzz`) and no regtest, which isn't available here.
- Each spend is checked on its own. The tests don't check that other inputs satisfy ledger consensus.
- The refresh path leaves the output asset and amount and the fee unconstrained, as specified. A signed refresh can therefore move value away from the vault script, and the C key holder is trusted for that.
- Inheritance is only a lower bound on the input's sequence. It is not a deadline, and cold spending stays available at any time.
- I did not pin a `tag` on the std library dependency. Pin one before deploying, because the library's code is part of the address.