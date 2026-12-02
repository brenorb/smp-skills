# SimplicityHL

## Syntax

- Every `let` has a type after the whole pattern: `let (carry, sum): (bool, u8) = jet::add_8(a, b);`. In `match`, the payload carries it: `Some(sig: Signature) => ...`, `Left((a, b): (u8, u8)) => ...`.
- Types: `u1 u2 u4 u8 u16 u32 u64 u128 u256`, `bool`, tuples, `[T; N]`, `List<T, 2^k>` (up to 2^k - 1 elements, `list![...]`), `Option<T>`, `Either<A, B>`, enums. Aliases already defined, never redeclare them: `Pubkey Message Scalar Fe` = `u256`, `Signature` = `[u8; 64]`, `Height Time` = `u32`, `Distance Duration` = `u16`, `Ctx8`, `Point`, `Asset1`, `Amount1`.
- **A hex literal has exactly the type's digits**: `0xff` for `u8`, `0x000003e8` for `u32`, 64 digits for `u256`. Decimal has no such rule, so prefer it. No suffixes.
- None of: operators, `if`, `while`, `for`, indexing, methods, closures, generics, `const`, `assert_eq!`, `return`, recursion. A constant is a function: `fn limit() -> u32 { 1000 }`.
- `match` covers `bool`, `Option`, `Either` and enums, never integers. A non-block arm ends with a comma.
- Define functions before use. A statement that yields a value must be bound: `let _: u32 = jet::version();`. The last expression without `;` is the result.
- `witness::NAME` only in `main`, once per name, with an explicit type. `param::NAME` anywhere.
- `assert!(b)`, `panic!()`, `unwrap(option)`, `is_none::<T>(option)`, `unwrap_left::<RIGHT>(either)`, `unwrap_right::<LEFT>(either)`.

## Casts

`<FROM>::into(x)` reinterprets a value with the same bits, most significant part first. Nothing is implicit.

```simplicityhl
fn split(x: u128) -> (u64, u64) { <u128>::into(x) }                 // (high, low)
fn join(high: u64, low: u64) -> u128 { <(u64, u64)>::into((high, low)) }
fn top_half(digest: u256) -> u128 { let (h, _): (u128, u128) = <u256>::into(digest); h }
fn words(x: u256) -> [u32; 8] { <u256>::into(x) }
fn digits(x: u8) -> [u2; 4] { <u8>::into(x) }
fn widen(i: u4) -> u8 { <(u4, u4)>::into((0, i)) }
fn flip(b: bool) -> bool { <u1>::into(jet::complement_1(<bool>::into(b))) }
```

## Arithmetic

Jets exist for 8, 16, 32 and 64 bits; 128 and 256 bits come from the standard library (project.md) or from limbs. `add_N` returns `(carry, sum)`, `subtract_N` `(borrow, difference)`: assert the flag unless wrapping is intended. `multiply_64` gives the full `u128`. `div_mod_64(a, b)` gives `(quotient, remainder)`, and `(0, a)` when `b` is zero. Shifts take the amount first: `left_shift_32(4, x)`. `high_N()` and `low_N()` are constants, they do not split a value. If a jet does not exist, build the operation:

```simplicityhl
fn le_by_limbs(a: u128, b: u128) -> bool {
    let (ah, al): (u64, u64) = <u128>::into(a);
    let (bh, bl): (u64, u64) = <u128>::into(b);
    match jet::eq_64(ah, bh) { true => jet::le_64(al, bl), false => jet::lt_64(ah, bh), }
}
```

## Loops

```simplicityhl
// array_fold::<f, N>(array, start) and fold::<f, 2^k>(list, start): f(element, accumulator), in order.
fn sum(element: u32, acc: u32) -> u32 { let (_, s): (bool, u32) = jet::add_32(acc, element); s }
// for_while::<f>(start, context): f(accumulator, context, counter). Left stops, Right continues.
fn to_ten(acc: u32, step: u32, i: u4) -> Either<u32, u32> {
    let (_, acc): (bool, u32) = jet::add_32(acc, step);
    match jet::eq_8(<(u4, u4)>::into((0, i)), 9) { true => Left(acc), false => Right(acc), }
}
fn main() {
    assert!(jet::eq_32(array_fold::<sum, 3>([1, 2, 3], 0), 6));
    let list: List<u32, 8> = list![4, 5];
    assert!(jet::eq_32(fold::<sum, 8>(list, 0), 9));
    let done: Either<u32, u32> = for_while::<to_ten>(0, 2);
    assert!(jet::eq_32(unwrap_left::<u32>(done), 20));
}
```

Elements and accumulators can be tuples and arrays. The counter is `u1`, `u2`, `u4`, `u8` or `u16`, so a body runs at most 2 to 65536 times. Build a long specification as one fold per level, from small tested helpers.

## Signatures, hashes and digests

`sha_256_ctx_8_add_N` adds exactly N bytes, big-endian: 1 `u8`, 2 `u16`, 4 `u32`, 8 `u64`, 16 `u128`, 32 `u256`, 64 `[u8; 64]`.

```simplicityhl
fn sha256_32(bytes: u256) -> u256 {
    jet::sha_256_ctx_8_finalize(jet::sha_256_ctx_8_add_32(jet::sha_256_ctx_8_init(), bytes))
}
fn count(pk: Pubkey, signature: Option<Signature>) -> u8 {
    match signature {
        None => 0,
        Some(sig: Signature) => { jet::bip_0340_verify((pk, jet::sig_all_hash()), sig); 1 },
    }
}
fn custom_digest() -> u256 {
    let ctx: Ctx8 = jet::sha_256_ctx_8_init();
    let ctx: Ctx8 = jet::sha_256_ctx_8_add_32(ctx, jet::inputs_hash());
    let ctx: Ctx8 = jet::sha_256_ctx_8_add_4(ctx, jet::current_index());
    let ctx: Ctx8 = jet::annex_hash(ctx, jet::current_annex_hash());    // 00, or 01 || hash
    let ctx: Ctx8 = jet::sha_256_ctx_8_add_32(ctx, unwrap(jet::output_hash(0)));
    jet::sha_256_ctx_8_finalize(ctx)
}
```

Compare a finished digest with its specification item by item: count, order, width, and items that appear twice. Surjection and range proofs enter the output hashes only when that asset or value is confidential.

## Transaction fields

Indexed jets return `Option`, because the index may not exist: `unwrap` to require it. `Asset1` and `Amount1` are `Either<confidential point, explicit value>`.

```simplicityhl
fn explicit_output(index: u32) -> (u256, u64) {
    let (asset, amount): (Asset1, Amount1) = unwrap(jet::output_amount(index));
    (unwrap_right::<Point>(asset), unwrap_right::<Point>(amount))
}
```

Literals in tests and witness files use the same syntax: `0x` hex, `None`, `Some(...)`, `[a, b]`, `(a, b)`, `Left(...)`.
