//! Compiles an entry file with its modules and dependencies, then runs it for many witness sets.
//! stdin: {"root", "deps": {alias: simf dir}, "entry": file under root, "specs": [{name: literal}]}
use serde_json::{Value as J, json};
use simplex::simplicityhl::ast::ElementsJetHinter;
use simplex::simplicityhl::elements::{self, confidential};
use simplex::simplicityhl::resolution::DependencyMapBuilder;
use simplex::simplicityhl::simplicity::BitMachine;
use simplex::simplicityhl::simplicity::jet::elements::{ElementsEnv, ElementsUtxo};
use simplex::simplicityhl::source::{CanonPath, CanonSourceFile};
use simplex::simplicityhl::{Arguments, TemplateAst, UnstableFeatures, Value, WitnessNameToValueMap, WitnessValues};
use std::{collections::HashMap, io::Read, path::Path, sync::Arc};
fn main() {
    let mut text = String::new();
    std::io::stdin().read_to_string(&mut text).unwrap();
    let job: J = serde_json::from_str(&text).unwrap();
    let root = CanonPath::canonicalize(Path::new(job["root"].as_str().unwrap())).unwrap();
    let mut b = DependencyMapBuilder::new();
    for (alias, dir) in job["deps"].as_object().unwrap() {
        let dir = CanonPath::canonicalize(Path::new(dir.as_str().unwrap())).unwrap();
        b.add_dependency(root.clone(), alias.clone(), dir.clone());
    }
    let deps = b.build(root.clone()).unwrap_or_else(|_| panic!("deps"));
    let path = Path::new(job["root"].as_str().unwrap()).join(job["entry"].as_str().unwrap());
    let file = CanonSourceFile::new(CanonPath::canonicalize(&path).unwrap(), std::fs::read_to_string(&path).unwrap().into());
    let t = match TemplateAst::new_with_dep(file, &deps, &UnstableFeatures::all(), Box::new(ElementsJetHinter)) {
        Ok(t) => t,
        Err(e) => { println!("{}", json!({"compiled": false, "error": e.render_to_string()})); return; }
    };
    let program = t.instantiate(Arguments::from_map(HashMap::new()), false);
    let Ok(program) = program else { println!("{}", json!({"compiled": false, "error": "parameters"})); return; };
    let cmr = program.commit().cmr();
    let asset = |n: u8| confidential::Asset::Explicit(elements::AssetId::from_byte_array([n; 32]));
    let mut inputs = vec![]; let mut utxos = vec![]; let mut output = vec![];
    for i in 0..3u8 {
        let mut x = elements::TxIn::default();
        x.previous_output.txid = elements::Txid::from_byte_array([i; 32]);
        inputs.push(x);
        utxos.push(ElementsUtxo { script_pubkey: elements::Script::from(vec![0x51 + i]), asset: asset(i), value: confidential::Value::Explicit(100 + i as u64) });
        output.push(elements::TxOut { asset: asset(40 + i), value: confidential::Value::Explicit(7 * i as u64), script_pubkey: elements::Script::from(if i == 2 { vec![0x6a] } else { vec![0x52 + i] }), ..Default::default() });
    }
    let tx = elements::Transaction { version: 2, lock_time: elements::LockTime::ZERO, input: inputs, output };
    let mut control = vec![0xbe]; control.extend([0x50, 0x92, 0x9b, 0x74, 0xc1, 0xa0, 0x49, 0x54, 0xb7, 0x8b, 0x4b, 0x60, 0x35, 0xe9, 0x7a, 0x5e, 0x07, 0x8a, 0x5a, 0x0f, 0x28, 0xec, 0x96, 0xd5, 0x47, 0xbf, 0xee, 0x9a, 0xce, 0x80, 0x3a, 0xc0]);
    let env = ElementsEnv::new(Arc::new(tx), utxos, 1, cmr, elements::taproot::ControlBlock::from_slice(&control).unwrap(), None, elements::BlockHash::from_byte_array([0; 32]));
    let out: Vec<J> = job["specs"].as_array().unwrap().iter().map(|s| {
        let mut w = HashMap::new();
        for (n, ty) in t.witness_types().iter() {
            match Value::parse_from_str(s[n.as_str()].as_str().unwrap_or(""), ty) { Ok(v) => { w.insert(n.clone(), v); } Err(_) => return json!(null) }
        }
        let Ok(sat) = program.satisfy(WitnessValues::from_map(w)) else { return json!(null) };
        let Ok(r) = sat.redeem().prune(&env) else { return json!(false) };
        json!(BitMachine::for_program(&r).is_ok_and(|mut m| m.exec(&r, &env).is_ok()))
    }).collect();
    println!("{}", json!({"compiled": true, "results": out}));
}
