fn main() {
    let args:Vec<_>=std::env::args().collect();
    let specs:Vec<serde_json::Value>=serde_json::from_str(&std::fs::read_to_string(&args[1]).unwrap()).unwrap();
    let results:Vec<_>=specs.iter().map(simplicity_audit_vectors::run).collect();
    println!("{}",serde_json::to_string_pretty(&results).unwrap());
}
