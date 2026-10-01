//! Independent, closed-world grader. Never shown to the evaluated agent.
use std::{collections::HashMap, sync::Arc};
use simplicityhl::{Arguments, WitnessValues, TemplateProgram, UnstableFeatures, Value};
use simplicityhl::ast::ElementsJetHinter;
use simplicityhl::elements::{self, confidential, hashes::Hash};
use simplicityhl::simplicity::{BitMachine, Cmr, bitcoin::secp256k1};
use simplicityhl::simplicity::jet::elements::{ElementsEnv, ElementsUtxo};
use serde_json::{Value as Json, json};

fn environment(cmr: Cmr, spec: &Json, mutated: bool) -> ElementsEnv<Arc<elements::Transaction>> {
    let sequence = spec["sequence"].as_u64().unwrap_or(0xffff_fffe) as u32;
    let mut inputs = vec![elements::TxIn {sequence: elements::Sequence(sequence), ..Default::default()}];
    if let Some(other) = spec["other_sequence"].as_u64() {
        inputs.push(elements::TxIn {sequence: elements::Sequence(other as u32), ..Default::default()});
    }
    let utxos = inputs.iter().map(|_| ElementsUtxo {
        script_pubkey: elements::Script::new(),
        asset: confidential::Asset::Explicit(elements::AssetId::from_byte_array([1;32])),
        value: confidential::Value::Explicit(100_000),
    }).collect();
    let tx = elements::Transaction {
        version: spec["version"].as_u64().unwrap_or(2) as u32,
        lock_time: elements::LockTime::from_consensus(spec["locktime"].as_u64().unwrap_or(0) as u32),
        input: inputs,
        output: vec![elements::TxOut {
            asset: confidential::Asset::Explicit(elements::AssetId::from_byte_array([1;32])),
            value: confidential::Value::Explicit(if mutated {99_998} else {99_999}),
            ..Default::default()
        }],
    };
    let mut ctrl = vec![0xbe];
    ctrl.extend(hex::decode("50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0").unwrap());
    ElementsEnv::new(Arc::new(tx), utxos, 0, cmr,
        elements::taproot::ControlBlock::from_slice(&ctrl).unwrap(), None,
        elements::BlockHash::all_zeros())
}

fn keys() -> Vec<secp256k1::Keypair> {
    let secp = secp256k1::Secp256k1::new();
    (1..=3).map(|n| {
        let mut bytes = [0;32]; bytes[31] = n;
        let secret = secp256k1::SecretKey::from_slice(&bytes).unwrap();
        secp256k1::Keypair::from_secret_key(&secp, &secret)
    }).collect()
}

fn replace(text: &str, keys: &[secp256k1::Keypair], signatures: &[String]) -> String {
    let mut text = text.to_string();
    for (i,key) in keys.iter().enumerate() {
        text = text.replace(&format!("@PK{}",i+1), &format!("0x{}",key.x_only_public_key().0));
        if let Some(sig) = signatures.get(i) { text = text.replace(&format!("@SIG{}",i+1),sig); }
    }
    text.replace("@INVALID",&format!("0x{}", "00".repeat(64)))
}

fn evaluate(template: &TemplateProgram, spec: &Json) -> Result<(), String> {
    let keys = keys();
    let mut arguments = HashMap::new();
    let supplied = spec["arguments"].as_object().ok_or("arguments must be an object")?;
    for (name,ty) in template.parameters().iter() {
        let text = supplied.get(name.as_ref()).and_then(Json::as_str).ok_or_else(||format!("Missing argument {name}"))?;
        let value = Value::parse_from_str(&replace(text,&keys,&[]),ty).map_err(|e|e.to_string())?;
        arguments.insert(name.clone(),value);
    }
    let program = template.instantiate(Arguments::from(arguments),false)?;
    let signing_env = environment(program.commit().cmr(),spec,false);
    let hash = signing_env.c_tx_env().sighash_all().to_byte_array();
    let message = secp256k1::Message::from_digest(hash);
    let secp = secp256k1::Secp256k1::new();
    let signatures:Vec<_> = keys.iter().map(|key|format!("0x{}",secp.sign_schnorr_no_aux_rand(&message,key))).collect();
    let supplied = spec["witnesses"].as_object().ok_or("witnesses must be an object")?;
    let mut witnesses = HashMap::new();
    for (name,ty) in template.witness_types().iter() {
        if let Some(text) = supplied.get(name.as_ref()).and_then(Json::as_str) {
            witnesses.insert(name.clone(),Value::parse_from_str(&replace(text,&keys,&signatures),ty).map_err(|e|e.to_string())?);
        }
    }
    let satisfied = program.satisfy(WitnessValues::from(witnesses))?;
    let env = environment(program.commit().cmr(),spec,spec["mutate_output"].as_bool().unwrap_or(false));
    let redeem = satisfied.redeem().prune(&env).map_err(|e|e.to_string())?;
    let mut machine = BitMachine::for_program(&redeem).map_err(|e|e.to_string())?;
    machine.exec(&redeem,&env).map_err(|e|e.to_string())?;
    Ok(())
}

fn main() {
    let args:Vec<_> = std::env::args().collect();
    let source = std::fs::read_to_string(&args[1]).unwrap();
    let template = match TemplateProgram::new_with_unstable(source,&UnstableFeatures::all(),Box::new(ElementsJetHinter)) {
        Ok(p)=>p,
        Err(e)=> { println!("{}",json!({"compiled":false,"error":e.to_string()})); std::process::exit(1); }
    };
    if args.len()==2 {
        let parameters:HashMap<_,_> = template.parameters().iter().map(|(n,t)|(n.to_string(),t.to_string())).collect();
        let witnesses:HashMap<_,_> = template.witness_types().iter().map(|(n,t)|(n.to_string(),t.to_string())).collect();
        println!("{}",json!({"compiled":true,"parameters":parameters,"witnesses":witnesses}));
        return;
    }
    let cases:Vec<Json> = serde_json::from_str(&std::fs::read_to_string(&args[2]).unwrap()).unwrap();
    let results:Vec<_> = cases.iter().map(|spec| {
        let result = evaluate(&template,spec);
        let accepted = result.is_ok();
        json!({"name":spec["name"],"expected":spec["accept"],"accepted":accepted,
               "passed":accepted==spec["accept"].as_bool().unwrap(),"error":result.err()})
    }).collect();
    let passed = results.iter().all(|r|r["passed"]==true);
    println!("{}",json!({"compiled":true,"passed":passed,"cases":results}));
    if !passed {std::process::exit(1);}
}
