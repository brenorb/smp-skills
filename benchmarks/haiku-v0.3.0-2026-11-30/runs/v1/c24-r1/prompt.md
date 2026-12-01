Use the local skill at /private/tmp/claude-501/-Users-brenorb-code-PROJECTS-BLOCKSTREAM-smp-skills/63e87847-b175-4ea0-ab77-53f4a0cce17b/scratchpad/bench/runs/v1/c24-r1/skill/SKILL.md to build the contract below with Simplex. Read it first, then the references it points to as needed. Create an actual project with `simplex init contract`, put the spending program in `contract/simf/contract.simf`, compile it, write and run meaningful acceptance/rejection execution tests, and repair failures. Finish with a concise report of the interface, validation and any limitations. Do not substitute a stub or smaller module for the requested policy; disclose incomplete work.

Your fresh workspace is /private/tmp/claude-501/-Users-brenorb-code-PROJECTS-BLOCKSTREAM-smp-skills/63e87847-b175-4ea0-ab77-53f4a0cce17b/scratchpad/bench/runs/v1/c24-r1. The assigned skill and its bundled resources, your own project files, native CLI help and compilation/test diagnostics are the only permitted information sources. Do not use the internet, other skills, outside files, dependency sources or reference implementations.

Only the `files` and `cli` tools are available. Execute commands through cli, program simplex. No shell, Python, direct Cargo, downloads, install or regtest commands. Run tests with `simplex test --no-simplex --show-output`. Keep skill/ and toolbox/ unchanged. Commands are synchronous; wait for each result. The session is fully offline; dependencies are already provisioned. Session limit: 2400 seconds. Create real files and execute tests; a validation plan is not execution.

# Shared conventions

- Target the Elements/Simplicity transaction environment. Deployment parameters are fixed when constructing the program; witnesses are spender data. Transaction fields and native environment hashes must come from the environment, not from witness assertions. Reject missing required fields or failed native operations. Equivalent role/witness names are allowed; compare acceptance under ABI adaptation, not identical compiled bytes or interchangeable signatures between different program commitments.
- Ordinary spend signatures are 64-byte BIP340 Schnorr signatures over native `jet::sig_all_hash()` with a 32-byte x-only secp256k1 public key. This means the native full-signature digest, not a hash of arbitrary serialized transaction bytes. Report/custom signatures use the exact messages stated below.
- `H` means ordinary SHA-256; `||` means byte concatenation. `BE32`, `BE64` and other explicitly sized integer encodings use unsigned big-endian bytes. Hashes and asset IDs retain their native 32-byte order. All named `*_hash` primitives below mean the exact native jet values, not an invented flattened transcript. `G` is `genesis_block_hash`, `E` is `tap_env_hash`, `i` is `current_index`, `V` is `version`, and `L` is raw `lock_time`. `E` commits to the executing leaf, tap path and internal key.
- `inputs_hash` commits to outpoints/pegin domains, sequences and annexes; `input_utxos_hash` commits to asset/value and script data of all spent outputs. Neither is an issuance commitment. `input_hash(i)` binds that input's outpoint/pegin domain, sequence and annex. `input_utxo_hash(i)` binds its asset/value and script. `output_hash(i)` includes asset/value, nonce, script and range-proof data, excluding surjection proofs. `outputs_hash` aggregates those output fields; `output_scripts_hash` aggregates only scripts. `issuances_hash` covers every input's issuance data, including absence markers; adding an input can change it even with no issuance. `output_surjection_proofs_hash` is separate.
- Effective absolute lock height is raw lock time if it is below `500000000` and at least one input sequence is nonfinal; otherwise it is zero. Effective absolute lock time is raw lock time if it is at least `500000000` and at least one input sequence is nonfinal; otherwise it is zero. Height/time requirements below are lower-bound comparisons on these effective transaction values. They do not inspect the current chain tip or clock. Node inclusion/finality is separate from contract execution. A lower bound of zero does not imply an additional nonfinal or domain check.
- For C05/C07 only, aggregate relative block distance is zero for version below 2; otherwise it is the maximum low-16-bit distance among all inputs whose sequence has bit31 clear and bit22 clear, or zero if none qualify. Another input may satisfy this check. C09 explicitly uses the current input instead.
- Sample fixed keys are `A=79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798`, `B=c6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5`, `C=f9308a019258c31049344f85f89d5229b531c845836f99b08601f113bce036f9`. Use these literals where assigned. A generic template may be instantiated with them, but a different deployment is not the requested instance.
- Do not add signatures, time limits, exact input/output counts, payout destinations, asset checks or fee policies unless the particular request states them. Other inputs execute their own programs and the transaction must separately satisfy ledger consensus. Passing this predicate alone is not proof of the full protocol's economic guarantees.

