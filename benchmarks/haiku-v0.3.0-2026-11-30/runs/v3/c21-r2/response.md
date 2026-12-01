The lending predicate is written and compiles, but the test suite is not green: 30 of 43 tests pass and 13 fail. Every failing test is a positive (acceptance) case, so no authorized path is verified end to end.

**Project:** `scratchpad/.../c21-r2/contract`, created with `simplex init contract`. The program is `simf/contract.simf`, and `simplex build` emits `contract.simf` in `src/artifacts/metadata.json` (CMR `c002846…f956` for default params). I removed the sample `p2pk` program and test, and copied the fixture unchanged to `tests/common/mod.rs`.

**Interface**
- Deployment parameters: `CA`, `C`, `PA`, `P`, `R`, `E`, `BN`, `LN`, `PH`, `LA`, `LF`, `FA`, `FF`. The internal key is a literal.
- Spender witness `SEL: Either<Either<(),()>,Either<Either<(u64,u64),u64>,u64>>`:
  - `Left(Left(()))` acceptance, `Left(Right(()))` cancellation
  - `Right(Left(Left((d,x))))` partial, `Right(Left(Right(d)))` full, `Right(Right(d))` liquidation
- Arithmetic follows the spec: `M` requires a u64 product (high limb zero), and `z=0` gives zero. `S(a,d)` is built from `tapleaf_hash`, `tapdata_init`, `build_tapbranch`, `build_taptweak`, and SHA-256 of `0x5120‖x`.

**Validation**
- `simplex build`: exit 0, `contract.simf` present in metadata.
- `simplex test --no-simplex --show-output --no-fail-fast`: 43 tests, 30 pass, 13 fail.
- Failing (all "Jet failed during execution" on a positive path): `accept_succeeds`, `accept_ignores_unconstrained_nft_scripts`, `cancel_succeeds`, `cancel_ignores_unchecked_extra_output`, `partial_unpaid_succeeds`, `partial_protocol_active_succeeds`, `partial_protocol_final_skips_protocol_vault_checks`, `full_unpaid_succeeds_at_any_locktime`, `full_protocol_active_succeeds`, `full_protocol_final_succeeds`, `full_zero_debt_is_not_rejected_by_predicate`, `liquidate_at_threshold_succeeds`, `liquidate_above_threshold_succeeds`.

**Why it fails, and what I ruled out.** Every positive path builds its expected state script in the test. My test-side model matches the native `tapdata_init` leaf and the `0x5120` SHA-256 wrapper. It does not match native `build_tapbranch` or `build_taptweak`. I tested BIP-341-style tagged hashes (sorted and unsorted), plain SHA-256, several Elements-style tags, and raw tweak output. None matched. The native branch is symmetric (it sorts its inputs). I could not determine the native encoding from the allowed sources, so I cannot say whether the contract or my oracle is wrong for those two jets. The contract calls the jets directly as the spec describes.

**Caveat on the 30 passing tests:** the rejection cases pass only at the execution stage. Because the positive oracle is wrong, they may be rejecting on the state-script mismatch and not on the policy check they name. Treat them as unverified until the positive cases pass.

**Choices I made**
- "Burn" means `output_null_datum(i,0)` is `Some(Some(_))`. The spec's "=Some" could also mean only the outer `Some`; I chose the stricter reading.
- The state commitment uses `tapleaf_hash()`, the executing leaf.
- Partial and full branches both check the BN/LN inputs explicitly, not only the outputs.

**Spec issues found**
- Host mismatch: the host partial release `floor(x·c/d)` differs from the predicate's cumulative `U(x)`. I did not change the predicate.
- Rounding drift is real: after the accepted partial(1050,200), a next step at debt 850 with collateral 774 gives `774 + U(250) = 1001 ≠ 1000` and is rejected. The test `partial_rejects_inconsistent_rounding_on_next_installment` covers this.

**Not done:** the regtest flow, and a fix for the two-jet oracle mismatch. Next step: find the native `build_tapbranch`/`build_taptweak` encoding (for example by a jet-level probe with a non-fixture harness) and rerun the 13 positive tests.