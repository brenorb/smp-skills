I built the contract in `contract/simf/contract.simf`. `simplex build` succeeds and lists `contract.simf` in the generated metadata. All 13 offline tests pass (`simplex test --no-simplex --show-output --no-fail-fast`).

## Interface
- **Deployment parameters:** none. Key A (`79be667e…f81798`) is written into the contract as a fixed value.
- **Witness:** `SIG: Signature`, the 64-byte BIP340 Schnorr signature by A.
- **Check:** `main` verifies the signature against key A over
  `H(G || G || BE32(version) || BE32(lock_time) || tap_env_hash || inputs_hash || input_utxos_hash || output_hash(i) || BE32(i))`,
  where `i` is `current_index`. Every value comes from native jets, and `lock_time` is the raw transaction value. If the output at index `i` doesn't exist, the spend is rejected.
- The contract adds nothing else: no other-output, issuance or surjection-proof commitment, and no time locks, counts, destinations or fee checks.

## Validation
The tests use the bundled fixture, which runs the program on real Elements transactions with real Schnorr signatures. They compute the expected digest separately from native jets rather than reusing the contract's code. Key A is test key 1, so the positive path uses the literal key as written.
- **Accepted:**
  - the default spend;
  - a spend at version 1 with a large lock time;
  - a spend from input 1 of 2.
- **Rejected:**
  - a signature by another key;
  - an all-zero signature;
  - a standard `sig_all_hash` signature in place of the custom-digest one;
  - a spend where output `i` doesn't exist (input 2 of 3 with only 2 outputs).
- **Covered by the signature:** each test signs one transaction, then runs a version with a single field changed. The spend is rejected, and accepted again once re-signed. Fields tested:
  - version, raw lock time (including when every sequence is final), genesis hash, and internal key (through `tap_env_hash`);
  - extra input, sequence, outpoint txid and vout, annex, and another input's amount and script;
  - the indexed output's amount, asset, script, nonce and range proof;
  - the current index itself, using two identical outputs.
- **Not covered by the signature:** spends still pass when other outputs or the fee change, an output is added, an issuance is added to the input, or only output `i`'s surjection proof changes.

## Limitations
- I could only run offline execution tests. Regtest wasn't available, so nothing here was checked by node consensus or a real broadcast.
- The range-proof and surjection-proof bytes in the tests only need to be in a valid format; the fixture never verifies the proofs themselves.
- The custom digest can't be signed with the standard SDK `sig_all_hash` flow. A signer has to compute the digest from the transaction environment.
- As you specified, the signature leaves other outputs and issuances open to change. This contract alone doesn't protect the transaction's wider economics.