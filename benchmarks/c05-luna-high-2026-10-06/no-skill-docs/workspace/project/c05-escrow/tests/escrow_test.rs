use simplex_c05_escrow::artifacts::escrow::{derived_escrow::EscrowArguments, EscrowProgram};

// Check that the generated program exposes the intended arguments and witnesses.
#[simplex::test]
fn escrow_contract_abi_is_well_formed(_context: simplex::TestContext) {
    let args = EscrowArguments {
        sender_key: [0; 32],
        recipient_key: [0; 32],
        escrow_key: [0; 32],
        relative_delay: 1000,
    };
    let program = EscrowProgram::new(&args);

    let witness_types = program.as_ref().get_witness_types().unwrap();
    let witness_schema = format!("{witness_types:?}");
    for witness_field in ["COOPERATIVE_SIGNATURES", "REFUND_SIGNATURE"] {
        assert!(
            witness_schema.contains(witness_field),
            "missing witness field {witness_field}"
        );
    }

    let args_types = program.as_ref().get_argument_types().unwrap();
    let args_schema = format!("{args_types:?}");
    for parameter in ["SENDER_KEY", "RECIPIENT_KEY", "ESCROW_KEY", "RELATIVE_DELAY"] {
        assert!(args_schema.contains(parameter), "missing parameter {parameter}");
    }

    let changed_delay = EscrowProgram::new(&EscrowArguments {
        relative_delay: 1001,
        ..args
    });
    assert_ne!(program.get_cmr(), changed_delay.get_cmr());
}
