# Simplex project and validation

The binary is `simplex`, although the upstream repository is named `smplx` and Rust packages are `smplx-*`.

## Minimal offline project

`Simplex.toml` (capital S; exact filename):

```toml
[build]
src_dir = "./simf"
simf_files = ["*.simf"]
out_dir = "./src/artifacts"
```

Place the spending program in `simf/contract.simf`. Run `simplex build` in the project directory. For valid discovered source files, this command resolves/typechecks the source, compiles using default parameters, flattens imports, and emits Rust bindings plus `src/artifacts/metadata.json`. No chain daemon or network is required for a self-contained program. The metadata CMR uses default arguments, and is not the deployed CMR of a contract with real public keys. Instantiate with actual arguments to derive its deployment commitment/address.

**Check artifact coverage, not just the exit code.** `simplex build` exits nonzero on parse, alias-redeclaration and type errors. Two cases still mislead: a file without `fn main` is skipped with exit 0, and a fresh project with no entrypoint fails with a bare `IO error: No such file or directory`. A successful build must list every intended entrypoint (for example `contract.simf`) in `metadata.json` and generate its matching Rust binding. Missing coverage is a failed build. Simplex before 0.3.0 also skipped files that fail to parse and still exited 0, so check coverage even more strictly there.

**Build errors carry no line numbers.** For a position, put this diagnostic in `tests/diagnose.rs` and run `simplex test --no-simplex --show-output source_compiles`:

```rust
#[test]
fn source_compiles() {
    use simplex::simplicityhl::{TemplateAst, UnstableFeatures, ast::ElementsJetHinter};
    use simplex::simplicityhl::resolution::DependencyMapBuilder;
    use simplex::simplicityhl::source::{CanonPath, CanonSourceFile};
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("simf/contract.simf");
    let text = std::fs::read_to_string(&path).unwrap();
    let root = CanonPath::canonicalize(path.parent().unwrap()).unwrap();
    let deps = DependencyMapBuilder::new().build(root).unwrap_or_else(|_| panic!("dependency map"));
    let file = CanonSourceFile::new(CanonPath::canonicalize(&path).unwrap(), text.into());
    if let Err(errors) = TemplateAst::new_with_dep(
        file, &deps, &UnstableFeatures::all(), Box::new(ElementsJetHinter),
    ) {
        panic!("\n{}", errors.render_to_string());
    }
}
```

This reports every error with file, line and column, using the same compiler through the SDK; it is not an execution test. If the library's `pub mod artifacts;` prevents it from compiling because artifacts are missing, temporarily remove that declaration, then restore it after a successful `simplex build`. Where Python and Cargo are permitted, the bundled [source checker](../assets/check_source.py) prints the same diagnostics without a test: from the project, run `python3 ABSOLUTE_SKILL_ROOT/assets/check_source.py simf/contract.simf`. It uses the `smplx-std` version from the project's `Cargo.toml` and handles one self-contained source. Keep the actual target source in place throughout; replacing it with a trivial smoke program does not validate the requested contract.

`simplex build` does not require a Cargo project when only generating artifacts. For a Rust SDK project, `simplex init` writes these files. Keep the `smplx-std` version already in the project's `Cargo.toml`; if you must create the file by hand, use the version printed by `simplex --version`.

```toml
# Cargo.toml
[package]
name = "contract-example"
version = "0.1.0"
edition = "2024"

[dependencies]
smplx-std = "VERSION"
```

```rust
// src/lib.rs
pub mod artifacts;
```

The Rust crate name exposed by `smplx-std` is `simplex`. Inspect the generated binding to get the actual program/argument/witness struct names and fields; the generator derives them from the source filename and witness names. Do not guess them. The binding embeds a flattened `.simf` program, supports instantiation with arguments, and supplies typed witness conversion.

`simplex init NAME` creates a Rust SDK project and fetches crates.io package-version metadata. If the provided launcher specifically permits this automatic initializer request, use it to create the project; this does not authorize external research. For an environment prohibiting even package metadata requests, manually create the files above and report that limitation. Self-contained jet-based predicates need no SimplicityHL `std` module dependency.

The initializer already writes `pub mod artifacts;` in `src/lib.rs`; keep that single declaration instead of appending another. The initializer supplies a sample `simf/p2pk.simf` and a dummy `tests/p2pk_test.rs` with `todo!()`. Remove or replace unused scaffolding. Run the build before cargo checks/tests so `src/artifacts` exists.

## Imports when needed

Only exported symbols can be imported. Use `pub fn helper(...) { ... }` in a module file and `use crate::module::helper;` in the caller. A subdirectory module requires the matching `mod.simf`. Dependency imports use configured remappings in `[dependencies]`; installation happens separately before building. If using `std`, pin the SimplicityHL standard library revision and install it before going offline. Avoid dependencies for a handful of signature/hash/lock checks.

## Testing levels

- Build: `simplex build`. Confirm exit status, fresh artifacts, and an entry in metadata for every intended contract. Never accept an empty `sources` map for a project containing an entrypoint.
- Rust bindings: `cargo check --offline` with pre-provisioned dependencies. Missing caches are an environment issue, not evidence that contract syntax is wrong.
- Execution: instantiate a `simplicityhl::TemplateAst` (named `TemplateProgram` before SimplicityHL 0.8) with `Arguments`, resolve its `WitnessValues`, build an `ElementsEnv` with the spending transaction/UTXOs/CMR/control block/genesis hash, then execute the satisfied redeem node with `BitMachine`. Real Schnorr signatures must be calculated over that environment's `sig_all_hash`.
- Integration: Rust functions marked `#[simplex::test]` receive a `simplex::TestContext`; `simplex test` orchestrates local Elements/Electrs and requires the corresponding binaries/cargo dependencies. It may start services and is distinct from the offline build.
- Offline behavior tests: ordinary Rust `#[test]` functions can use the supplied fixture and run under `simplex test --no-simplex --show-output`. This still uses Simplex's real test runner and compiles the generated SDK bindings. Read [testing.md](testing.md) for a complete fixture API.

Test valid and invalid signatures against actual transaction hashes. For multisig, enumerate all presence subsets; verify all present signatures, including a deliberately invalid extra signature. For a refund branch, test delay below/at/above the value, disabled/time sequences, old transaction versions, and unrelated delayed inputs. Document the absence of chain-height upper bounds rather than fabricating a test that claims to enforce one.
