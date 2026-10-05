# Simplex discovery diagnostics

The tested Simplex revision is `5472e9149d60f4b618e827c061c395aa7215c137`. In [`SourceResolver::contains_main`](https://github.com/BlockstreamResearch/smplx/blob/5472e9149d60f4b618e827c061c395aa7215c137/crates/build/src/resolver.rs#L136), a failed `parse::Program::parse_from_str` returns `false`. The discovery loop includes a file only when this predicate returns true, so a malformed entrypoint is skipped and its parser diagnostic is lost. Generation can subsequently succeed with no source entry for that file.

This is an error-handling bug in discovery. It does **not** mean Simplex never produces compiler diagnostics: files that survive discovery can fail later compilation with an error. The important distinction is whether the requested entrypoint reached compilation at all. A successful build exit is insufficient evidence; check intended source metadata.

The Simplex skill's CLI-only workflow includes a normal Rust test calling the compiler on the exact entrypoint. Running that test through `simplex test --no-simplex` exposes the parser diagnostic without giving the model simc/HAL access. The simc/HAL workflow instead explicitly supplies its target source to `simc`.

The offline Simplex initializer patch changes only dependency-version discovery. It leaves this bug and the compiler unchanged. Neither condition was given a fixed Simplex source-discovery implementation.