# Contract request

Implement a hash-based signature verifier with the exact predicate below. It accepts a supplied 32-byte message digest, a public key consisting of a 16-byte seed and 16-byte expected composite root, a selected stateful or stateless proof, and the 16-byte root of the unselected branch. The message digest is an input; do not derive it from the transaction. The verifier reconstructs the selected branch root and checks the composite root. The term “stateful” identifies a signature format: this verifier does not read, maintain, advance, or enforce uniqueness of signer state.

The parameters are `n=16`, `w=4`, `l=64`, `S_wn=140`, `h_sf=207`, `h_sl=24`, `d=2`, `k=6`, `a=22`, and `R_SIZE=32`. Implement the conventions stated here, including the five supplied forest paths, exact digit-sum condition, and unusual stateful tree arithmetic.

Input shape and ordering:

- A one-time signature is `(randomness: u256, counter: u32, chain_values: [u128; 64])`.
- A stateful signature is `(one_time_signature, authentication_path: List<u128, 512>, key_index: u32)`. The list has anywhere from zero through 511 entries, in leaf-to-root order.
- A forest part is `(secret_value: u128, authentication_path: [u128; 22])`. A forest signature is `(randomness: u256, (first_four_parts: [forest_part; 4], fifth_part: [forest_part; 1]))`.
- A stateless tree-layer signature is `(one_time_signature, authentication_path: [u128; 12])`. A stateless signature is `(forest_signature, [tree_layer_signature; 2])`, ordered from lower to upper layer.
- The whole proof is `(message_digest: u256, (seed: u128, expected_root: u128), Either<stateful_signature, stateless_signature>, unselected_root: u128)`. `Left` selects stateful and `Right` selects stateless. These are typed integers, tuples, arrays, and the bounded list, rather than a separate byte-stream parser.

All hashes use ordinary SHA-256, with its standard padding, over exactly the byte strings specified below. Write `E_b(x)` for the unsigned integer `x` encoded in exactly `b` bytes, big-endian, and `||` for concatenation. Treat every hash output as a big-endian integer when extracting bits. Write `H(X)` for the first 16 bytes of `SHA256(X)`, interpreted as `u128`; truncation always keeps the high half. This local definition of `H` overrides any shared definition of `H` as full SHA-256. Let `P = E_16(seed) || 48 zero bytes`. Thus `P` is exactly 64 bytes, including all 48 zero bytes; those bytes are part of each hash message, not SHA padding.

The 32-byte address is

`A(L,T_high,T_low,type,u,v,w) = E_4(L) || E_4(T_high) || E_8(T_low) || E_4(type) || E_4(u) || E_4(v) || E_4(w)`.

All address arguments not explicitly populated are zero. Arithmetic on stored `u32` heights wraps modulo `2^32` wherever specified. Array and path iterations follow input order.

One-time reconstruction, used by both modes:

Given a 16-byte digest `D`, key index `q`, layer `L`, tree address `(T_high,T_low)`, chain-domain type `c`, and leaf-domain type `p`, split `D` into 64 base-four digits `d_0,...,d_63` in big-endian order. Equivalently, `d_j = (D >> (126-2j)) & 3`. Require `sum(d_j) = 140`. There are exactly 64 chains and no extra checksum chains or conventional complement-checksum digits.

For each signature chain value `s_j`, start with `x=s_j`. For each integer `t` from `d_j` through `2`, inclusive, replace

`x = H(P || A(L,T_high,T_low,c,q,j,t) || E_16(x))`.

When `d_j=3`, perform no hashes. Denote the resulting endpoints by `x_0,...,x_63`. The reconstructed leaf is

`H(P || A(L,T_high,T_low,p,q,0,0) || E_16(x_0) || ... || E_16(x_63))`.

Stateful branch:

Let its one-time signature be `(R,C,S)`, its key index be `q`, and its supplied path be `b_0,...,b_(m-1)`. First compute

