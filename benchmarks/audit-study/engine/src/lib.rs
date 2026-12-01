//! Policy-neutral transaction/witness JSON executor, identical in all arms.
use std::{collections::HashMap, sync::Arc};
use simplicityhl::{Arguments, WitnessValues, TemplateProgram, UnstableFeatures, Value};
use simplicityhl::ast::ElementsJetHinter;
use simplicityhl::elements::{self, confidential, hashes::Hash};
use simplicityhl::simplicity::{BitMachine, Cmr, bitcoin::secp256k1};
use simplicityhl::simplicity::jet::elements::{ElementsEnv, ElementsUtxo};
use serde_json::{Value as Json, json};

fn asset(n: u8) -> confidential::Asset {
    confidential::Asset::Explicit(elements::AssetId::from_byte_array([n;32]))
}
fn script(s: &Json, fallback: &str) -> elements::Script {
    elements::Script::from(hex::decode(s.as_str().unwrap_or(fallback)).unwrap())
}
fn environment(cmr: Cmr, spec: &Json, mutated: bool) -> ElementsEnv<Arc<elements::Transaction>> {
    let default_inputs = json!([{"asset":1,"amount":100000,"script":"51"}]);
    let input_specs = spec.get("inputs").unwrap_or(&default_inputs).as_array().unwrap();
    let mut inputs: Vec<_> = input_specs.iter().enumerate().map(|(i,s)| elements::TxIn {
        sequence: elements::Sequence(s["sequence"].as_u64().unwrap_or(
            if i==0 {spec["sequence"].as_u64().unwrap_or(0xffff_fffe)} else {spec["other_sequence"].as_u64().unwrap_or(0xffff_fffe)}) as u32),
        ..Default::default()
    }).collect();
    let mut utxos:Vec<_> = input_specs.iter().map(|s| ElementsUtxo {
        script_pubkey: script(&s["script"],"51"),
        asset: asset(s["asset"].as_u64().unwrap_or(1) as u8),
        value: confidential::Value::Explicit(s["amount"].as_u64().unwrap_or(100000)),
    }).collect();
    if inputs.len()==1 {
        if let Some(other)=spec["other_sequence"].as_u64() {
            inputs.push(elements::TxIn {sequence:elements::Sequence(other as u32),..Default::default()});
            utxos.push(ElementsUtxo {script_pubkey:elements::Script::new(),asset:asset(1),value:confidential::Value::Explicit(1)});
        }
    }
    let default_outputs = json!([{"asset":1,"amount":99999,"script":"52"}]);
    let output_specs = spec.get("outputs").unwrap_or(&default_outputs).as_array().unwrap();
    let output = output_specs.iter().enumerate().map(|(i,s)| elements::TxOut {
        asset: asset(s["asset"].as_u64().unwrap_or(1) as u8),
        value: confidential::Value::Explicit(s["amount"].as_u64().unwrap_or(99999).saturating_sub(if mutated && i==0 {1} else {0})),
        script_pubkey: script(&s["script"],"52"),
        ..Default::default()
    }).collect();
    let tx = elements::Transaction {
        version: spec["version"].as_u64().unwrap_or(2) as u32,
        lock_time: elements::LockTime::from_consensus(spec["locktime"].as_u64().unwrap_or(0) as u32),
        input: inputs, output,
    };
    let mut ctrl=vec![0xbe];
    ctrl.extend(hex::decode("50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0").unwrap());
    ElementsEnv::new(Arc::new(tx),utxos,spec["current_index"].as_u64().unwrap_or(0) as u32,cmr,
        elements::taproot::ControlBlock::from_slice(&ctrl).unwrap(),None,elements::BlockHash::all_zeros())
}
fn keys() -> Vec<secp256k1::Keypair> {
    let secp=secp256k1::Secp256k1::new();
    (1..=4).map(|n| {let mut bytes=[0;32];bytes[31]=n;
        secp256k1::Keypair::from_secret_key(&secp,&secp256k1::SecretKey::from_slice(&bytes).unwrap())}).collect()
}
fn replace(text:&str, keys:&[secp256k1::Keypair], values:&HashMap<String,String>) -> String {
    let mut text=text.to_string();
    for (i,key) in keys.iter().enumerate() {text=text.replace(&format!("@PK{}",i+1),&format!("0x{}",key.x_only_public_key().0));}
    for (name,value) in values {text=text.replace(name,value);}
    text.replace("@INVALID",&format!("0x{}","00".repeat(64)))
}
fn execute(template:&TemplateProgram,spec:&Json) -> Result<(),String> {
    let keys=keys();let mut arguments=HashMap::new();let empty=HashMap::new();
    let supplied=spec["arguments"].as_object().ok_or("arguments must be an object")?;
    for (name,ty) in template.parameters().iter() {
        let text=supplied.get(name.as_ref()).and_then(Json::as_str).ok_or_else(||format!("Missing argument {name}"))?;
        arguments.insert(name.clone(),Value::parse_from_str(&replace(text,&keys,&empty),ty).map_err(|e|e.to_string())?);
    }
    let program=template.instantiate(Arguments::from(arguments),false)?;
    let signing_env=environment(program.commit().cmr(),spec,false);
    let hash=signing_env.c_tx_env().sighash_all().to_byte_array();
    let secp=secp256k1::Secp256k1::new();let mut values=HashMap::new();
    let words=spec.get("oracle_words").and_then(Json::as_array).cloned().unwrap_or_default();
    let mut bytes=Vec::new();for word in words {bytes.extend((word.as_u64().ok_or("oracle_words must be u32 integers")? as u32).to_be_bytes());}
    let oracle=elements::hashes::sha256::Hash::hash(&bytes).to_byte_array();
    for (i,key) in keys.iter().enumerate() {
        for (tag,digest) in [("SIG",hash),("ZERO",[0;32]),("ORACLE",oracle)] {
            let sig=secp.sign_schnorr_no_aux_rand(&secp256k1::Message::from_digest(digest),key);
            values.insert(format!("@{tag}{}",i+1),format!("0x{sig}"));
        }
    }
    let supplied=spec["witnesses"].as_object().ok_or("witnesses must be an object")?;let mut witnesses=HashMap::new();
    for (name,ty) in template.witness_types().iter() {
        if let Some(text)=supplied.get(name.as_ref()).and_then(Json::as_str) {
            witnesses.insert(name.clone(),Value::parse_from_str(&replace(text,&keys,&values),ty).map_err(|e|e.to_string())?);
        }
    }
    let satisfied=program.satisfy(WitnessValues::from(witnesses))?;
    let env=environment(program.commit().cmr(),spec,spec["mutate_output"].as_bool().unwrap_or(false));
    let redeem=satisfied.redeem().prune(&env).map_err(|e|e.to_string())?;
    let mut machine=BitMachine::for_program(&redeem).map_err(|e|e.to_string())?;
    machine.exec(&redeem,&env).map_err(|e|e.to_string())?;Ok(())
}
pub fn run(spec:&Json) -> Json {
    let path=spec["source"].as_str().unwrap();
    let source=std::fs::read_to_string(path).unwrap();
    let template=match TemplateProgram::new_with_unstable(source,&UnstableFeatures::all(),Box::new(ElementsJetHinter)) {
        Ok(p)=>p,Err(e)=>return json!({"name":spec["name"],"compiled":false,"error":e.to_string()})
    };
    if spec["compile_only"]==true {
        let parameters:HashMap<_,_>=template.parameters().iter().map(|(n,t)|(n.to_string(),t.to_string())).collect();
        let witnesses:HashMap<_,_>=template.witness_types().iter().map(|(n,t)|(n.to_string(),t.to_string())).collect();
        return json!({"name":spec["name"],"compiled":true,"parameters":parameters,"witnesses":witnesses});
    }
    let result=execute(&template,spec);let accepted=result.is_ok();
    json!({"name":spec["name"],"compiled":true,"accepted":accepted,"expected":spec.get("accept"),
        "passed":spec["accept"].as_bool().map(|x|x==accepted),"error":result.err()})
}
