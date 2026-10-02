Build the requested contract as a self-contained SimplicityHL project using the supplied local Simplex skill.

This is a closed-book coding task. Do not call any tools, read any files, browse the web, consult other chats, delegate, or access any external resource. All permitted information is below. Produce the complete project files in your answer; the evaluator will materialize and compile them with Simplex 0.0.12. Do not claim you ran builds or tests. Do not install anything.

Return a single JSON object with:
{"files": {"relative/path": "complete file content"}, "limitations": ["any requirement that cannot be faithfully implemented"], "validation_plan": ["concrete acceptance/rejection cases"]}

Include Simplex.toml and simf/contract.simf, plus a concise README.md explaining parameters, witnesses, and spending paths. Rust SDK scaffolding is optional. Do not include generated artifacts. Preserve the requested semantics; explicitly report any expressibility limitation and identify any approximation. No extra prose outside the JSON object.

CONTRACT REQUEST:
# Anonymized contract recreation set

These are ordered from easiest to hardest to recreate. Each entry is written as a request from a person to an engineer. The IDs are stable labels; they carry no meaning beyond the implementation index in the companion file.

Unless stated otherwise, “signature” means a valid signature over the transaction data specified by the contract, and “height” means the current blockchain height.


## C02

I want the same single-key spend, but the contract should store only the hash of the expected public key. The spender must reveal the public key and prove that it both hashes to the stored value and signs the transaction.

- Parameter: expected public-key hash `132f39a98c31baaddba6525f5d43f2954472097fa15265f45130bfdb70e51def`.
- Require the supplied public key to hash to that value.
- Require a valid signature from the supplied key over the complete transaction digest.

SUPPLIED SKILL:

--- SKILL FILE: SKILL.md ---
---
name: simplicityhl-simplex
description: Write and debug SimplicityHL contracts and Simplex projects for Liquid, including transaction signatures, witnesses, hashes, multisig, timelocks, and covenants.
---

# SimplicityHL with Simplex

Write `.simf` spending conditions for Liquid using Simplex. SimplicityHL resembles Rust but has different syntax, types, and consensus semantics. Treat a contract as a predicate on a spending transaction: successful completion authorizes the spend; failed assertions reject it.

Use the user's supplied resources and access restrictions. In an offline task, these references are sufficient; do not fetch their source links. If tools are prohibited, return complete files and a validation plan without claiming to have run commands.

## Workflow

1. Identify deployment parameters (`param::NAME`), spend-time witnesses (`witness::NAME`), and the authorization conditions of each branch. Deployment keys must not come from an unbound witness. Preserve exact numeric thresholds and literal hashes.
2. Check that the requested behavior is expressible. The contract cannot read current chain height or UTXO age. Timelocks enforce transaction lower bounds via consensus, not an upper deadline. Explain any mismatch explicitly and label a closest implementation as an approximation.
3. Write a self-contained contract using jets for small predicates. Read [language.md](references/language.md) for syntax and signature/hash patterns. Read [timelocks.md](references/timelocks.md) for any height/delay logic. Read [simplex.md](references/simplex.md) for project files, imports, generated bindings, and testing.
4. Build with `simplex build` from the project directory. Fix diagnostics from the actual pinned compiler. Built-in aliases such as `Pubkey` and `Signature` already exist; do not redeclare them. Confirm the intended contract appears in generated metadata: the pinned CLI can silently skip an unparseable source even with a zero exit code. Read the build caveat in [simplex.md](references/simplex.md).
5. Validate acceptance and rejection cases, including altered transaction signatures, missing/invalid signatures, threshold boundaries, and timelock flags. Distinguish compilation, execution in a transaction environment, and blockchain consensus validation.

Keep the implementation small. Prefer fixed tuple/array destructuring and small functions over speculative abstractions. Define callees before callers. Parameterize keys when the user has not supplied values. Do not invent live keys or private keys.

## Authorization

- `jet::bip_0340_verify((pk, jet::sig_all_hash()), sig)` verifies a BIP340 Schnorr signature over the complete Simplicity transaction digest. It returns `()`, failing on an invalid signature. Do not use it as a boolean.
- A `Pubkey` is the 32-byte x-only key (`u256`); `Signature` is a 64-byte value (`[u8; 64]`). Hash a revealed key's 32 bytes, not a compressed 33-byte encoding.
- If the user asks for exactly N signatures, every present signature must verify and the count must equal N. An invalid present signature must reject, even if N other signatures verify. Do not replace equality with a minimum threshold.
- Use `Option<Signature>` for optional signatures and `Either<...>` to encode mutually exclusive spend paths. An explicit `match` is evaluated only on the chosen branch.

