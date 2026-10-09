# Pinned STD function index

Import from `std::lib::<module>::<function>`. Inspect the corresponding bundled `.simf` for the implementation when needed. The index contains exported signatures, not complete policies.

## lib::asserts

`pub fn assert_eq_1(a: u1, b: u1)`

`pub fn assert_eq_8(a: u8, b: u8)`

`pub fn assert_eq_16(a: u16, b: u16)`

`pub fn assert_eq_32(a: u32, b: u32)`

`pub fn assert_eq_64(a: u64, b: u64)`

`pub fn assert_eq_128(a: u128, b: u128)`

`pub fn assert_eq_256(a: u256, b: u256)`

`pub fn assert_eq_bool(a: bool, b: bool)`

`pub fn assert_none_1(val: Option<u1>)`

`pub fn assert_none_8(val: Option<u8>)`

`pub fn assert_none_16(val: Option<u16>)`

`pub fn assert_none_32(val: Option<u32>)`

`pub fn assert_none_64(val: Option<u64>)`

`pub fn assert_none_128(val: Option<u128>)`

`pub fn assert_none_256(val: Option<u256>)`


## lib::binary

`pub fn not(bit: bool) -> bool`

`pub fn or(a: bool, b: bool) -> bool`

`pub fn and(a: bool, b: bool) -> bool`

`pub fn xor(a: bool, b: bool) -> bool`


## lib::op_return

`pub fn is_output_op_return(output_index: u32) -> bool`

`pub fn assert_output_is_op_return(output_index: u32)`


## lib::secp256k1::operations

`pub fn ge_to_point(p: Ge) -> Point`

`pub fn point_to_gej(p: Point) -> Gej`

`pub fn safe_gej_normalize(p: Gej) -> Ge`

`pub fn fe_sub(a: Fe, b: Fe) -> Fe`

`pub fn scalar_sub(a: Scalar, b: Scalar) -> Scalar`

`pub fn gej_sub(p: Gej, q: Gej) -> Gej`

`pub fn fe_eq(a: Fe, b: Fe) -> bool`

`pub fn scalar_eq(a: Scalar, b: Scalar) -> bool`

`pub fn ge_eq(a: Ge, b: Ge) -> bool`

`pub fn point_point_eq(a: Point, b: Point) -> bool`

`pub fn gej_point_eq(a: Gej, p: Point) -> bool`

`pub fn assert_fe_eq(a: Fe, b: Fe)`

`pub fn assert_scalar_eq(a: Scalar, b: Scalar)`

`pub fn assert_ge_eq(a: Ge, b: Ge)`

`pub fn assert_point_eq(a: Point, b: Point)`

`pub fn assert_gej_point_eq(a: Gej, p: Point)`

`pub fn assert_gej_eq(a: Gej, b: Gej)`

`pub fn assert_gej_ge_eq(a: Gej, b: Ge)`


## lib::u1::convert

`pub fn u1_to_u8(a: u1) -> u8`

`pub fn u1_to_u16(a: u1) -> u16`

`pub fn u1_to_u32(a: u1) -> u32`

`pub fn u1_to_u64(a: u1) -> u64`

`pub fn u1_to_u128(a: u1) -> u128`

`pub fn u1_to_u256(a: u1) -> u256`

`pub fn u1_to_bool(a: u1) -> bool`


## lib::u128::bit

`pub fn and_128(a: u128, b: u128) -> u128`

`pub fn or_128(a: u128, b: u128) -> u128`

`pub fn eq_128(a: u128, b: u128) -> bool`

`pub fn left_shift_128(shift: u8, a: u128) -> u128`

`pub fn right_shift_128(shift: u8, a: u128) -> u128`


## lib::u128::comparison

`pub fn is_zero_128(a: u128) -> bool`

`pub fn lt_128(a: u128, b: u128) -> bool`

`pub fn le_128(a: u128, b: u128) -> bool`

`pub fn gt_128(a: u128, b: u128) -> bool`

`pub fn ge_128(a: u128, b: u128) -> bool`


## lib::u128::convert

`pub fn u128_to_u256(a: u128) -> u256`

`pub fn split_u128_into_u8( a: u128 ) -> (u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8)`

`pub fn split_u128_into_u16(a: u128) -> (u16, u16, u16, u16, u16, u16, u16, u16)`

`pub fn split_u128_into_u32(a: u128) -> (u32, u32, u32, u32)`

`pub fn split_u128_into_u64(a: u128) -> (u64, u64)`

`pub fn safe_u128_to_u1(a: u128) -> u1`

`pub fn safe_u128_to_u8(a: u128) -> u8`

`pub fn safe_u128_to_u16(a: u128) -> u16`

`pub fn safe_u128_to_u32(a: u128) -> u32`

`pub fn safe_u128_to_u64(a: u128) -> u64`


## lib::u128::math

`pub fn add_128(a: u128, b: u128) -> (bool, u128)`

`pub fn add_128_64(a: u128, b: u64) -> (bool, u128)`

