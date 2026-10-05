## Problem

`simplex build` silently drops a configured `.simf` entrypoint when parsing fails during source discovery. It then exits successfully without the parser diagnostic. With only the malformed file, `src/artifacts/metadata.json` contains `{"sources":{}}`; with a valid and malformed entrypoint together, metadata contains only the valid one and the build still exits zero.

This conflates “valid source with no main function” with “source could not be parsed.” A successful build exit therefore does not establish that all intended contracts were compiled.

## Environment

- Reproduced with an **unmodified** `Simplex 0.0.12` binary on macOS 27.0.0, Apple Silicon.
- Current upstream `master` checked on 2026-10-05: `5472e9149d60f4b618e827c061c395aa7215c137`. Its source-discovery code contains the error path described below.
- No initializer patch, custom test framework, Cargo compilation, regtest, dependency download, or network is needed for the reproduction. Create the following minimal project directly.

## Minimal reproduction

```sh
mkdir -p simplex-discovery-repro/simf simplex-discovery-repro/src/artifacts
cd simplex-discovery-repro

cat > Simplex.toml <<'EOF'
[build]
src_dir = "./simf"
simf_files = ["*.simf"]
out_dir = "./src/artifacts"
EOF

cat > simf/contract.simf <<'EOF'
fn main() {
    match false { false => (), true => panic!(), }
    let x: u8 = 1;
}
EOF

simplex --version
simplex build
printf 'exit=%s\n' "$?"
cat src/artifacts/metadata.json
```

The deliberately missing semicolon after the non-tail `match` makes the source invalid. The following `let` is unexpected; it must not be treated as an absent main function.

## Actual result

```text
Simplex 0.0.12
exit=0
{"sources":{}}
```

`simplex build` produces no stdout or stderr diagnostic. The metadata above is normalized JSON; whitespace in the generated file may differ.

An explicit compiler invocation, `simc simf/contract.simf --json` with SimplicityHL 0.7.2, exits 1 and identifies the source locations:

```text
Grammar error: Unclosed delimiter {
Expected 'mod', found 'let'
```

The missing version-directive warning from simc is unrelated to the parser failure; Simplex's minimal valid control below also has no directive and builds successfully.

## Expected result

Source-discovery parsing failures should propagate to the build command, which should exit nonzero and report the source filename and compiler/parser diagnostic. Valid library/module files without a main function can still be skipped deliberately. A parse error must not be discarded as “no main.”

## Additional verified cases

1. Replace the malformed source with `fn main() {}`: build exits 0 and metadata includes `contract.simf` with a CMR and source content.
2. Add the missing semicolon to the original source: build exits 0 and metadata includes `contract.simf`.
3. Keep the malformed file and add `simf/good.simf` containing `fn main() {}`: build exits 0 with no diagnostic and metadata includes **only** `good.simf`. An empty-source-count check alone would miss this partial-build case.

Each case was run in a fresh directory with the same minimal configuration. This is not stale metadata from an earlier build.

## Suspected cause

[`SourceResolver::contains_main`](https://github.com/BlockstreamResearch/smplx/blob/5472e9149d60f4b618e827c061c395aa7215c137/crates/build/src/resolver.rs#L133) returns `false` when `parse::Program::parse_from_str(source)` fails. The discovery loop includes the path only when `contains_main` returns true, so the parser error is lost before the generator's ordinary compilation/error reporting runs.

A possible fix is to return a fallible result from the main-discovery check and propagate the original parser error with the source path. This preserves the distinction between a successfully parsed non-entrypoint and a malformed source. Artifact generation should not be reported as a successful complete build when discovery has failed.

## Suggested regression coverage

- Only malformed entrypoint: nonzero exit and filename/parse diagnostic.
- Mixed valid and malformed entrypoints: nonzero exit, rather than silent partial artifacts.
- Repaired source: succeeds and includes the expected source metadata.
- Valid module/helper without main: preserves the intended library-discovery behavior.

This affected an agent coding workflow: the malformed target was repeatedly “built” successfully, leaving empty metadata instead of actionable diagnostics. It can also produce false-green CI results when callers rely on the build exit code. No claim is made that malformed source can be executed or deployed successfully.
