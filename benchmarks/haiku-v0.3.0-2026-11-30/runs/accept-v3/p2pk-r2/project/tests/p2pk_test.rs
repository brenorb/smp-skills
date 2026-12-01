use simplex::transaction::{FinalTransaction, PartialInput, ProgramInput, ProgramSignature};
use simplex_p2pk::artifacts::p2pk::P2pkProgram;
use simplex_p2pk::artifacts::p2pk::derived_p2pk::{P2pkArguments, P2pkWitness};

/// Funds the program locked to `public_key`, then tries to spend it as the default signer.
fn fund_and_spend(context: &simplex::TestContext, public_key: [u8; 32]) -> anyhow::Result<()> {
    let signer = context.get_default_signer();
    let provider = context.get_default_provider();
    let program = P2pkProgram::new(P2pkArguments { public_key });
    let script = program.get_script_pubkey(context.get_network());

    // Fund: pay the program's address and wait for confirmation.
    signer.send(script.clone(), 10_000)?.wait()?;
    let utxos = provider.fetch_scripthash_utxos(&script)?;
    assert_eq!(utxos.len(), 1);

    // Spend: the signer fills witness::SIGNATURE. The remaining value returns to the signer.
    let mut tx = FinalTransaction::new();
    tx.add_program_input(
        PartialInput::new(utxos[0].clone()),
        ProgramInput::new(Box::new(program.as_ref().clone()), P2pkWitness::default()),
        Some(ProgramSignature::new("SIGNATURE")),
    );
    signer.broadcast(&tx)?.wait()?;
    assert!(provider.fetch_scripthash_utxos(&script)?.is_empty());
    Ok(())
}

#[simplex::test]
fn owner_spends(context: simplex::TestContext) -> anyhow::Result<()> {
    let owner = context.get_default_signer().get_schnorr_public_key().serialize();
    fund_and_spend(&context, owner)
}

#[simplex::test]
fn other_key_cannot_spend(context: simplex::TestContext) -> anyhow::Result<()> {
    let other = context.random_signer().get_schnorr_public_key().serialize();
    let error = fund_and_spend(&context, other).expect_err("spend with the wrong key must fail");
    assert!(format!("{error:?}").contains("did not execute"), "unexpected failure: {error:?}");
    Ok(())
}
