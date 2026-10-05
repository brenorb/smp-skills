# Sources and verification

- Simplicity documentation: https://docs.simplicity-lang.org/documentation/toolchain/ and language/timelock references. Documentation was checked on 2026-10-05.
- SimplicityHL 0.7.2: https://github.com/BlockstreamResearch/SimplicityHL; MIT or Apache-2.0. Compiler installed locally from the locked crate release. Same high-level compiler version as the Simplex benchmark.
- HAL: https://github.com/BlockstreamResearch/hal-simplicity, revision `9ceb903dd079c081598652faec4ca04cca98dac2`, version 0.2.0, CC0-1.0. Built with its lockfile; it uses simplicity-lang 0.7.0, whereas SimplicityHL 0.7.2 uses simplicity-lang 0.8.0. Bytecode/signature/execution interoperability was verified with a generic P2PK transaction before benchmarking. This does not claim all jet/version combinations are equivalent.
- Syntax/timelock reference text is shared with this repository's local Simplex skill. Both use the same language version; no Simplex-specific project or Rust test workflow is needed here.

The generic CLI recipe was exercised end to end: native simc compilation, HAL program inspection, PSET construction, UTXO/CMR attachment, real signature generation, witness compilation, and HAL BitMachine execution. Skill source contains no C05 implementation, earlier agent attempt, or hidden grader vectors.
