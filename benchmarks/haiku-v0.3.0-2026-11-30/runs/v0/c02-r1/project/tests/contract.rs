use simplex_contract::artifacts::contract::ContractProgram;

/// Instantiates the generated program from the spending source.
/// This is a compile/instantiation check only: no spend is executed, so the
/// signature, hash-gate, and rejection behavior are NOT exercised here.
#[test]
fn contract_instantiates_and_has_cmr() {
    let program = ContractProgram::new(simplex::simplicityhl::Arguments::default());
    let cmr = program.get_cmr();
    assert_ne!(cmr, [0u8; 32]);
}
