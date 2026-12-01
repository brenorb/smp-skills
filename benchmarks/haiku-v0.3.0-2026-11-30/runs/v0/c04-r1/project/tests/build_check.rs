// Compile-level check only: the generated binding for the transfer contract is present
// and embeds the requested source. This is NOT an acceptance/rejection execution test:
// execution tests are not yet runnable with the installed SDK (see report).
use simplex_contract::artifacts::contract::ContractProgram;

#[test]
fn generated_binding_embeds_transfer_contract() {
    let source = ContractProgram::SOURCE;
    assert!(source.contains("fn main()"), "generated source lacks main");
    assert!(source.contains("witness::SENDER_SIG"), "generated source lacks sender witness");
    assert!(source.contains("witness::RECIPIENT_SIG"), "generated source lacks recipient witness");
    assert!(source.contains("jet::check_lock_height(1000)"), "recovery lock missing");
}
