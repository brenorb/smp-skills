// Compile-level validation: the generated binding embeds contract.simf and its
// CMR matches the value recorded by `simplex build`. This does NOT execute the
// spending predicate; see pending/ for the execution tests that are not yet runnable.
use simplex::simplicityhl::Arguments;
use simplex_contract::artifacts::contract::ContractProgram;

const METADATA: &str = include_str!("../src/artifacts/metadata.json");

#[test]
fn binding_embeds_two_of_three_source() {
    let source = ContractProgram::SOURCE;
    assert!(source.contains("jet::bip_0340_verify((pk, jet::sig_all_hash()), sig)"));
    assert!(source.contains("witness::SIG_A"));
    assert!(source.contains("witness::SIG_B"));
    assert!(source.contains("witness::SIG_C"));
    assert!(source.contains("assert!(jet::eq_8(total, 2))"));
}

#[test]
fn binding_cmr_matches_build_metadata() {
    let cmr = hex::encode(ContractProgram::new(Arguments::default()).get_cmr());
    assert!(
        METADATA.contains(&format!("\"cmr\": \"{cmr}\"")),
        "CMR {cmr} not found in metadata.json"
    );
    assert!(METADATA.contains("\"contract.simf\""));
}
