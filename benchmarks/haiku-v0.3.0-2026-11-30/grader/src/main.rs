//! Policy-neutral executor: one program source, many (arguments, witnesses, transaction) specs.
//! stdin: {"source": "...", "specs": [...]}; stdout: one JSON result per spec.
use serde_json::{Value as J, json};
use simplex::simplicityhl::ast::ElementsJetHinter;
use simplex::simplicityhl::elements::{self, confidential, hashes::sha256};
use simplex::simplicityhl::simplicity::jet::elements::{ElementsEnv, ElementsUtxo};
use simplex::simplicityhl::simplicity::jet::Elements;
use simplex::simplicityhl::simplicity::node::{ConstructNode, CoreConstructible, SimpleFinalizer};
use simplex::simplicityhl::simplicity::{BitMachine, Cmr, Word, bitcoin::secp256k1, types};
use simplex::simplicityhl::{Arguments, TemplateAst, UnstableFeatures, Value, WitnessNameToValueMap, WitnessValues};
use std::{collections::HashMap, io::Read, sync::Arc};

type Env = ElementsEnv<Arc<elements::Transaction>>;

fn jet_value(jet: Elements, index: Option<u32>, env: &Env) -> Result<simplex::simplicityhl::simplicity::Value, String> {
    types::Context::with_context(|ctx| {
        let node = Arc::<ConstructNode>::jet(&ctx, &jet);
        let node = match index {
            Some(i) => Arc::<ConstructNode>::comp(&Arc::<ConstructNode>::const_word(&ctx, Word::u32(i)), &node).map_err(|e| e.to_string())?,
            None => node,
        };
        let commit = node.finalize_types_non_program().map_err(|e| e.to_string())?;
        let redeem = commit.finalize(&mut SimpleFinalizer::new(None.into_iter())).map_err(|e| e.to_string())?;
        BitMachine::for_program(&redeem).map_err(|e| e.to_string())?.exec(&redeem, env).map_err(|e| e.to_string())
    })
}
fn bytes(jet: Elements, env: &Env) -> Vec<u8> {
    jet_value(jet, None, env).unwrap().raw_byte_iter().collect()
}
fn indexed(jet: Elements, i: u32, env: &Env) -> Result<Vec<u8>, String> {
    let v = jet_value(jet, Some(i), env)?;
    Ok(v.as_right().ok_or("missing index")?.raw_byte_iter().collect())
}
fn sha(b: &[u8]) -> [u8; 32] { sha256::Hash::hash(b).to_byte_array() }

/// Digests of the anonymized requests, assembled independently from native jets.
fn digest(kind: &str, env: &Env) -> Result<[u8; 32], String> {
    use Elements::*;
    let mut b: Vec<u8> = vec![];
    let i = env.ix();
    let annex = |b: &mut Vec<u8>| match jet_value(CurrentAnnexHash, None, env).unwrap().as_right() {
        None => b.push(0),
        Some(h) => { b.push(1); b.extend(h.raw_byte_iter()); }
    };
    match kind {
        "c12" => {
            for j in [Version, LockTime, InputScriptSigsHash, NumInputs, InputSequencesHash, NumOutputs, OutputsHash] { b.extend(bytes(j, env)); }
            b.extend(i.to_be_bytes());
        }
        "c13" => {
            let mut t = bytes(Version, env);
            t.extend(bytes(InputsHash, env)); t.extend(indexed(OutputHash, 0, env)?);
            t.extend(bytes(OutputScriptsHash, env)); t.extend(bytes(InputUtxosHash, env));
            b.extend(bytes(GenesisBlockHash, env)); b.extend(sha(&t)); b.extend(bytes(TapEnvHash, env)); b.extend(i.to_be_bytes());
        }
        _ => {
            b.extend(bytes(GenesisBlockHash, env)); b.extend(bytes(GenesisBlockHash, env));
            for j in [Version, LockTime, TapEnvHash] { b.extend(bytes(j, env)); }
            match kind {
                "c14" => { b.extend(indexed(InputHash, i, env)?); b.extend(indexed(InputUtxoHash, i, env)?); }
                "c15" => { b.extend(bytes(CurrentSequence, env)); annex(&mut b); b.extend(indexed(InputUtxoHash, i, env)?); }
                "c16" => { b.extend(bytes(CurrentSequence, env)); annex(&mut b); }
                "c17" => { b.extend(bytes(InputsHash, env)); b.extend(bytes(InputUtxosHash, env)); b.extend(i.to_be_bytes()); }
                "c18" => { b.extend(bytes(InputsHash, env)); b.extend(bytes(InputUtxosHash, env)); b.extend(indexed(OutputHash, i, env)?); b.extend(i.to_be_bytes()); }
                _ => return Err("unknown digest".into()),
            }
            if ["c14", "c15", "c16"].contains(&kind) { for j in [OutputsHash, IssuancesHash, OutputSurjectionProofsHash] { b.extend(bytes(j, env)); } }
        }
    }
    Ok(sha(&b))
}

