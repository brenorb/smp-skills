# Project, modules and standard library

`simplex init NAME` creates `Cargo.toml` (crate `simplex_NAME`), `Simplex.toml`, `src/lib.rs` with `pub mod artifacts;`, a sample `simf/p2pk.simf` and a `todo!()` test. Replace the sample and the test. `init` looks up the newest library on crates.io; with no network, write the files by hand with the version `simplex --version` prints. Pin only when a version is required: `cargo add smplx-std@=VERSION`.

`simplex build` compiles every file that has a `fn main`, and writes `src/artifacts/CONTRACT.rs` and `metadata.json`. It exits nonzero on any error. Errors from `build` have no line numbers; the test fixture reports the same error with file, line and column. A file without `main` is a module and gets no artifact. `IO error: No such file or directory` means no file has a `main`.

A generated binding for `simf/vault.simf` is `simplex_NAME::artifacts::vault::VaultProgram`, with `VaultArguments` and `VaultWitness` in `artifacts::vault::derived_vault`. Fields are the lowercase parameter and witness names: `u256` is `[u8; 32]`, `Signature` is `[u8; 64]`, integers, `bool`, tuples, `Option` and `simplex::either::Either` map directly. `VaultProgram::SOURCE` is the flattened source, imports included.

## Split the contract into modules

Use one file for a single short policy. Otherwise split by responsibility, so each part can be read, reused and tested alone:

```text
simf/contract.simf        main only: read witnesses, pick the branch, call it
simf/branches/refund.simf one file per spending path
simf/lib/auth.simf        shared helpers by topic: auth, outputs, math, hashing
```

```simplicityhl
// simf/lib/auth.simf
pub fn check_owner(sig: Signature) { jet::bip_0340_verify((param::OWNER, jet::sig_all_hash()), sig) }
```

```simplicityhl
// simf/contract.simf
use crate::lib::auth::check_owner;
fn main() { check_owner(witness::SIGNATURE) }
```

- The import path is the file path under `simf/`: `use crate::lib::auth::{check_owner, other as alias};`. There are no glob imports and no `mod` files. Two imports with the same name need an alias.
- Only `pub fn` and `pub type` can be imported. An enum can be declared only in a file of the program itself, never in a dependency; if a shared file with an enum is rejected, use `Either`.
- `param::` works in modules. `witness::` works only in `main`: bind it there and pass it.
- Several programs in one project (`simf/deposit.simf`, `simf/withdraw.simf`) share `simf/lib/`. Never copy a helper between them.
- Test a helper directly: `Spend::new("use crate::lib::math::f; fn main() { assert!(jet::eq_64(f(2), 4)); }").accepts()`.

## Standard library

It covers comparison, checked arithmetic, conversion, assertions, boolean logic, and reading assets, amounts and scripts. Install it as in step 1 of the workflow. Using it is not optional style: its functions are tested, and a rewritten one is one more thing to get wrong.

```toml
[dependencies]
std = { git = "https://github.com/BlockstreamResearch/simplicityhl-std.git" }
```

Add `tag = "..."` with the newest release (`git ls-remote --tags URL`) when the contract will be deployed, because the library's code is part of the address.

The installed copy is always the right reference, and names change between releases. Search it instead of guessing:

- `deps/simplicityhl-std-*/docs/stdlib.json` lists every function with its types and panics. Search it for a type such as `u128, u128` or a word such as `amount`; do not read it whole.
- `deps/simplicityhl-std-*/simf/lib/` has the sources. The import path is the file path: `simf/lib/u128/comparison.simf` is `use std::lib::u128::comparison::le_128;`.
- Online, for the newest release: <https://docs.simplicity-lang.org/documentation/stdlib/>, or as JSON <https://raw.githubusercontent.com/BlockstreamResearch/simplicityhl-std/master/docs/stdlib.json>.

Files: `asserts`, `binary`, `op_return`, `secp256k1/operations`, `uN/{convert,math,mul_div}` for u8 to u256, `u128` and `u256/{comparison,bit}`, `utxo/getters/{amount,asset_id,asset_id_with_amount,script_hash}`, `utxo/asserts/{amount,asset_id,asset_id_with_amount}`. Math is overflow-checked and panics unless the name says `_carry`, `_borrow` or `_wide`. Use raw jets where the request needs wrapping or another exact behavior.

If the library cannot be installed, say so and write the helper in `simf/lib/`.
