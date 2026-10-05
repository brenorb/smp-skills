# Offline compiler and transaction debugging

Verified tools: `simc` from SimplicityHL 0.7.2; `hal-simplicity` 0.2.0 at the revision in provenance.md. CLI help is available locally. No node or internet is needed for the synthetic execution recipe below.

## Compile and encode values

`simc SOURCE -a ARGS --json` prints `program` (base64), `cmr` (hex), `compiler_version`, and optionally `witness` (base64). Use actual argument values before deriving the commitment. `simc SOURCE -a ARGS -w WITNESS --json` additionally resolves and serializes spend-time witnesses. Parser/type errors are printed on stderr and cause failure.

Arguments and witnesses are JSON objects keyed by their declared names. Explicit entries are reliable:

```json
{"OWNER":{"value":"0x79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798","type":"Pubkey"}}
```

A witness entry uses its actual declared type, for example `{"SIG":{"value":"0x<128 signature hex digits>","type":"Signature"}}`. Types can include `Option<Signature>` and `Either<...>`. Values use SimplicityHL literals including `Some(0x...)`, `None`, and `Left((...))`. Keep optional/tuple wrappers in the value; the CLI does not infer a different ABI from a preferred test shape.

## Synthetic transaction recipe

The steps here describe generic transaction plumbing, not a spending policy. The symbols PROGRAM, CMR, PSET, SCRIPT, SIGNATURE, and WITNESS refer to fields from previous command outputs. Substitute these values as separate argv arguments; do not literally pass the symbolic names.

1. Compile with real deployment arguments. `hal-simplicity simplicity info PROGRAM` yields the commitment and `liquid_testnet_address_unconf`. `hal-simplicity address inspect ADDRESS` yields `script_pub_key.hex`, the script for that commitment.
2. Create a PSET with `hal-simplicity simplicity pset create INPUTS_JSON OUTPUTS_JSON`. For local tests only, a fake outpoint and explicit zero asset are suitable; there is no funded-chain claim. Example shapes:

   Inputs: `[{"txid":"1111111111111111111111111111111111111111111111111111111111111111","vout":0,"sequence":0}]`

   Outputs: `[{"address":"fee","asset":"0000000000000000000000000000000000000000000000000000000000000000","amount":0.00001}]`

   The input sequence is a raw `u32`; the creator sets transaction version 2 and locktime 0. Choose transaction fields needed for your test instead of changing the contract to accommodate a fixture.
3. Attach the input with `hal-simplicity simplicity pset update-input PSET 0 -i SCRIPT:ASSET:0.00001 -c CMR -p 50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0`. That internal key is the BIP341 unspendable key, also used by HAL's info-derived address. A mismatched script or missing UTXO/control block is an environment error, not a policy rejection. The result contains an updated `pset`; use it in following steps.
4. `hal-simplicity simplicity sighash PSET 0 CMR -x SECRET_HEX` computes the transaction digest and a Schnorr signature. The response's `signature` is hex. Repeat with each needed test key against the same PSET/commitment. A signature is tied to that transaction, commitment, and input. Re-sign after changing those values; preserve an old signature deliberately only for a transaction-mutation rejection test.
5. Write the witness JSON using the actual signature values and declared witness shape. Recompile with `-w WITNESS_FILE --json`. Decode its base64 `witness` field to hex for HAL. If the execution interface supports references with `encoding: "base64-to-hex"`, use that mechanical conversion rather than an unavailable utility. Otherwise use the environment's permitted file encoding mechanism.
6. `hal-simplicity simplicity pset run PSET 0 PROGRAM WITNESS_HEX` executes the satisfied program offline. Use the program returned by the witness compilation. Read `success` and `jets`; on rejection inspect each jet's `success`, `input_value`, and `output_value`. JSON `error` indicates setup/decoding failure. HAL may exit zero even when JSON reports failure, so check the JSON result itself.

HAL's default genesis context is consistent between `sighash` and `pset run`. For an explicit genesis hash, pass the same `-g HASH` to both commands. A synthetic PSET/UTXO execution does not establish network inclusion, fee adequacy, funding, or real relative age.

For tests requiring a nondefault transaction version or locktime, HAL's `tx decode` and `tx create` can manipulate raw transaction fields, but `pset create` itself fixes version 2/locktime 0. Do not claim those tests ran if you did not construct and execute the required environment.

## Deterministic development keys

For local testing only, secret 1 (32-byte hex `0000000000000000000000000000000000000000000000000000000000000001`) has x-only public key `79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798`. Secret 2 has key `c6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5`; secret 3 has key `f9308a019258c31049344f85f89d5229b531c845836f99b08601f113bce036f9`. Pad each secret to 64 hex digits. These are public test secrets, never production keys. Alternatively, `hal-simplicity keypair generate` yields development keys; inspect its output to distinguish x-only keys from compressed points.

Test acceptance for each authorized path and rejection of wrong/invalid signatures, wrong witness roles, missing signatures, and changed transactions. For counts, enumerate presence combinations and invalidate a present signature. For locks, exercise boundaries and relevant sequence flags/version constraints, documenting any environment you cannot construct. Keep expected outcomes in your own test records; this skill supplies no contract-specific results.
