//! Policy-neutral transaction/witness JSON executor, identical in all arms.
use std::{collections::HashMap, sync::Arc};
use simplicityhl::{Arguments, WitnessValues, TemplateProgram, UnstableFeatures, Value};
use simplicityhl::ast::ElementsJetHinter;
use simplicityhl::elements::{self, confidential, hashes::Hash};
use simplicityhl::simplicity::{BitMachine, Cmr, bitcoin::secp256k1};
use simplicityhl::simplicity::jet::elements::{ElementsEnv, ElementsUtxo};
use serde_json::{Value as Json, json};
use simplicityhl::simplicity::{node::{ConstructNode, CoreConstructible, JetConstructible, SimpleFinalizer}, types, Word};
use simplicityhl::simplicity::jet::Elements;

fn jet_value(jet: Elements, index: Option<u32>, env: &ElementsEnv<Arc<elements::Transaction>>) -> Result<simplicityhl::simplicity::Value,String> {
    types::Context::with_context(|ctx| {
        let node = Arc::<ConstructNode>::jet(&ctx, &jet);
        let node = if let Some(index) = index {
            Arc::<ConstructNode>::comp(&Arc::<ConstructNode>::const_word(&ctx, Word::u32(index)), &node).map_err(|e|e.to_string())?
        } else { node };
        let commit = node.finalize_types_non_program().map_err(|e|e.to_string())?;
        let redeem = commit.finalize(&mut SimpleFinalizer::new(None.into_iter())).map_err(|e|e.to_string())?;
        BitMachine::for_program(&redeem).map_err(|e|e.to_string())?.exec(&redeem,env).map_err(|e|e.to_string())
    })
}
fn jet_bytes(jet: Elements, env: &ElementsEnv<Arc<elements::Transaction>>) -> Result<Vec<u8>,String> {
    Ok(jet_value(jet,None,env)?.raw_byte_iter().collect())
}
// Independent ordered serialization of the pinned C13 reference. Neither the agent's helper nor signature digest is reused.
fn nifb_hash(env: &ElementsEnv<Arc<elements::Transaction>>) -> Result<[u8;32],String> {
    let mut txbytes = jet_bytes(Elements::Version,env)?;
    txbytes.extend(jet_bytes(Elements::InputsHash,env)?);
    let out = jet_value(Elements::OutputHash,Some(0),env)?;
    txbytes.extend(out.as_right().ok_or("C13 requires first output")?.raw_byte_iter());
    txbytes.extend(jet_bytes(Elements::OutputScriptsHash,env)?);
    txbytes.extend(jet_bytes(Elements::InputUtxosHash,env)?);
    let txhash = elements::hashes::sha256::Hash::hash(&txbytes).to_byte_array();
    let mut bytes = env.genesis_hash().to_byte_array().to_vec(); bytes.extend(txhash);
    bytes.extend(jet_bytes(Elements::TapEnvHash,env)?); bytes.extend(env.ix().to_be_bytes());
    Ok(elements::hashes::sha256::Hash::hash(&bytes).to_byte_array())
}

fn asset(n: u8) -> confidential::Asset {
    confidential::Asset::Explicit(elements::AssetId::from_byte_array([n;32]))
}
fn script(s: &Json, fallback: &str) -> elements::Script {
    elements::Script::from(hex::decode(s.as_str().unwrap_or(fallback)).unwrap())
}
fn environment(cmr: Cmr, original: &Json, mutated: bool) -> ElementsEnv<Arc<elements::Transaction>> {
    let mut changed=original.clone();
    if mutated { if let Some(fields)=original.get("after_signing").and_then(Json::as_object) { for (k,v) in fields {changed[k]=v.clone();} } }
    let spec=&changed;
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
        value: confidential::Value::Explicit(s["amount"].as_u64().unwrap_or(99999).saturating_sub(if mutated && spec["mutate_output"]==true && i==0 {1} else {0})),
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
        elements::taproot::ControlBlock::from_slice(&ctrl).unwrap(),None,elements::BlockHash::from_byte_array(hex::decode(spec["genesis"].as_str().unwrap_or(&"00".repeat(32))).unwrap().try_into().unwrap()))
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
        arguments.insert(name.clone(),Value::parse_from_str(&replace(text,&keys,&empty),ty).map_err(|e|format!("arguments: {e}"))?);
    }
    let program=template.instantiate(Arguments::from(arguments),false).map_err(|e|format!("instantiation: {e}"))?;
    let signing_env=environment(program.commit().cmr(),spec,false);
    let hash=signing_env.c_tx_env().sighash_all().to_byte_array();
    let secp=secp256k1::Secp256k1::new();let mut values=HashMap::new();
    let words=spec.get("oracle_words").and_then(Json::as_array).cloned().unwrap_or_default();
    let mut bytes=Vec::new();
    let widths=spec.get("oracle_word_widths").and_then(Json::as_array);
    for (index,word) in words.iter().enumerate() {
        let value=word.as_u64().ok_or("oracle_words must be integer values")?;
        let width=widths.and_then(|w|w.get(index)).and_then(Json::as_u64).unwrap_or(4);
        if width==4 {bytes.extend(u32::try_from(value).map_err(|_|"oracle word does not fit u32")?.to_be_bytes());}
        else if width==8 {bytes.extend(value.to_be_bytes());} else {return Err("oracle word width must be 4 or 8".into());}
    }
    let oracle=elements::hashes::sha256::Hash::hash(&bytes).to_byte_array();
    let nifb=if spec["nifb"]==true {nifb_hash(&signing_env)?} else {[0;32]};
    for (i,key) in keys.iter().enumerate() {
        for (tag,digest) in [("SIG",hash),("ZERO",[0;32]),("ORACLE",oracle),("NIFB",nifb)] {
            let sig=secp.sign_schnorr_no_aux_rand(&secp256k1::Message::from_digest(digest),key);
            values.insert(format!("@{tag}{}",i+1),format!("0x{sig}"));
        }
    }
    let supplied=spec["witnesses"].as_object().ok_or("witnesses must be an object")?;let mut witnesses=HashMap::new();
    for (name,ty) in template.witness_types().iter() {
        if let Some(text)=supplied.get(name.as_ref()).and_then(Json::as_str) {
            witnesses.insert(name.clone(),Value::parse_from_str(&replace(text,&keys,&values),ty).map_err(|e|format!("witness-parsing: {e}"))?);
        }
    }
    let satisfied=program.satisfy(WitnessValues::from(witnesses)).map_err(|e|format!("satisfaction: {e}"))?;
    let env=environment(program.commit().cmr(),spec,spec["mutate_output"].as_bool().unwrap_or(false) || spec.get("after_signing").is_some());
    let redeem=satisfied.redeem().prune(&env).map_err(|e|format!("execution: {e}"))?;
    let mut machine=BitMachine::for_program(&redeem).map_err(|e|e.to_string())?;
    machine.exec(&redeem,&env).map_err(|e|format!("execution: {e}"))?;Ok(())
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
        "passed":spec["accept"].as_bool().map(|x|x==accepted && (x || spec["allow_setup_failure"]==true || result.as_ref().err().is_some_and(|e|e.starts_with("execution:")))),"error":result.err()})
}
