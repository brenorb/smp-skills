use either::Either;
use simplex::program::{ProgramTrait, WitnessTrait};
use simplex::provider::SimplicityNetwork;
use simplex::signer::SignerTrait;
use simplex::simplicityhl::elements::confidential::{Asset, Nonce, Value};
use simplex::simplicityhl::elements::pset::PartiallySignedTransaction;
use simplex::simplicityhl::elements::{
    AssetId, LockTime, OutPoint, Script, Sequence, Transaction, TxIn, TxInWitness, TxOut,
    TxOutWitness,
};
use simplex::transaction::partial_input::SigMessage;
use simplex_c05_escrow::artifacts::c05_escrow::C05EscrowProgram;
use simplex_c05_escrow::artifacts::c05_escrow::derived_c05_escrow::{
    C05EscrowArguments, C05EscrowWitness,
};
use std::str::FromStr;

fn build_pst(
    network: &SimplicityNetwork,
    program: &C05EscrowProgram,
    sequence: u32,
    asset: AssetId,
) -> PartiallySignedTransaction {
    let tx = Transaction {
        version: 2,
        lock_time: LockTime::ZERO,
        input: vec![TxIn {
            previous_output: OutPoint::null(),
            is_pegin: false,
            script_sig: Script::new(),
            sequence: Sequence::from_consensus(sequence),
            asset_issuance: Default::default(),
            witness: TxInWitness::default(),
        }],
        output: vec![],
    };
    let mut pst = PartiallySignedTransaction::from_tx(tx);
    pst.inputs_mut()[0].witness_utxo = Some(TxOut {
        asset: Asset::Explicit(asset),
        value: Value::Explicit(10_000),
        nonce: Nonce::Null,
        script_pubkey: program.get_script_pubkey(network),
        witness: TxOutWitness::default(),
    });
    pst
}

#[simplex::test]
fn c05_two_party_signatures_and_timeout(context: TestContext) {
    let network = context.get_network();
    let sender = context.random_signer();
    let recipient = context.random_signer();
    let escrow = context.random_signer();
    let args = C05EscrowArguments {
        sender_public_key: sender.get_schnorr_public_key().serialize(),
        recipient_public_key: recipient.get_schnorr_public_key().serialize(),
        escrow_public_key: escrow.get_schnorr_public_key().serialize(),
    };
    let program = C05EscrowProgram::new(&args);
    let asset =
        AssetId::from_str("1111111111111111111111111111111111111111111111111111111111111111")
            .unwrap();

    let immediate_pst = build_pst(&network, &program, 0, asset);
    let sig_sender = sender
        .sign_program(
            &immediate_pst,
            program.as_ref(),
            0,
            &network,
            None,
            &SigMessage::Sighash,
        )
        .unwrap()
        .serialize();
    let sig_recipient = recipient
        .sign_program(
            &immediate_pst,
            program.as_ref(),
            0,
            &network,
            None,
            &SigMessage::Sighash,
        )
        .unwrap()
        .serialize();
    let sig_escrow = escrow
        .sign_program(
            &immediate_pst,
            program.as_ref(),
            0,
            &network,
            None,
            &SigMessage::Sighash,
        )
        .unwrap()
        .serialize();

    let pair_sender_recipient = C05EscrowWitness {
        spend: Either::Left((sig_sender, sig_recipient)),
    };
    assert!(
        program
            .as_ref()
            .execute(
                &immediate_pst,
                &pair_sender_recipient.build_witness(),
                0,
                &network
            )
            .is_ok()
    );
    let wrong_key_pair = C05EscrowWitness {
        spend: Either::Left((sig_sender, sig_escrow)),
    };
    assert!(
        program
            .as_ref()
            .execute(&immediate_pst, &wrong_key_pair.build_witness(), 0, &network)
            .is_err()
    );

    let pair_sender_escrow = C05EscrowWitness {
        spend: Either::Right(Either::Left((sig_sender, sig_escrow))),
    };
    assert!(
        program
            .as_ref()
            .execute(
                &immediate_pst,
                &pair_sender_escrow.build_witness(),
                0,
                &network
            )
            .is_ok()
    );

    let pair_recipient_escrow = C05EscrowWitness {
        spend: Either::Right(Either::Right(Either::Left((sig_recipient, sig_escrow)))),
    };
    assert!(
        program
            .as_ref()
            .execute(
                &immediate_pst,
                &pair_recipient_escrow.build_witness(),
                0,
                &network
            )
            .is_ok()
    );

    let early_refund_pst = build_pst(&network, &program, 999, asset);
    let early_refund_sig = sender
        .sign_program(
            &early_refund_pst,
            program.as_ref(),
            0,
            &network,
            None,
            &SigMessage::Sighash,
        )
        .unwrap()
        .serialize();
    let early_refund = C05EscrowWitness {
        spend: Either::Right(Either::Right(Either::Right(early_refund_sig))),
    };
    assert!(
        program
            .as_ref()
            .execute(
                &early_refund_pst,
                &early_refund.build_witness(),
                0,
                &network
            )
            .is_err()
    );

    let duration_refund_pst = build_pst(&network, &program, 0x0040_03e8, asset);
    let duration_refund_sig = sender
        .sign_program(
            &duration_refund_pst,
            program.as_ref(),
            0,
            &network,
            None,
            &SigMessage::Sighash,
        )
        .unwrap()
        .serialize();
    let duration_refund = C05EscrowWitness {
        spend: Either::Right(Either::Right(Either::Right(duration_refund_sig))),
    };
    assert!(
        program
            .as_ref()
            .execute(
                &duration_refund_pst,
                &duration_refund.build_witness(),
                0,
                &network
            )
            .is_err()
    );

    let timeout_pst = build_pst(&network, &program, 1000, asset);
    let timeout_sig = sender
        .sign_program(
            &timeout_pst,
            program.as_ref(),
            0,
            &network,
            None,
            &SigMessage::Sighash,
        )
        .unwrap()
        .serialize();
    let timeout_refund = C05EscrowWitness {
        spend: Either::Right(Either::Right(Either::Right(timeout_sig))),
    };
    assert!(
        program
            .as_ref()
            .execute(&timeout_pst, &timeout_refund.build_witness(), 0, &network)
            .is_ok()
    );

    let timeout_escrow_sig = escrow
        .sign_program(
            &timeout_pst,
            program.as_ref(),
            0,
            &network,
            None,
            &SigMessage::Sighash,
        )
        .unwrap()
        .serialize();
    let escrow_only = C05EscrowWitness {
        spend: Either::Right(Either::Right(Either::Right(timeout_escrow_sig))),
    };
    assert!(
        program
            .as_ref()
            .execute(&timeout_pst, &escrow_only.build_witness(), 0, &network)
            .is_err()
    );
}
