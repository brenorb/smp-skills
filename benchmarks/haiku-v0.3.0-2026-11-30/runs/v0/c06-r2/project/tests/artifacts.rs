// Artifact consistency checks for the generated binding (compiled and executed by `simplex test`).
// These do NOT execute the spending predicate; see tests/contract_execution.rs.draft.
use simplex::simplicityhl::Arguments;
use simplex_contract::artifacts::contract::ContractProgram;

const SOURCE: &str = include_str!("../simf/contract.simf");
const METADATA: &str = include_str!("../src/artifacts/metadata.json");

#[test]
fn metadata_covers_contract_source() {
    assert!(METADATA.contains("\"contract.simf\""), "contract.simf missing from metadata");
    assert!(METADATA.contains("\"cmr\""), "cmr missing from metadata");
}

#[test]
fn binding_source_has_requested_structure() {
    let source = ContractProgram::SOURCE;
    assert!(source.contains("param::RECIPIENT"));
    assert!(source.contains("param::SENDER"));
    assert!(source.contains("param::HASH"));
    assert!(source.contains("witness::PATH"));
    assert!(source.contains("jet::check_lock_height"));
    assert!(source.contains("jet::sha_256_ctx_8_finalize"));
    assert!(SOURCE.contains("jet::check_lock_height(minimum)"));
}

#[test]
fn instantiation_without_deployment_parameters_is_rejected() {
    // The deployment parameters RECIPIENT, SENDER and HASH have no defaults; compiling without them must fail.
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        ContractProgram::new(Arguments::default()).get_cmr()
    }));
    let payload = result.expect_err("instantiation without parameters unexpectedly succeeded");
    let message = payload
        .downcast_ref::<String>()
        .cloned()
        .or_else(|| payload.downcast_ref::<&str>().map(|s| s.to_string()))
        .unwrap_or_default();
    assert!(message.contains("missing an argument"), "unexpected message: {message}");
}
