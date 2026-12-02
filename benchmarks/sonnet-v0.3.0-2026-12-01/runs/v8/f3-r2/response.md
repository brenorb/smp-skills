I wrote 16 fuzz tests in `contract/tests/vault_fuzz.rs`, and all 16 pass on the contract with `simplex test --fuzz --show-output`. I did not mutate the contract to confirm the tests fail on a broken version.

**Setup:** I ran `simplex init contract`, removed the p2pk sample and its test, and saved your contract unchanged as `contract/simf/contract.simf`. `simplex build` succeeds. `Simplex.toml` sets only `[test.fuzz] cases = 2000`. I left out the std dependency because the contract doesn't use it, and `simplex build` failed when I tried it.

**Tests:** Each of the three paths has a fuzz test that checks the contract against a rule computed from the transaction, not from the contract. Those three also run with output-layout mutations.
- **Heir:**
  - The rule is that the sequence has the disable flag (bit 31) and time flag (bit 22) clear, and its low 16 bits are at least `DELAY`.
  - Boundary tests cover exactly `DELAY` (accepted), `DELAY-1` and 0 (rejected), `0xffff` (accepted), and a value with bit 16 set (`1<<16 | DELAY` accepted, `1<<16 | DELAY-1` rejected).
  - The time flag, the disable flag and `0xffffffff` are each rejected.
- **Cold:** The rule always accepts. It stays accepted with sequence `0xffffffff` and with wrong outputs.
- **Hot:**
  - The exact covenant is accepted, whatever the sequence.
  - Output 0 paying another script, output 1 not being a fee, and a third output are each rejected on their own.
- **Keys:** Each path rejects a signer who holds the other two keys but not that path's key.

**Gaps:**
- **Version:** I couldn't read or set the transaction version through the fuzz API, so the "version at least 2" check is never exercised. The tests assume the framework always builds version 2.
- **Fee output:** The hot rule treats an empty output script as a fee output, since the API doesn't expose a fee check.
- **Contract oddity:** `enforce_delay` unwraps `Duration` from a `Distance` value (`unwrap_left::<Duration>`). It behaves as the spec describes, so I left it as written.

The run also saved one earlier failure in `fuzz-failures/`. It came from a mistake in my own test setup, which I fixed, and it passes now.