`D0 = H(A(0,0,0,4,0,0,0) || E_32(R) || E_16(seed) || E_16(expected_root) || E_32(message_digest))`,

then

`D1 = H(A(0,0,0,3,q,0,0) || E_16(seed) || E_16(D0) || E_4(C))`.

Use `D1` and chain values `S` for one-time reconstruction with `L=0`, both tree address components zero, chain type `0`, and leaf type `1`. Let that leaf be `v`. Initialize `h=1` and `right=true` if `q=207`; otherwise initialize `h=(207-q) mod 2^32` and `right=false`.

For each supplied sibling `b`, use `(left,right_node)=(b,v)` if `right=true`, and `(v,b)` otherwise. Replace

`v = H(P || A(0,0,0,2,0,h,0) || E_16(left) || E_16(right_node))`,

then set `h=(h+1) mod 2^32` and `right=true`. Return `v` after the entire supplied list. With an empty list, return the leaf. Do not add an index-range assertion or require the path length to agree with `q` or `207`: all `u32` indices are admitted to this calculation, including those greater than 207.

Stateless branch:

Let the forest randomness be `R`. Compute the full 32-byte digest

`F = SHA256(A(0,0,0,14,0,0,0) || E_32(R) || E_16(seed) || E_16(expected_root) || E_32(message_digest))`.

For `j=0,...,5`, set `i_j = (F >> (234-22j)) & 0x003fffff`. Require `i_5=0`. Only five forest parts, for `j=0,...,4`, are provided. Do not synthesize or hash a sixth part or append a sixth root.

Extract `B=(F >> 96) & 0xffffffff` and `z=(((B << 4) mod 2^32) >> 8)`. Set `q=z & 0x0fff` and `T=z >> 12`. In particular, `z` is 24 bits, and this exact extraction discards the high four and low four bits of `B`.

For forest part `j` with secret value `s` and its 22 siblings, initialize `i=i_j` and

`v = H(P || A(0,0,z,6,j,0,i) || E_16(s))`.

For sibling number `r=1,...,22`, use `(left,right_node)=(v,b)` when `i` is even and `(b,v)` when `i` is odd. Set `i=floor(i/2)` before hashing and replace

`v = H(P || A(0,0,z,7,j,r,i) || E_16(left) || E_16(right_node))`.

Let the five resulting roots be `v_0,...,v_4`, in part order. The forest public value is

`M = H(P || A(0,0,z,8,0,0,0) || E_16(v_0) || ... || E_16(v_4))`.

Now process the two tree-layer signatures in order. Initially `L=0`, key index `q` and tree address `T` are as extracted above, and the message is `M`. For the layer's one-time signature `(_,C,S)`, ignore its 32-byte randomness field entirely. Compute

`D = H(A(L,0,T,13,q,0,0) || E_16(seed) || E_16(M) || E_4(C))`.

Reconstruct the one-time leaf from `D` and `S`, using key index `q`, layer `L`, tree address `(0,T)`, chain type `10`, and leaf type `11`; enforce the same digit sum of 140. Initialize `i=q`. For each of the 12 siblings, numbered `r=1,...,12`, choose `(left,right_node)=(v,b)` if `i` is even and `(b,v)` if odd, then set `i=floor(i/2)` and replace

`v = H(P || A(L,0,T,12,0,r,i) || E_16(left) || E_16(right_node))`.

After the layer, set `M=v`, set the next key index to the old `T`, set `T=(old T >> 12) & 0x0fff`, and increment `L`. Therefore the upper layer has key index equal to the originally extracted 12-bit `T`, tree address zero, and layer address one. Return the upper layer's `M`. Do not compare either layer's root separately against the expected composite root.

Final acceptance:

For stateful mode set `(left_root,right_root)=(selected_branch_root,unselected_root)`; for stateless mode set `(left_root,right_root)=(unselected_root,selected_branch_root)`. Compute

`root = H(P || A(0,0,0,16,0,0,0) || E_16(left_root) || E_16(right_root))`.

Accept exactly when all the applicable digit-sum and sixth-index assertions passed and `root=expected_root` byte-for-byte. The unselected root is supplied proof data. The verifier includes no additional state tracking, signature-randomness validation, parameter negotiation, or rejection conditions beyond this predicate and the stated input types.