`pub fn full_add_128(carry_in: bool, a: u128, b: u128) -> (bool, u128)`

`pub fn checked_add_128(a: u128, b: u128) -> Option<u128>`

`pub fn safe_add_128(a: u128, b: u128) -> u128`

`pub fn sub_128(a: u128, b: u128) -> (bool, u128)`

`pub fn full_sub_128(borrow_in: bool, a: u128, b: u128) -> (bool, u128)`

`pub fn checked_sub_128(a: u128, b: u128) -> Option<u128>`

`pub fn safe_sub_128(a: u128, b: u128) -> u128`

`pub fn mul_128(a: u128, b: u128) -> u256`

`pub fn mul_128_64(a: u128, b: u64) -> u256`

`pub fn checked_mul_128(a: u128, b: u128) -> Option<u128>`

`pub fn safe_mul_128(a: u128, b: u128) -> u128`

`pub fn calculate_normalizer_base_64(b: u128, is_b_u128: bool) -> u64`

`pub fn estimate_quotient_digit_base_64(u2: u64, u1: u64, u0: u64, v1: u64, v0: u64) -> u64`

`pub fn div_mod_128_64(a: u128, b: u64) -> (u128, u64)`

`pub fn div_mod_128(a: u128, b: u128) -> (u128, u128)`

`pub fn div_128(a: u128, b: u128) -> u128`

`pub fn checked_div_128(a: u128, b: u128) -> Option<u128>`

`pub fn safe_div_128(a: u128, b: u128) -> u128`


## lib::u16::convert

`pub fn u16_to_u32(a: u16) -> u32`

`pub fn u16_to_u64(a: u16) -> u64`

`pub fn u16_to_u128(a: u16) -> u128`

`pub fn u16_to_u256(a: u16) -> u256`

`pub fn split_u16_into_u8(a: u16) -> (u8, u8)`

`pub fn safe_u16_to_u1(a: u16) -> u1`

`pub fn safe_u16_to_u8(a: u16) -> u8`


## lib::u16::math

`pub fn checked_add_16(a: u16, b: u16) -> Option<u16>`

`pub fn safe_add_16(a: u16, b: u16) -> u16`

`pub fn checked_sub_16(a: u16, b: u16) -> Option<u16>`

`pub fn safe_sub_16(a: u16, b: u16) -> u16`

`pub fn checked_mul_16(a: u16, b: u16) -> Option<u16>`

`pub fn safe_mul_16(a: u16, b: u16) -> u16`

`pub fn checked_div_16(a: u16, b: u16) -> Option<u16>`

`pub fn safe_div_16(a: u16, b: u16) -> u16`

`pub fn gt_16(a: u16, b: u16) -> bool`

`pub fn ge_16(a: u16, b: u16) -> bool`


## lib::u256::bit

`pub fn and_256(a: u256, b: u256) -> u256`

`pub fn or_256(a: u256, b: u256) -> u256`

`pub fn left_shift_256(shift: u8, a: u256) -> u256`

`pub fn right_shift_256(shift: u8, a: u256) -> u256`


## lib::u256::comparison

`pub fn is_zero_256(a: u256) -> bool`

`pub fn lt_256(a: u256, b: u256) -> bool`

`pub fn le_256(a: u256, b: u256) -> bool`

`pub fn gt_256(a: u256, b: u256) -> bool`

`pub fn ge_256(a: u256, b: u256) -> bool`


## lib::u256::convert

`pub fn split_u256_into_u8( a: u256 ) -> ( u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8 )`

`pub fn split_u256_into_u16( a: u256 ) -> (u16, u16, u16, u16, u16, u16, u16, u16, u16, u16, u16, u16, u16, u16, u16, u16)`

`pub fn split_u256_into_u32(a: u256) -> (u32, u32, u32, u32, u32, u32, u32, u32)`

`pub fn split_u256_into_u64(a: u256) -> (u64, u64, u64, u64)`

`pub fn split_u256_into_u128(a: u256) -> (u128, u128)`

`pub fn safe_u256_to_u1(a: u256) -> u1`

`pub fn safe_u256_to_u8(a: u256) -> u8`

`pub fn safe_u256_to_u16(a: u256) -> u16`

`pub fn safe_u256_to_u32(a: u256) -> u32`

`pub fn safe_u256_to_u64(a: u256) -> u64`

`pub fn safe_u256_to_u128(a: u256) -> u128`


## lib::u256::math

`pub fn add_256(a: u256, b: u256) -> (bool, u256)`

`pub fn add_256_128(a: u256, b: u128) -> (bool, u256)`

`pub fn checked_add_256(a: u256, b: u256) -> Option<u256>`

`pub fn safe_add_256(a: u256, b: u256) -> u256`

`pub fn sub_256(a: u256, b: u256) -> (bool, u256)`

`pub fn checked_sub_256(a: u256, b: u256) -> Option<u256>`

`pub fn safe_sub_256(a: u256, b: u256) -> u256`

