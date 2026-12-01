#[test]
fn audit_vectors() {
    let specs:Vec<serde_json::Value>=serde_json::from_str(&std::fs::read_to_string("vectors.json").unwrap()).unwrap();
    assert!(!specs.is_empty(),"Write at least one vector.");
    let results:Vec<_>=specs.iter().map(simplicity_audit_vectors::run).collect();
    println!("AUDIT_RESULTS={}",serde_json::to_string_pretty(&results).unwrap());
    assert!(results.iter().all(|r|r["compiled"]==true && r["passed"]!=false),"One or more requested compilation/expectation checks failed; inspect AUDIT_RESULTS.");
}
