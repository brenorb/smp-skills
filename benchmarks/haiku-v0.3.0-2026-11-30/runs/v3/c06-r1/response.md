The contract is built and all 19 offline execution tests pass. The completion path is only partly verified: the request's hash literal has no known preimage in this project, so acceptance on the literal contract has not been executed.

**Project:** `contract/` (created with `simplex init contract`). The source is `contract/simf/contract.simf`. I removed the scaffold's `p2pk.simf` and `p2pk_test.rs`, copied the fixture unchanged to `tests/common/mod.rs`, and added `hex = "0.4"` under `[dev-dependencies]`.

**Interface**
- No deployment parameters. Recipient A (`79be…1798`), sender B (`c604…9ee5`) and the hash H (`6668…2925`) are literals in the source.
- One witness, `PATH: Either<(u256, Signature), Signature>`:
  - `Left((preimage, sig))` is completion. It requires SHA256(preimage) == H, then a BIP340 signature by A over `jet::sig_all_hash()`. It has no time or sequence restriction.
  - `Right(sig)` is cancellation. It requires `jet::check_lock_height(1000)`, then a signature by B over `sig_all_hash()`.
- Build: `simplex build` exits 0. `src/artifacts/metadata.json` lists `contract.simf` with CMR `656c02451fbd5085afb0861474ed19227006952efdb032d0a5e32873da082933`.

**Validation:** `simplex test --no-simplex --show-output` ran 19 tests, all passed, 0 failed. The fixture's `rejects()` asserts the failure came from program execution, not a fixture error.
- Completion: acceptance with varied locktime and sequence, including final sequences; acceptance with unrelated inputs and outputs; rejection for wrong preimage, sender signature, invalid signature, and a signature over a different outputs or inputs set.
- Cancellation: acceptance at height 1000 and above; rejection at 0, 1 and 999; rejection with a final sequence; rejection with time-based locktimes (500000000 and above); acceptance when another input is nonfinal, since the effective height is transaction-level; rejection with a recipient signature, an invalid signature, or a signature over different outputs.

**Limitations**
- The preimage of H is unknown here. Completion acceptance is tested on a copy of the source with H replaced by SHA256 of a test preimage (`[0x42; 32]`). The literal-H source is tested only for rejection. Running the completion path against the real preimage is still needed.
- These are execution tests in a simulated transaction environment. They do not show node inclusion, and `check_lock_height` checks the transaction field, not the chain height.
- The request has no deadline, so the recipient can complete at any time, including after the sender has cancelled. Whichever spend confirms first wins. I implemented the request literally and did not add a cutoff.
- I did not run regtest, which the request excluded.