mod common;
use common::{Env, Spend, Tx, sha256};
use simplex::simplicityhl::elements;
use simplex::simplicityhl::simplicity::jet::elements::ElementsUtxo;

const SOURCE: &str = include_str!("../simf/contract.simf");

fn digest(env: &Env) -> [u8; 32] {
    let mut bytes = env.jet("genesis_block_hash");
    bytes.extend(env.jet("genesis_block_hash"));
    bytes.extend(env.jet("version"));
    bytes.extend(env.jet("lock_time"));
    bytes.extend(env.jet("tap_env_hash"));
    bytes.extend(env.jet("current_sequence"));
    match env.jet_option("current_annex_hash") {
        None => bytes.push(0),
        Some(hash) => {
            bytes.push(1);
            bytes.extend(hash);
        }
    }
    bytes.extend(env.jet("outputs_hash"));
    bytes.extend(env.jet("issuances_hash"));
    bytes.extend(env.jet("output_surjection_proofs_hash"));
    sha256(&bytes)
}

fn spend<'a>() -> Spend<'a> {
    Spend::new(SOURCE).witness("SIG", "@MSG1").message(digest)
}

fn edit_surjection(tx: &mut elements::Transaction, _: &mut Vec<ElementsUtxo>) {
    let proof = elements::SurjectionProof::from_slice(&[0u8; 2]).expect("parse surjection proof bytes");
    tx.output[0].witness.surjection_proof = Some(Box::new(proof));
}

fn edit_range(tx: &mut elements::Transaction, _: &mut Vec<ElementsUtxo>) {
    let proof = elements::RangeProof::from_slice(&[0u8; 2]).expect("parse range proof bytes");
    tx.output[0].witness.rangeproof = Some(Box::new(proof));
}

#[test]
fn rejects_changed_output_surjection_proof() {
    spend().signed_tx(Tx::default()).tx(Tx { edit: Some(edit_surjection), ..Default::default() }).rejects();
}

#[test]
fn rejects_changed_output_range_proof_through_outputs_hash() {
    spend().signed_tx(Tx::default()).tx(Tx { edit: Some(edit_range), ..Default::default() }).rejects();
}
