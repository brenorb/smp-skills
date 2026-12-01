# Hash-based signature verifier: not implemented (blocked)

`simf/contract.simf` was intentionally NOT written. No stub or reduced policy was substituted.

Probe results from `simplex build` (Simplex 0.3.0 toolchain, this session), each a separate compile of probe code:

1. Tuple destructuring of integers is rejected:
   - `let (hi, lo): (u128, u128) = d;` with `d: u256` -> `Expected expression of type (u128, u128), found type u256`
   - `let (a, b): (u64, u64) = x;` with `x: u128` -> same class of error (down to `(u1, u1)` from `u2`).
2. No implicit integer <-> byte conversion:
   - `fn f(x: u256) -> [u8; 32] { x }` -> `Expected [u8; 32], found u256` (same for u128/[u8;16], u32/[u8;4]).
   - `jet::sha_256_ctx_8_add_N` takes a `[u8; N]` byte array, not an integer.
3. Missing jets: `eq_128`, `add_128`, `divide_128`, `and_128`, `xor_128`, `low_128`.

Consequence: the predicate's `E_16`/`E_4`/`E_8`/`E_32` encodings of integer values, and the base-4 digit extraction
`d_j = (D >> (126-2j)) & 3` from a `u128` digest, have no in-language expression in this toolchain.
Also, the stateful `List<u128, 512>` path needs a bounded fold or iteration form that was not probed.

Unblocking options (user decision): a SimplicityHL standard library providing integer/byte conversion and bit
extraction (`std` dependency in `Simplex.toml`, which needs network to install), or a different interface where
the byte encodings and digit vectors are supplied as byte-array witnesses (a changed interface, not the requested one).