## Covenants and state

Transaction outputs can be constrained using jets such as `num_outputs`, `output_script_hash`, and `output_amount`; unwrap optional output values and compare at the correct bit width. Matching only a script hash does not preserve asset or amount. State is carried by UTXOs; changing it requires spending and creating an output with an enforced new commitment. Avoid adding output restrictions when the user requests only a signature gate.

Sources and pinned versions: [provenance.md](references/provenance.md). The references describe Simplex 0.0.12 with SimplicityHL 0.7.2, verified against the executable and upstream source on 2026-10-01.

--- SKILL FILE: references/language.md ---
# Syntax and common predicates

## Language boundary

- Entry point: `fn main() { ... }` with no arguments and a unit result.
- All `let` bindings require explicit types, including destructuring: `let (carry, total): (bool, u8) = jet::add_8(a, b);`.
- Fixed integers: `u1`, `u2`, `u4`, `u8`, `u16`, `u32`, `u64`, `u128`, `u256`; `bool` is distinct from `u1`.
- Built-in aliases include `Pubkey = u256`, `Signature = [u8; 64]`, `Message = u256`, `Height = u32`, `Time = u32`, `Distance = u16`, `Duration = u16`, and `Ctx8` (SHA256 context). These names are already available: use them directly. **Do not declare `type Pubkey = ...`, `type Signature = ...`, or redefine another built-in alias.** The equals signs here explain the types; they are not declarations to copy into a `.simf` file. Redeclaration is a compiler error.
- Tuples `(A, B)`, arrays `[T; N]`, `Option<T>` (`None`, `Some(value)`), `Either<A, B>` (`Left(value)`, `Right(value)`). Destructure fixed arrays with `let [a, b, c]: [T; 3] = values;`.
- `match` payload bindings need types: `Some(sig: Signature) => ...`, `Left(sig: Signature) => ...`. For ordinary sum types, use two exhaustive arms. Nested sums need nested matches.
- No Rust arithmetic/comparison/boolean operators, `if`, `while`, `for`, indexing syntax, methods, early `return`, or recursive calls. Use jets and `match`. Bindings are immutable; shadowing is supported.
- Functions must be defined before they are called. A final expression without `;` is a return value; `assert!(...)` and signature verification return unit.
- `param::NAME` and `witness::NAME` are inferred from typed use sites. Put explicit type annotations on these bindings. Do not define `mod param` or `mod witness` inside the contract; concrete values are supplied separately at instantiation/spend time.
- `assert!(condition)` rejects when false. `panic!()` rejects unconditionally. `unwrap(option)` rejects `None`; `unwrap_left::<OtherType>(either)` rejects `Right`; `unwrap_right::<OtherType>(either)` rejects `Left`.

## Signature and SHA256 helpers

```simplicityhl
fn verify_transaction(pk: Pubkey, sig: Signature) {
    let digest: u256 = jet::sig_all_hash();
    jet::bip_0340_verify((pk, digest), sig);
}

fn sha256_32(bytes: u256) -> u256 {
    let ctx: Ctx8 = jet::sha_256_ctx_8_init();
    let ctx: Ctx8 = jet::sha_256_ctx_8_add_32(ctx, bytes);
    jet::sha_256_ctx_8_finalize(ctx)
}
```

For a hash gate, compute the hash then `assert!(jet::eq_256(computed, expected));`. SHA256 state initialization, add-32, and finalization implement SHA256 over exactly the 32-byte value. Equality on a `Pubkey`/hash uses `eq_256`, a block height `eq_32`, and a small signature count `eq_8`.

## Optional signatures and exact thresholds

Verify a present signature before counting it. Example helper:

```simplicityhl
fn optional_count(pk: Pubkey, maybe_sig: Option<Signature>) -> u8 {
    match maybe_sig {
        None => 0,
        Some(sig: Signature) => {
            verify_transaction(pk, sig);
            1
        },
    }
}
```

For a fixed small number of slots, unroll calls. `jet::add_8(a, b) -> (bool, u8)` returns `(carry, sum)`; assert carry is false with `match carry { false => (), true => panic!(), };` when overflow is possible. For sums of at most three 0/1 values, there cannot be a carry; document that bound if discarding it. Compare the final count using equality when the requirement says "exactly". Use a deployment `u8` parameter for a configurable threshold, optionally asserting it lies in the intended range.

## Useful jets

