//! Compile-level checks for the will-like vault (`simf/contract.simf`).
//! Offline execution/acceptance tests are NOT included here: see the report and
//! `pending/` for the prepared cases that could not be run against this SDK.

use simplex::program::Program;
use simplex::simplicityhl::Arguments;

const SOURCE: &str = include_str!("../simf/contract.simf");

#[test]
fn source_is_accepted_by_sdk_compiler() {
    let program = Program::new(SOURCE, Arguments::default());
    let cmr = program.get_cmr();
    assert_eq!(cmr.len(), 32);
}

#[test]
fn source_exposes_witness_types() {
    let program = Program::new(SOURCE, Arguments::default());
    let _witness_types = program.get_witness_types();
}

#[test]
fn generated_binding_matches_source() {
    use simplex_contract::artifacts::contract::ContractProgram;
    let program = ContractProgram::new(Arguments::default());
    // The binding embeds the flattened program; check its key constructs survived.
    let flat = ContractProgram::SOURCE;
    assert!(flat.contains("param::KEY_A"));
    assert!(flat.contains("witness::SPEND"));
    assert!(flat.contains("jet::output_is_fee(1)"));
    assert!(flat.contains("jet::sig_all_hash()"));
    let _ = program.get_cmr();
}
