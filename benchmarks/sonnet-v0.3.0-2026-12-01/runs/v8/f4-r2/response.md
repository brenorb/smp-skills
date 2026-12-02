The fuzz tests are written, and all 26 pass on the unchanged contract (`simplex test --fuzz --show-output`, about 23 s).

I scaffolded the project with `simplex init contract` and removed `simf/p2pk.simf` and `tests/p2pk_test.rs`. `simf/contract.simf` holds the contract as you gave it, and `simplex build` succeeds. The tests are in `contract/tests/swap_fuzz.rs`.

Each test builds a spend with an offer input, taker funds and balancing outputs. Fixed tests set `take` and `change` through the witness. They are checked against a specification function, `rule()`, written from your spec alone, not from the contract.

- **Rule-checked runs:** four tests check partial fill, full fill with and without change, and a large price. They use `Mutations::default().layout()`, which varies amounts and assets and adds or swaps inputs and outputs. They are `partial_fill_follows_the_rule`, `full_fill_with_change_follows_the_rule`, `full_fill_without_change_follows_the_rule` and `big_price_follows_the_rule`.
- **Accepted boundaries (11 tests):**
  - taking everything, with and without change
  - taking 0, 1 and all but 1
  - a product of exactly `u64::MAX`
  - the largest product below 2^64
  - price 0
  - `u64::MAX` amounts, with and without change
- **Rejections (11 tests):** each requirement is broken on its own, with one test per requirement:
  - offer not at input 0 (an identical plain input sits at index 0)
  - wrong offer, quote or change asset
  - quote amount off by one, or zero
  - quote or maker script wrong
  - product overflow, where the wrapped product is paid so only the high-word check can reject
  - change amount wrong
  - change underflow, where the wrapped difference is carried
  - a partial take without change

I broke the contract once on purpose: output 1's script check now compared against `param::MAKER`, and the suite failed with a liveness finding. I then restored the contract, rebuilt and confirmed all 26 pass again. I did not run other mutants, such as dropping the overflow check or the underflow check.

- **Change-script coverage:** the contract's script is bound with `locks_unchecked(1)`, so a wrong change script is not covered by its own explicit test. It is covered only by the mutant I ran and the redirect check inside the engine.
- **Balancing:** `Mutations` need a balanced transaction. The scenario balances each asset automatically, and the fixed tests use only timelock and sequence mutations because transfer mutations overflow at `u64::MAX`.
- **Seed:** the fuzz seed is random, since `Simplex.toml` is the generated default.
- **Not run:** the `--no-simplex` unit tests and regtest. I did not write the `tests/common` fixture or `Simplex.toml` dependencies, because the contract needs no standard library.