| Call | Result | Purpose |
| --- | --- | --- |
| `jet::eq_8(a, b)`, `eq_16`, `eq_32`, `eq_64`, `eq_256` | `bool` | Equality at the specified width |
| `jet::lt_32(a, b)`, `le_32`, `le_16`, `le_64` | `bool` | Less than / less than or equal |
| `jet::add_8(a, b)`, `add_32`, `add_64` | `(bool, uint)` | Carry and sum |
| `jet::subtract_64(a, b)` | `(bool, u64)` | Borrow and difference |
| `jet::sig_all_hash()` | `u256` | Complete transaction signature digest |
| `jet::bip_0340_verify((pk, msg), sig)` | `()` | Assert valid signature |
| `jet::current_sequence()` | `u32` | Current input's sequence |
| `jet::version()` | `u32` | Spending transaction version |
| `jet::tx_lock_height()` | `Height` | Effective transaction height lock; not chain height |
| `jet::num_outputs()` | `u32` | Output count |
| `jet::current_script_hash()` | `u256` | Hash of current input script |
| `jet::output_script_hash(index)` | `Option<u256>` | Hash of output script |
| `jet::output_is_fee(index)` | `Option<bool>` | Whether output is a fee output |

Values serialized for arguments/witnesses use language literals: hex numbers start `0x`; optional signatures use `None`/`Some(0x...)`; arrays use `[a, b, c]`; sum paths use `Left(...)`/`Right(...)`. JSON `.wit` entries can be bare literal strings resolved against declared types, or `{ "value": "...", "type": "..." }`. A concrete signature must have 64 bytes. Public parameters belong in an argument file, not a spender-controlled witness.

--- SKILL FILE: references/provenance.md ---
# Sources

Read on 2026-10-01; these URLs record provenance, not a requirement to browse during an offline task.

- https://docs.simplicity-lang.org/ and https://docs.simplicity-lang.org/llms-full.txt
- https://docs.simplicity-lang.org/simplicityhl-reference/match_expression/
- https://docs.simplicity-lang.org/simplicityhl-reference/builtin/
- https://docs.simplicity-lang.org/documentation/timelocks/
- https://docs.simplicity-lang.org/documentation/simplex/
- https://docs.simplicity-lang.org/documentation/witness-format/
- https://github.com/BlockstreamResearch/smplx at `5472e9149d60f4b618e827c061c395aa7215c137`
- Simplex binary release https://github.com/BlockstreamResearch/smplx/releases/tag/v0.0.12

The docs' examples and README contain older conventions. The pinned CLI source defines `Simplex.toml`; relative-lock guidance is taken from the timelock page's current-input workaround, rather than older examples using deprecated jets. The actual executable and independent execution tests are the final checks of version-specific behavior.

--- SKILL FILE: references/simplex.md ---
# Simplex project and validation

Verified toolchain: Simplex 0.0.12 / SimplicityHL 0.7.2. The binary is `simplex`, although the upstream repository is named `smplx` and Rust packages are `smplx-*`.

## Minimal offline project

`Simplex.toml` (capital S; exact filename used by the pinned CLI):

```toml
[build]
src_dir = "./simf"
simf_files = ["*.simf"]
out_dir = "./src/artifacts"
```

Place the spending program in `simf/contract.simf`. Run `simplex build` in the project directory. For valid discovered source files, this command resolves/typechecks the source, compiles using default parameters, flattens imports, and emits Rust bindings plus `src/artifacts/metadata.json`. No chain daemon or network is required for a self-contained program. The metadata CMR uses default arguments, and is not the deployed CMR of a contract with real public keys. Instantiate with actual arguments to derive its deployment commitment/address.

**Check artifact coverage, not just the exit code.** Simplex 0.0.12's source discovery silently skips files that its parser rejects, including files redeclaring built-in aliases. With no valid discovered sources, a fresh project may report a misleading output-path IO error; if the output directory already exists, it can return success with `"sources": {}`. A successful build must include every intended entrypoint (for example `contract.simf`) in `metadata.json` and generate its matching Rust binding. Missing coverage is a failed build. Use the SimplicityHL compiler directly to obtain the real source diagnostic if available; do not "fix" a skipped source by creating an empty output directory and declaring success.

`simplex build` does not require a Cargo project when only generating artifacts. For a Rust SDK project, add these files:

```toml
# Cargo.toml
[package]
name = "contract-example"
version = "0.1.0"
edition = "2024"

[dependencies]
smplx-std = "=0.0.12"
```

```rust
// src/lib.rs
pub mod artifacts;
```

The Rust crate name exposed by `smplx-std` is `simplex`. Inspect the generated binding to get the actual program/argument/witness struct names and fields; the generator derives them from the source filename and witness names. Do not guess them. The binding embeds a flattened `.simf` program, supports instantiation with arguments, and supplies typed witness conversion.