`pub fn mul_256(a: u256, b: u256) -> (u256, u256)`

`pub fn mul_256_64(a: u256, b: u64) -> (u64, u256)`

`pub fn mul_256_128(a: u256, b: u128) -> (u128, u256)`

`pub fn checked_mul_256(a: u256, b: u256) -> Option<u256>`

`pub fn safe_mul_256(a: u256, b: u256) -> u256`

`pub fn div_mod_256_64(dividend: u256, divisor: u64) -> (u256, u64)`

`pub fn div_mod_256_128(dividend: u256, divisor: u128) -> (u256, u128)`

`pub fn div_mod_256(a: u256, b: u256) -> (u256, u256)`

`pub fn div_256(a: u256, b: u256) -> u256`

`pub fn checked_div_256(a: u256, b: u256) -> Option<u256>`

`pub fn safe_div_256(a: u256, b: u256) -> u256`


## lib::u32::convert

`pub fn u32_to_u64(a: u32) -> u64`

`pub fn u32_to_u128(a: u32) -> u128`

`pub fn u32_to_u256(a: u32) -> u256`

`pub fn split_u32_into_u8(a: u32) -> (u8, u8, u8, u8)`

`pub fn split_u32_into_u16(a: u32) -> (u16, u16)`

`pub fn safe_u32_to_u1(a: u32) -> u1`

`pub fn safe_u32_to_u8(a: u32) -> u8`

`pub fn safe_u32_to_u16(a: u32) -> u16`


## lib::u32::math

`pub fn checked_add_32(a: u32, b: u32) -> Option<u32>`

`pub fn safe_add_32(a: u32, b: u32) -> u32`

`pub fn checked_sub_32(a: u32, b: u32) -> Option<u32>`

`pub fn safe_sub_32(a: u32, b: u32) -> u32`

`pub fn checked_mul_32(a: u32, b: u32) -> Option<u32>`

`pub fn safe_mul_32(a: u32, b: u32) -> u32`

`pub fn checked_div_32(a: u32, b: u32) -> Option<u32>`

`pub fn safe_div_32(a: u32, b: u32) -> u32`

`pub fn gt_32(a: u32, b: u32) -> bool`

`pub fn ge_32(a: u32, b: u32) -> bool`


## lib::u64::convert

`pub fn u64_to_u128(a: u64) -> u128`

`pub fn u64_to_u256(a: u64) -> u256`

`pub fn split_u64_into_u8(a: u64) -> (u8, u8, u8, u8, u8, u8, u8, u8)`

`pub fn split_u64_into_u16(a: u64) -> (u16, u16, u16, u16)`

`pub fn split_u64_into_u32(a: u64) -> (u32, u32)`

`pub fn safe_u64_to_u1(a: u64) -> u1`

`pub fn safe_u64_to_u8(a: u64) -> u8`

`pub fn safe_u64_to_u16(a: u64) -> u16`

`pub fn safe_u64_to_u32(a: u64) -> u32`


## lib::u64::math

`pub fn checked_add_64(a: u64, b: u64) -> Option<u64>`

`pub fn safe_add_64(a: u64, b: u64) -> u64`

`pub fn checked_sub_64(a: u64, b: u64) -> Option<u64>`

`pub fn safe_sub_64(a: u64, b: u64) -> u64`

`pub fn checked_mul_64(a: u64, b: u64) -> Option<u64>`

`pub fn safe_mul_64(a: u64, b: u64) -> u64`

`pub fn checked_div_64(a: u64, b: u64) -> Option<u64>`

`pub fn safe_div_64(a: u64, b: u64) -> u64`

`pub fn gt_64(a: u64, b: u64) -> bool`

`pub fn ge_64(a: u64, b: u64) -> bool`


## lib::u8::convert

`pub fn u8_to_u16(a: u8) -> u16`

`pub fn u8_to_u32(a: u8) -> u32`

`pub fn u8_to_u64(a: u8) -> u64`

`pub fn u8_to_u128(a: u8) -> u128`

`pub fn u8_to_u256(a: u8) -> u256`

`pub fn split_u8_into_u1(a: u8) -> (u1, u1, u1, u1, u1, u1, u1, u1)`

`pub fn safe_u8_to_u1(a: u8) -> u1`


## lib::u8::math

`pub fn checked_add_8(a: u8, b: u8) -> Option<u8>`

`pub fn safe_add_8(a: u8, b: u8) -> u8`

`pub fn checked_sub_8(a: u8, b: u8) -> Option<u8>`

`pub fn safe_sub_8(a: u8, b: u8) -> u8`

`pub fn checked_mul_8(a: u8, b: u8) -> Option<u8>`

`pub fn safe_mul_8(a: u8, b: u8) -> u8`

`pub fn checked_div_8(a: u8, b: u8) -> Option<u8>`

`pub fn safe_div_8(a: u8, b: u8) -> u8`

`pub fn gt_8(a: u8, b: u8) -> bool`

`pub fn ge_8(a: u8, b: u8) -> bool`