fn asset_id(v: &J, d: u8) -> elements::AssetId {
    match v.as_str() {
        Some(s) => elements::AssetId::from_byte_array(hex::decode(s).unwrap().try_into().unwrap()),
        None => elements::AssetId::from_byte_array([v.as_u64().unwrap_or(d as u64) as u8; 32]),
    }
}
fn script(v: &J, d: &str) -> elements::Script { elements::Script::from(hex::decode(v.as_str().unwrap_or(d)).unwrap()) }

fn environment(cmr: Cmr, spec: &J, after: bool) -> Env {
    let mut s = spec.clone();
    if after { if let Some(m) = spec["after"].as_object() { for (k, v) in m { s[k] = v.clone(); } } }
    let din = json!([{}]);
    let dout = json!([{"asset": 1, "amount": 99000, "script": "52"}, {"asset": 1, "amount": 1000, "script": ""}]);
    let ins = s.get("inputs").unwrap_or(&din).as_array().unwrap().clone();
    let outs = s.get("outputs").unwrap_or(&dout).as_array().unwrap().clone();
    let ix = s["index"].as_u64().unwrap_or(0) as u32;
    let mut annex = None;
    let mut input = vec![];
    let mut utxos = vec![];
    for (i, x) in ins.iter().enumerate() {
        let seq = x["sequence"].as_u64().or(if i as u32 == ix { s["sequence"].as_u64() } else { None }).unwrap_or(0xffff_fffe);
        let mut t = elements::TxIn { sequence: elements::Sequence(seq as u32), ..Default::default() };
        t.previous_output.txid = elements::Txid::from_byte_array([x["txid"].as_u64().unwrap_or(10 + i as u64) as u8; 32]);
        t.previous_output.vout = x["vout"].as_u64().unwrap_or(0) as u32;
        t.script_sig = script(&x["script_sig"], "");
        if let Some(a) = x["issuance"].as_u64() { t.asset_issuance.amount = confidential::Value::Explicit(a); t.asset_issuance.asset_entropy = elements::AssetEntropy::from_byte_array([7; 32]); }
        if let (true, Some(a)) = (i as u32 == ix, x["annex"].as_str()) {
            let raw = hex::decode(a).unwrap();
            annex = Some(raw.clone());
            t.witness.script_witness = elements::Witness::from(vec![vec![1u8], raw]);
        }
        input.push(t);
        utxos.push(ElementsUtxo { script_pubkey: script(&x["script"], "51"), asset: confidential::Asset::Explicit(asset_id(&x["asset"], 1)),
            value: confidential::Value::Explicit(x["amount"].as_u64().unwrap_or(100_000)) });
    }
    let output = outs.iter().map(|x| elements::TxOut { asset: confidential::Asset::Explicit(asset_id(&x["asset"], 1)),
        value: confidential::Value::Explicit(x["amount"].as_u64().unwrap_or(99_000)), script_pubkey: script(&x["script"], "52"), ..Default::default() }).collect();
    let tx = elements::Transaction { version: s["version"].as_u64().unwrap_or(2) as u32,
        lock_time: elements::LockTime::from_consensus(s["locktime"].as_u64().unwrap_or(0) as u32), input, output };
    let mut ctrl = vec![0xbe];
    ctrl.extend(hex::decode(s["internal_key"].as_str().unwrap_or("50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0")).unwrap());
    ElementsEnv::new(Arc::new(tx), utxos, ix, cmr, elements::taproot::ControlBlock::from_slice(&ctrl).unwrap(), annex,
        elements::BlockHash::from_byte_array([s["genesis"].as_u64().unwrap_or(0) as u8; 32]))
}

fn keys() -> Vec<secp256k1::Keypair> {
    let secp = secp256k1::Secp256k1::new();
    (1..=4).map(|n| { let mut b = [0; 32]; b[31] = n; secp256k1::Keypair::from_secret_key(&secp, &secp256k1::SecretKey::from_slice(&b).unwrap()) }).collect()
}

