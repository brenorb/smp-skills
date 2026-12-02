use simplex::fuzz::{Expect, FuzzCase, Mutations, Scenario};
use simplex::simplicityhl::elements::{AssetId, OutPoint, Script};
use simplex::simplicityhl::elements::hashes::sha256;
use simplex::transaction::{FinalTransaction, PartialInput, PartialOutput, UTXO};
use simplex::{FuzzMode, TestContext};
use simplex_contract::artifacts::contract::ContractProgram;
fn dest() -> Script { Script::new_op_return(b"destination") }
fn scenario(vault: usize, other: u64) -> Scenario {
    let a = AssetId::from_byte_array([1; 32]);
    let mut t = FinalTransaction::new();
    for i in 0..2u8 { let mut o = OutPoint::default(); o.vout = i as u32; t.add_input(PartialInput::new(UTXO::explicit(o, Script::new(), if i as usize == vault { 1000 } else { other }, a)), None); }
    t.add_output(PartialOutput::new(dest(), 1000, a));
    t.add_output(PartialOutput::new(Script::new_op_return(b"other"), other, a));
    let mut s = Scenario::new(t);
    s.add::<ContractProgram>("vault").spends(vault).bind_arguments(|x, _| x.dest = sha256::Hash::hash(dest().as_bytes()).to_byte_array());
    s
}
fn rule(c: &FuzzCase<'_>) -> Expect {
    let v = c.program::<ContractProgram>("vault").inputs()[0];
    if v == 0 && c.output_script_hash(0) == sha256::Hash::hash(dest().as_bytes()).to_byte_array() && c.output_amount(0) == c.input_amount(0) && c.output_asset(0) == c.input_asset(0) { Expect::Accept } else { Expect::Reject }
}
#[simplex::fuzz]
fn moves_only_to_destination(c: TestContext<FuzzMode>) { c.engine(scenario(0, 2000)).mutations(Mutations::default().layout().everywhere()).spec(rule).run(); }
#[simplex::fuzz]
fn second_position_is_rejected(c: TestContext<FuzzMode>) { c.engine(scenario(1, 1000)).spec(rule).allow_unspendable().run(); }
