# Syntax and common predicates

## Language boundary

- Entry point: `fn main() { ... }` with no arguments and a unit result.
- All `let` bindings require an explicit type after the entire pattern. For destructuring, use `let (carry, total): (bool, u8) = jet::add_8(a, b);`. Do not put types inside a tuple `let` pattern (`let (carry: bool, total: u8) = ...` is invalid). This differs from the inline types required in `match` payload bindings below.
- Fixed integers: `u1`, `u2`, `u4`, `u8`, `u16`, `u32`, `u64`, `u128`, `u256`; `bool` is distinct from `u1`.
- Number literals are bare decimal, hex or binary, with types supplied by the surrounding expression or binding. **A hex literal must have exactly the type's digits**: `u8` takes `0xff`, `u32` takes `0x000003e8`, `u64` 16 digits, `u256` 64 digits. `let x: u32 = 0x3e8;` is a type error; `u1`, `u2` and `u4` take decimal or binary, not hex. Binary likewise needs 1, 2, 4, 8, ... digits. Decimal has no such rule: prefer it. Underscores are allowed. Rust suffixes such as `0u8` are invalid. Use `let zero: u8 = 0;` if a separately typed value is needed.
- Built-in aliases include `Pubkey = u256`, `Signature = [u8; 64]`, `Message = u256`, `Height = u32`, `Time = u32`, `Distance = u16`, `Duration = u16`, and `Ctx8` (SHA256 context). These names are already available: use them directly. **Do not declare `type Pubkey = ...`, `type Signature = ...`, or redefine another built-in alias.** The equals signs here explain the types; they are not declarations to copy into a `.simf` file. Redeclaration is a compiler error.
- Tuples `(A, B)`, arrays `[T; N]`, `Option<T>` (`None`, `Some(value)`), `Either<A, B>` (`Left(value)`, `Right(value)`). Destructure fixed arrays with `let [a, b, c]: [T; 3] = values;`.
- `match` payload bindings need types: `Some(sig: Signature) => ...`, `Left(sig: Signature) => ...`. For ordinary sum types, use two exhaustive arms. Nested sums need nested matches.
- No Rust arithmetic/comparison/boolean operators, `if`, `while`, `for`, indexing syntax, methods, closures, generics, `const`, `assert_eq!`, early `return`, or recursive calls. `match` covers `bool`, `Option`, `Either` and enums, never integers or a `_` arm over values. Use jets, `match`, and the bounded loops below. For a constant, write a function: `fn limit() -> u32 { 1000 }`. A statement that yields a value must be bound: `let _: u32 = jet::version();`. Bindings are immutable; shadowing is supported.
- Functions must be defined before they are called. A final expression without `;` is a return value; `assert!(...)` and signature verification return unit.
- `param::NAME` and `witness::NAME` are inferred from typed use sites. Put explicit type annotations on these bindings. `witness::NAME` is allowed only inside `main`, once per name: bind it there and pass it to helpers. `param::NAME` is allowed anywhere. Do not define `mod param` or `mod witness` inside the contract; concrete values are supplied separately at instantiation/spend time.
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

## Custom digests

A contract can sign or commit to any message. Start a context, add each field in the specified order, finalize. `sha_256_ctx_8_add_N` adds exactly N bytes, big-endian: `add_1` takes `u8`, `add_2` `u16`, `add_4` `u32`, `add_8` `u64`, `add_16` `u128`, `add_32` `u256`, `add_64` a `[u8; 64]` (a `Signature`, or `<(u256, u256)>::into((a, b))`).

```simplicityhl
fn example_digest() -> u256 {
    let ctx: Ctx8 = jet::sha_256_ctx_8_init();
    let ctx: Ctx8 = jet::sha_256_ctx_8_add_32(ctx, jet::inputs_hash());
    let ctx: Ctx8 = jet::sha_256_ctx_8_add_4(ctx, jet::current_index());
    let ctx: Ctx8 = jet::annex_hash(ctx, jet::current_annex_hash());
    let ctx: Ctx8 = jet::sha_256_ctx_8_add_32(ctx, unwrap(jet::output_hash(0)));
    jet::sha_256_ctx_8_finalize(ctx)
}
```

`annex_hash(ctx, option)` adds `00` for `None` or `01 || hash` for `Some`. Indexed jets return `Option` because the index may not exist: `unwrap` them to require it. Compare the finished digest field by field with the specification: count, order and width of every item, including items that appear twice.

## Casts and wide integers

`<FROM>::into(value)` reinterprets a value as another type of the same bit layout. It splits and joins integers, tuples and arrays, most significant part first. Nothing is implicit: destructuring a `u256` as `(u128, u128)` without the cast is a type error.

