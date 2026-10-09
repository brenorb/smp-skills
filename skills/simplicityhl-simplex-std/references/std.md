# STD composition with Simplex

## Offline dependency and imports

The bundled `assets/stdlib` package contains the unmodified library modules from
BlockstreamResearch/simplicityhl-std revision
`de95b4e90e67ff5fa420c5f16742c66673014e91`, with its MIT license and file hashes.
This is SimplicityHL source, separate from the Rust `smplx-std` dependency.
Keep Rust `smplx-std = "=0.0.12"` for this toolchain.

After `simplex init contract`, add a local dependency to `contract/Simplex.toml`:

```toml
[dependencies]
std = { path = "../skill/assets/stdlib" }
```

That relative path assumes `workspace/contract` and `workspace/skill` are siblings.
Use the actual supplied skill path for another layout. Simplex resolves `path`
relative to the project manifest and reads the dependency's `Simplex.toml`.
No download, `simplex install`, Git, or additional CLI is needed. Preserve the
bundled source. For a distributable project, vendor the same package with its
license and hashes and update the local path; the surrounding environment may
provide a file-copy operation for this.

Import exported symbols, including grouped imports:

```simplicityhl
use std::lib::asserts::{assert_eq_64, assert_eq_256};
use std::lib::u64::math::{safe_add_64, safe_sub_64, safe_mul_64};
```

`std` is the dependency alias, `lib` is a source directory. Import the leaf
module and its function, without `.simf`. Do not invent Rust traits, generic
arithmetic, or `std::crypto`, `std::transaction`, `std::checksig`, or timelock
APIs. [std-api.md](std-api.md) lists the actual exported signatures. The bundled
source is the authority for cross-module imports and exact behavior.

## Choose the correct operation

| Need | Module / pattern | Semantics |
|---|---|---|
| Equality constraint | `asserts::assert_eq_8/16/32/64/128/256`, `assert_eq_bool` | Fails if unequal; returns `()` |
| Safe amount addition/subtraction/multiplication | `u64::math::safe_add_64`, `safe_sub_64`, `safe_mul_64` | Fails on overflow/borrow |
| Inspect arithmetic failure | `u64::math::checked_*_64` | Returns `Option<u64>`; unwrap or match explicitly |
| Division | `safe_div_64` / `checked_div_64` | Rejects zero divisor, integer quotient; does not require exact divisibility |
| Wider arithmetic | `u128::math`, `u256::math` | Check signature; a full product and a checked same-width product differ |
| Widen integer | `u64::convert::u64_to_u128` / `u64_to_u256` | Zero extension |
| Narrow integer | `u128::convert::safe_u128_to_u64`, analogous widths | Rejects out-of-range values; avoids silent truncation |
| Boolean combination | `binary::{and, or, not, xor}` | Boolean arguments, not integers or unit-returning assertions |
| Greater-than or greater-or-equal | `u64::math::{gt_64, ge_64}`, analogous widths | `ge_64(a,b)` means `a >= b` |
| Null-data output | `op_return::assert_output_is_op_return(index)` | Output exists and is detected as null data; does not constrain its asset or quantity |
| Curve manipulation | `secp256k1::operations` | Conversion/equality/subtraction/normalization; not a full signature policy |

For bounded amounts, prefer safe wrappers to discarding carry or borrow bits.
For a ratio where rounding is intended, specify which side rounds. For an exact
ratio, require the relevant remainder to be zero or compare a checked product.
Widen before multiplying when a valid intermediate can exceed the final width;
safe narrowing verifies the result fits. Reject zero denominators.

## Compose policies

Keep policy logic separate from numeric helpers. STD assertions may compare
script hashes, asset IDs, amounts, or hash digests, but they do not decide what
those commitments should be. A protected output may require all three of script,
asset, and amount. Add only restrictions required by the request.

Use `jet::bip_0340_verify` for signatures, the hashing jets for exact byte
serialization, and the lock jets/current-input checks described in
[timelocks.md](timelocks.md). Signature verification returns unit and fails on
invalid input. Use `Either`/`Option` and `match` for selective paths; boolean
helpers do not make evaluation lazy. Deployment identities remain parameters,
not freely chosen witnesses. STD does not expose chain height or UTXO age and
does not make an upper deadline expressible.

For hashes and custom signature digests, record the ordered fields, byte widths,
endianness, domain separator, and intentional omissions. A full transaction
signature is not a substitute for a requested partial commitment. STD contains
no Winternitz/hash-tree verifier: a complete such policy requires its actual
algorithms and parameter shapes, not merely comparing a witness-supplied root.
Report an incomplete implementation explicitly instead of calling a stub done.

## Build and execute the resolved program

Run `simplex build` and inspect `src/artifacts/metadata.json` and generated
bindings for the intended target. The compiler resolves imports and emits a
flattened `.simf` alongside its Rust binding. Do not feed a source with unresolved
`use std::...` into `TemplateProgram::new_with_unstable`: that API parses an
already resolved program, not a package manifest.

For the reusable execution fixture, point `SOURCE` to the generated flattened
file (inspect its actual path), or use the generated binding's embedded source.
Rerun build after edits before testing. Test the exact resolved policy with
meaningful positive/negative transaction executions. Run ordinary Rust tests
with `simplex test --no-simplex --show-output`; imports, successful metadata, and
arithmetic-only smoke tests do not establish the spending policy is correct.

If discovery silently skips the entrypoint, use the original skill's compiler
probe for its entrypoint grammar diagnostics. It cannot resolve dependency
imports by itself: restore discovery, then use Simplex's configured resolver for
typechecking and flattening. Do not remove imports just to make a probe pass.

Library provenance: [pinned upstream tree](https://github.com/BlockstreamResearch/simplicityhl-std/tree/de95b4e90e67ff5fa420c5f16742c66673014e91).
