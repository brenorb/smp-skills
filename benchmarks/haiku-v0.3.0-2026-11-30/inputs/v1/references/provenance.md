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

Rechecked on 2026-11-30 against Simplex 0.3.0 / SimplicityHL 0.9.0: https://github.com/BlockstreamResearch/smplx/releases/tag/v0.3.0 at `64f5fe738ae5b61de667d2ed8fb946c4812789fc`, built from source. Build behavior, jet names, the fixture and the diagnostics were run on that build.

The docs' examples and README contain older conventions. The CLI source defines `Simplex.toml`; relative-lock guidance is taken from the timelock page's current-input workaround, rather than older examples using deprecated jets. The actual executable and independent execution tests are the final checks of version-specific behavior.