```simplicityhl
fn split(x: u128) -> (u64, u64) { <u128>::into(x) }                 // (high, low)
fn join(high: u64, low: u64) -> u128 { <(u64, u64)>::into((high, low)) }
fn top_half(digest: u256) -> u128 { let (h, _): (u128, u128) = <u256>::into(digest); h }
fn words(x: u256) -> [u32; 8] { <u256>::into(x) }
fn bytes(x: u256) -> [u8; 32] { <u256>::into(x) }
fn bits(x: u8) -> [u1; 8] { <u8>::into(x) }
fn digits(x: u8) -> [u2; 4] { <u8>::into(x) }
fn widen(i: u4) -> u8 { <(u4, u4)>::into((0, i)) }
fn not(b: bool) -> bool { <u1>::into(jet::complement_1(<bool>::into(b))) }
```

Pad jets widen (`left_pad_low_32_64`), `leftmost_32_8`/`rightmost_32_8` truncate, `left_shift_32(amount, value)` shifts with the amount first. Jets stop at 64 bits, so build 128-bit operations from limbs:

```simplicityhl
fn le_128(a: u128, b: u128) -> bool {
    let (ah, al): (u64, u64) = <u128>::into(a);
    let (bh, bl): (u64, u64) = <u128>::into(b);
    match jet::eq_64(ah, bh) {
        true => jet::le_64(al, bl),
        false => jet::lt_64(ah, bh),
    }
}
fn add_128(a: u128, b: u128) -> (bool, u128) {
    let (ah, al): (u64, u64) = <u128>::into(a);
    let (bh, bl): (u64, u64) = <u128>::into(b);
    let (carry, low): (bool, u64) = jet::add_64(al, bl);
    let (carry, high): (bool, u64) = jet::full_add_64(carry, ah, bh);
    (carry, <(u64, u64)>::into((high, low)))
}
```

`multiply_64(a, b)` gives the full `u128` product, so exact products compare with `le_128`. Comparing `u128` for equality: compare both limbs, or pad both into `u256` and use `eq_256`. `div_mod_64(a, b)` returns `(quotient, remainder)` and returns `(0, a)` when `b` is zero. `subtract_N` returns `(borrow, difference)`: assert the borrow is false when underflow must reject.

## Bounded loops

Loop bodies are named functions; there is no state outside the accumulator.

```simplicityhl
// array_fold::<f, N>(array, initial): f(element, accumulator), first element first.
fn sum(element: u32, acc: u32) -> u32 { let (_, s): (bool, u32) = jet::add_32(acc, element); s }
// for_while::<f>(initial, context): f(accumulator, context, counter). Left stops, Right continues.
fn count_to_ten(acc: u32, step: u32, i: u4) -> Either<u32, u32> {
    let (_, acc): (bool, u32) = jet::add_32(acc, step);
    match jet::eq_8(<(u4, u4)>::into((0, i)), 9) { true => Left(acc), false => Right(acc), }
}
fn main() {
    assert!(jet::eq_32(array_fold::<sum, 3>([1, 2, 3], 0), 6));
    // List<T, 8> holds 0 to 7 elements; the bound is a power of two. fold takes the same f.
    let list: List<u32, 8> = list![4, 5];
    assert!(jet::eq_32(fold::<sum, 8>(list, 0), 9));
    let done: Either<u32, u32> = for_while::<count_to_ten>(0, 2);
    assert!(jet::eq_32(unwrap_left::<u32>(done), 20));
}
```

Elements and accumulators can be tuples and arrays, so a fold can thread a hash context, an index and a running root together. The `for_while` counter is `u1`, `u2`, `u4`, `u8` or `u16`: the body runs at most 2, 4, 16, 256 or 65536 times. A long specification (hash chains, Merkle paths, digit extraction) is a fold per level; write small helpers and test each one before composing them.

## Assets and amounts

`output_amount(i)` and `input_amount(i)` return `Option<(Asset1, Amount1)>`; `current_amount()` returns the pair. `Asset1 = Either<Point, ExplicitAsset>` and `Amount1 = Either<Point, ExplicitAmount>`: `Left` is confidential, `Right` is explicit, `ExplicitAsset = u256`, `ExplicitAmount = u64`.

```simplicityhl
fn explicit_output(index: u32) -> (u256, u64) {
    let (asset, amount): (Asset1, Amount1) = unwrap(jet::output_amount(index));
    (unwrap_right::<Point>(asset), unwrap_right::<Point>(amount))
}
```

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

The complete list with exact types is [jets.md](jets.md). Look a jet up there before using it or concluding that an operation is impossible.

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
