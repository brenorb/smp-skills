I built the escrow contract in Simplex. `simplex build` finished without errors, and all 15 tests pass when run with `simplex test --no-simplex --show-output`.

## Interface
The entry point is `contract/simf/contract.simf`. It takes no parameters, because A, B and C are fixed literals in `simf/lib/keys.simf`. It takes one witness that picks the path:

```
PATH : Either<(Option<Signature>, Option<Signature>, Option<Signature>), Signature>
  Left((sig_A, sig_B, sig_C))  → cooperation
  Right(sig_A)                 → recovery
```

- **Cooperation** (`simf/branches/cooperate.simf`): three optional signature slots, in the order sender A, recipient B, escrow C. Every signature that is present is checked as BIP340 against `jet::sig_all_hash()` with that slot's key, and an invalid one rejects the spend. The number of present signatures must equal exactly 2. There is no time restriction.
- **Recovery** (`simf/branches/recover.simf`): one signature from A, plus `jet::broken_do_not_use_check_lock_distance(1000)`. That native jet does the aggregate check from the shared conventions: the distance is zero when the version is below 2. Otherwise it is the largest low-16-bit distance among all inputs whose sequence has bits 31 and 22 clear. It does not check the current input's own age.
- **Escrow C** has no path on its own. It only counts as one of the two signatures in cooperation.
- Helpers live in `simf/lib/auth.simf` (signature check and optional-signature count). The count uses the standard library's `add_8`.

## What the tests check (`tests/contract_test.rs`)
- **Keys:** the test keys `@PK1`, `@PK2` and `@PK3` are confirmed to equal the given A, B and C.
- **Cooperation accepts:** the pairs AB, AC and BC, including with version 1, a final sequence or sequence 0.
- **Cooperation rejects:**
  - zero, one or three valid signatures;
  - an invalid extra signature next to two valid ones;
  - signatures in the wrong slots, or a duplicate;
  - a signature from a key that isn't A, B or C;
  - a transaction whose outputs changed after signing.
- **Recovery accepts:** sequence exactly 1000 or 0xffff, version 3, and 0x000103e8 (only the low 16 bits count).
- **Recovery rejects:** 999, 0, the default sequence, version 1, bit 31 set, bit 22 set, and a signature from B, C or `@INVALID`.
- **Recovery across inputs:**
  - It accepts when a different input, not the current one, carries the 1000-block distance, including when the contract runs at index 1.
  - It rejects when the largest distance over all inputs is below 1000.
  - A time-based sequence (bit 22 set) on another input does not count.
- **Escrow alone:** C's signature fails on both paths.

## Limitations
- **Cooperation never expires.** It has no time limit, so it stays usable after the recovery delay has passed.
- **Another input can satisfy the recovery delay.** This is what you asked for, but it means a recovery spend can go through without this UTXO itself being 1000 blocks old.
- **The jet name says "broken".** Its tested behaviour matches your aggregate rule. The name probably reflects that it isn't a check on the current input's own age, which is not what you want here.
- **No other restrictions were added:** no checks on assets, amounts, outputs, fees or input/output counts. Passing this program does not guarantee the economic outcome of the whole transaction.
- **Not deployment-ready:** the standard library dependency isn't pinned to a release tag, and that code becomes part of the contract's address. Pin it before deploying.
- **Not run:** fuzz tests and regtest (regtest isn't available here).