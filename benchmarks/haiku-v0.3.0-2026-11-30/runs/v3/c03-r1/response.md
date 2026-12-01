The 2-of-3 account is implemented and tested. `simplex build` compiles it and `simplex test --no-simplex --show-output` passes all 21 offline execution tests. I did not need any repairs.

**Project:** `contract/` in the scratchpad run directory.

**Interface**
- Program: `contract/simf/contract.simf`, which generates `ContractProgram` in `src/artifacts/contract.rs`. It takes no deployment parameters; keys A, B and C are literals in the source.
- Witnesses (spender data), each `Option<Signature>`:
  - `SIG_A` is checked against key A.
  - `SIG_B` is checked against key B.
  - `SIG_C` is checked against key C.
- Each present signature is verified with `jet::bip_0340_verify((key, jet::sig_all_hash()), sig)`. Absent slots count as 0. Verification runs for every slot before the count, so an invalid third signature rejects.
- The program asserts that the total count is exactly 2.
- Metadata CMR: `1feb0372ec8eaaa83b394a6c4a7a80faeece48c833fe72fabbcaf7ee65893724`.

**Validation**
- `simplex build` exited 0, and `metadata.json` lists `contract.simf`.
- Acceptance: each of the three two-of-three slot pairs (A+B, A+C, B+C) is accepted. Those pairs are also accepted across varied version, locktime, sequence, output sets and with a second input executing.
- Rejection, each asserted to fail in the program's execution stage:
  - zero signatures, one signature in each slot, and three signatures;
  - two valid plus an invalid signature in each position, and a lone or double invalid signature;
  - a valid signature from the wrong key for its slot, including the same key in two slots;
  - signatures that were made over a different output set, input set or locktime.
- Test key 1, 2 and 3 are checked to equal the literal A, B and C.

**Limitations**
- The contract does not check the transaction's outputs, amounts, fees or asset IDs, since the request did not ask for them.
- I did not run a regtest fund-and-spend flow. The environment was offline and the task limited testing to the offline harness, so the tests run against the in-process transaction environment, not a node.
- I removed the scaffolded `p2pk.simf` and its `todo!()` test. The fixture is copied unchanged to `tests/common/mod.rs`, with `hex = "0.4"` added to dev-dependencies.