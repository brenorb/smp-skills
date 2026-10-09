mod common;
#[test]
fn resolved_std_executes() {
 let source=include_str!("../src/artifacts/simf/contract.simf");
 assert!(common::evaluate(source,&[],&[],common::Tx::default()).is_ok());
}