fn run(t: &TemplateAst, spec: &J, cache: &mut HashMap<String, simplex::simplicityhl::CompiledProgram>) -> Result<(), (String, String)> {
    let e = |stage: &str, m: String| (stage.to_string(), m);
    let keys = keys();
    let secp = secp256k1::Secp256k1::new();
    let key = spec["arguments"].to_string();
    if !cache.contains_key(&key) {
        let mut args = HashMap::new();
        for (n, ty) in t.parameters().iter() {
            let mut text = spec["arguments"][n.as_str()].as_str().ok_or_else(|| e("arguments", format!("missing {}", n.as_str())))?.to_string();
            for (i, k) in keys.iter().enumerate() { text = text.replace(&format!("@PK{}", i + 1), &format!("0x{}", k.x_only_public_key().0)); }
            args.insert(n.clone(), Value::parse_from_str(&text, ty).map_err(|x| e("arguments", x.to_string()))?);
        }
        cache.insert(key.clone(), t.instantiate(Arguments::from_map(args), false).map_err(|x| e("arguments", x))?);
    }
    let program = &cache[&key];
    let cmr = program.commit().cmr();
    let env0 = environment(cmr, spec, false);
    let mut sub: Vec<(String, String)> = vec![];
    let mut digests: Vec<(&str, [u8; 32])> = vec![("SIG", env0.c_tx_env().sighash_all().to_byte_array())];
    if let Some(k) = spec["digest"].as_str() { digests.push(("CUST", digest(k, &env0).map_err(|x| e("grader", x))?)); }
    if let Some(m) = spec["message"].as_str() { digests.push(("MSG", sha(&hex::decode(m).unwrap()))); }
    for (i, k) in keys.iter().enumerate() {
        for (tag, d) in &digests { sub.push((format!("@{tag}{}", i + 1), format!("0x{}", secp.sign_schnorr_no_aux_rand(&secp256k1::Message::from_digest(*d), k)))); }
        sub.push((format!("@PK{}", i + 1), format!("0x{}", k.x_only_public_key().0)));
    }
    let mut wit = HashMap::new();
    for (n, ty) in t.witness_types().iter() {
        if let Some(text) = spec["witnesses"][n.as_str()].as_str() {
            let mut text = text.to_string();
            for (k, v) in &sub { text = text.replace(k, v); }
            text = text.replace("@BAD", &format!("0x{}", "00".repeat(64)));
            wit.insert(n.clone(), Value::parse_from_str(&text, ty).map_err(|x| e("witness", x.to_string()))?);
        }
    }
    let sat = program.satisfy(WitnessValues::from_map(wit)).map_err(|x| e("satisfaction", x))?;
    let env = environment(cmr, spec, true);
    let r = sat.redeem().prune(&env).map_err(|x| e("execution", x.to_string()))?;
    BitMachine::for_program(&r).map_err(|x| e("execution", x.to_string()))?.exec(&r, &env).map_err(|x| e("execution", x.to_string()))?;
    Ok(())
}

fn main() {
    let mut text = String::new();
    std::io::stdin().read_to_string(&mut text).unwrap();
    let job: J = serde_json::from_str(&text).unwrap();
    let t = match TemplateAst::new_with_unstable(job["source"].as_str().unwrap().to_string(), &UnstableFeatures::all(), Box::new(ElementsJetHinter)) {
        Ok(t) => t,
        Err(err) => { println!("{}", json!({"compiled": false, "error": err.to_string()})); return; }
    };
    let names = |it: Vec<(String, String)>| it.into_iter().collect::<HashMap<_, _>>();
    let mut out = json!({"compiled": true,
        "parameters": names(t.parameters().iter().map(|(n, ty)| (n.as_str().to_string(), ty.to_string())).collect()),
        "witnesses": names(t.witness_types().iter().map(|(n, ty)| (n.as_str().to_string(), ty.to_string())).collect())});
    if let Some(k) = job["compute"].as_str() {
        out["digest"] = json!(hex::encode(digest(k, &environment(Cmr::unit(), &job["env"], false)).unwrap()));
    }
    let mut cache = HashMap::new();
    let results: Vec<J> = job["specs"].as_array().unwrap_or(&vec![]).iter().map(|s| match run(&t, s, &mut cache) {
        Ok(()) => json!({"accepted": true}),
        Err((stage, m)) => json!({"accepted": false, "stage": stage, "error": m.chars().take(160).collect::<String>()}),
    }).collect();
    out["results"] = json!(results);
    println!("{out}");
}
