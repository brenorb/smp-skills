# Sources

Docs read on 2026-10-01, Simplex sources on 2026-11-30; these URLs record provenance, not a requirement to browse during an offline task.

- https://docs.simplicity-lang.org/ and https://docs.simplicity-lang.org/llms-full.txt
- https://docs.simplicity-lang.org/simplicityhl-reference/match_expression/
- https://docs.simplicity-lang.org/simplicityhl-reference/builtin/
- https://docs.simplicity-lang.org/documentation/timelocks/
- https://docs.simplicity-lang.org/documentation/simplex/
- https://docs.simplicity-lang.org/documentation/witness-format/
- https://github.com/BlockstreamResearch/smplx at `64f5fe738ae5b61de667d2ed8fb946c4812789fc` (tag `v0.3.0`)
- Simplex release https://github.com/BlockstreamResearch/smplx/releases/tag/v0.3.0
- SimplicityHL 0.9.0, the compiler library in that release: https://crates.io/crates/simplicityhl/0.9.0

Build behavior, jet names and signatures, the fixture, the diagnostics and the regtest sample were run on 2026-11-30 with Simplex 0.3.0 built from that commit and `smplx-std` 0.3.0.

The docs' examples and README contain older conventions. The CLI source defines `Simplex.toml`; relative-lock guidance is taken from the timelock page's current-input workaround, rather than older examples using deprecated jets. The actual executable and independent execution tests are the final checks of version-specific behavior.
