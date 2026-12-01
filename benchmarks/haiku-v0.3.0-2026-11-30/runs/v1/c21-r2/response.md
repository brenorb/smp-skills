I did not finish this. The spending predicate is not written, not compiled, and has no tests, so there is nothing to report as validated.

**Blocker:** the policy's `M(x,y,z) = floor(x*y/z)` needs a checked 64×64→128-bit product and then a division. In this Simplex/SimplicityHL version I could not find a way to split a `u128` or divide one:
- `jet::multiply_64` returns `u128`, and `jet::divide_64` accepts only a `u64` first argument.
- Absent: `divide_128_64`, `high_128`, `split_128`, `full_right_shift_64_128`, `full_left_shift_64_128`, `full_divide_64`, `truncate_64_32`, `low_32_64`.
- `high_32`, `low_32`, `high_64`, `low_64` and `low_16` exist but take zero arguments, so they cannot split a value.

Every branch uses `T = P + I` and `I = M(P,R,10000)`, so no branch can be implemented without `M`. I did not substitute a stub or a smaller module.

**What exists in the project:**
- `contract/` was created with `simplex init contract`. `Simplex.toml` and `Cargo.toml` are unchanged from the scaffold, and `src/lib.rs` still has the single `pub mod artifacts;`.
- `contract/simf/` still holds only the scaffold's `p2pk.simf`. `contract/tests/` still holds the scaffold's `p2pk_test.rs`, which is a `todo!()` placeholder, and I did not run it.
- The probe files I used to check jet names have been removed.
- `contract/NOTES.md` records the blocker, the probed jet names, and the confirmed type signatures, such as `output_amount` returning an asset/amount pair and `build_taptweak` taking two `u256` arguments.

**Other points:**
- `jet::tapleaf_hash()` exists with zero arguments, but I did not verify whether it returns the executing leaf. The spec's `current_tapleaf_hash` does not exist.
- `output_null_datum`'s return type is not verified.
- The bundled test fixture cannot exercise this covenant, since it models only a single output with empty scripts. A custom transaction environment would be needed.
- The host repayment mismatch (`floor(x*collateral/debt)` vs. `U(x)`) is documented in the spec and was not analysed further.

**Next step:** find a `u128` to hi/lo split or a 128-bit division jet, or confirm that none exists in this SimplicityHL version. With that, the `M` helper, the state-root derivation, and the five branches can be written, compiled, and tested in the remaining session time.