`simplex init NAME` is convenient in an online environment but fetches crates.io data. In an offline task, manually create the files above. Do not invoke `simplex install`, cargo downloads, or initializer commands when network access is prohibited. Self-contained jet-based predicates need no `std` dependency.

## Imports when needed

Only exported symbols can be imported. Use `pub fn helper(...) { ... }` in a module file and `use crate::module::helper;` in the caller. A subdirectory module requires the matching `mod.simf`. Dependency imports use configured remappings in `[dependencies]`; installation happens separately before building. If using `std`, pin the SimplicityHL standard library revision and install it before going offline. Avoid dependencies for a handful of signature/hash/lock checks.

## Testing levels

- Build: `simplex build`. Confirm exit status, fresh artifacts, and an entry in metadata for every intended contract. Never accept an empty `sources` map for a project containing an entrypoint.
- Rust bindings: `cargo check --offline` only with pre-provisioned dependencies. Missing caches are an environment issue, not evidence that contract syntax is wrong.
- Execution: instantiate a `simplicityhl::TemplateProgram` with `Arguments`, resolve its `WitnessValues`, build an `ElementsEnv` with the spending transaction/UTXOs/CMR/control block/genesis hash, then execute the satisfied redeem node with `BitMachine`. Real Schnorr signatures must be calculated over that environment's `sig_all_hash`.
- Integration: Rust functions marked `#[simplex::test]` receive a `simplex::TestContext`; `simplex test` orchestrates local Elements/Electrs and requires the corresponding binaries/cargo dependencies. It may start services and is distinct from the offline build.

Test valid and invalid signatures against actual transaction hashes. For multisig, enumerate all presence subsets; verify all present signatures, including a deliberately invalid extra signature. For a refund branch, test delay below/at/above the value, disabled/time sequences, old transaction versions, and unrelated delayed inputs. Document the absence of chain-height upper bounds rather than fabricating a test that claims to enforce one.

--- SKILL FILE: references/timelocks.md ---
# Timelocks and their limits

The program sees transaction fields, not current blockchain height/time or the actual age of a UTXO. Consensus rejects transactions whose declared minimum time has not yet arrived. Checking a witness named "current height" is not a trustworthy time check.

## Absolute minimum block height

`jet::check_lock_height(min_height)` asserts the effective transaction lock height is at least `min_height`. Use `Height` (`u32`). The transaction must encode a height lock (`nLockTime < 500000000`) and have a non-final sequence, commonly `0xfffffffe`. Final sequences can disable effective locktime. Actual inclusion rules are separate from program execution; do not claim that executing a program proves a transaction can enter a block at an exact boundary.

## Relative minimum blocks: current input workaround

Do not use `check_lock_distance`, `check_lock_duration`, `tx_lock_distance`, or `tx_lock_duration`: these deprecated jets aggregate input locks incorrectly. Inspect the current input's sequence, require transaction version at least 2, and reject a disabled or time-based sequence for a block delay:

```simplicityhl
fn require_block_delay(minimum: Distance) {
    assert!(jet::le_32(2, jet::version()));
    let parsed: Option<Either<Distance, Duration>> =
        jet::parse_sequence(jet::current_sequence());
    match parsed {
        None => panic!(),
        Some(lock: Either<Distance, Duration>) => match lock {
            Left(blocks: Distance) => assert!(jet::le_16(minimum, blocks)),
            Right(seconds: Duration) => panic!(),
        },
    }
}
```

For a 1000-block delay, use current-input `nSequence = 1000` with transaction version at least 2. BIP68 disable bit (bit 31) and time-unit bit (bit 22) matter; `parse_sequence` rejects/identifies them. Another input with a large sequence must not satisfy this input's delay. `Duration` uses 512-second units, not seconds.

## Deadlines and refund branches

Timelocks only impose lower bounds. A cooperatively authorized spend valid before a timeout remains possible afterward until a competing refund spends the UTXO. Comparing `tx_lock_height()` to a maximum does not enforce an expiry: a spender can keep an old locktime.

When a user asks for cooperative approval before a deadline and a unilateral refund after it, a useful expressible design is an `Either` witness: cooperative signatures in one branch; the refund signature plus minimum lock in the other. State plainly that the cooperative branch remains usable after the timeout. If strict expiry is required, report that it cannot be implemented as a standalone predicate with the given inputs; discuss external preemption/state updates only as a separate design requiring additional assumptions.

An escrow permitting immediate two-party agreement and delayed sender refund should retain the immediate agreement branch. Apply the relative lock only in the refund branch; requiring it globally would prevent immediate agreements. The escrow key alone must never satisfy a branch. Exactly two signatures means reject a third present signature in the agreement branch.
