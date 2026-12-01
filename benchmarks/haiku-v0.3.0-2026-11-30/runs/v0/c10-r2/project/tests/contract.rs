use simplex::program::Program;
use simplex::simplicityhl::Arguments;

const SOURCE: &str = include_str!("../simf/contract.simf");

// CMR recorded by `simplex build` in src/artifacts/metadata.json for contract.simf.
const BUILD_CMR: &str = "56f80aac9f6af7b0d7dd62ef403a74a3aa12190cb326b8793c638036b991bdea";

#[test]
fn sdk_compiles_contract_to_build_cmr() {
    let program = Program::new(SOURCE, Arguments::default());
    assert_eq!(hex::encode(program.get_cmr()), BUILD_CMR);
}
