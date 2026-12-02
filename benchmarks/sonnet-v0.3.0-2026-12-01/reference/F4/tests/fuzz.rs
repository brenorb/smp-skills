use simplex::fuzz::{Expect, FuzzCase, Mutations, Scenario};
use simplex::simplicityhl::elements::{AssetId, OutPoint, Script};
use simplex::simplicityhl::elements::hashes::sha256;
use simplex::transaction::{FinalTransaction, PartialInput, PartialOutput, UTXO};
use simplex::{FuzzMode, TestContext};
use simplex_contract::artifacts::contract::ContractProgram;
const PRICE: u64 = 3;
fn maker() -> Script { Script::new_op_return(b"maker") }
fn hash(s: &Script) -> [u8; 32] { sha256::Hash::hash(s.as_bytes()).to_byte_array() }
fn base() -> AssetId { AssetId::from_byte_array([1; 32]) }
fn quote() -> AssetId { AssetId::from_byte_array([2; 32]) }
fn scenario(take: u64, change: bool, have: AssetId) -> Scenario {
    let mut t = FinalTransaction::new();
    let utxo = |v: u32, a, x| UTXO::explicit(OutPoint { vout: v, ..OutPoint::default() }, Script::new(), x, a);
    t.add_input(PartialInput::new(utxo(0, have, 1000)), None);
    t.add_input(PartialInput::new(utxo(1, quote(), 10_000)), None);
    t.add_output(PartialOutput::new(maker(), take * PRICE, quote()));
    t.add_output(PartialOutput::new(Script::new_op_return(b"x"), 1000 - take, have));
    t.add_output(PartialOutput::new(Script::new_op_return(b"taker"), take, have));
    t.add_output(PartialOutput::new(Script::new_op_return(b"rest"), 10_000 - take * PRICE, quote()));
    let mut s = Scenario::new(t);
    let b = s.add::<ContractProgram>("o").spends(0).bind_arguments(|a, _| { a.base = [1; 32]; a.quote = [2; 32]; a.maker = hash(&maker()); a.price = PRICE; }).bind_witness(move |w, _| w.take = (take, change));
    if change { b.locks_unchecked(1); }
    s
}
fn rule(c: &FuzzCase<'_>) -> Expect {
    let o = c.program::<ContractProgram>("o"); let i = o.inputs()[0]; let (take, change) = o.witness().take;
    let paid = c.output_asset(0) == [2; 32] && Some(c.output_amount(0)) == take.checked_mul(PRICE) && c.output_script_hash(0) == hash(&maker());
    let rest = if change { c.output_asset(1) == [1; 32] && c.input_amount(0).checked_sub(take) == Some(c.output_amount(1)) && c.output_script_hash(1) == o.script_hash() } else { take == c.input_amount(0) };
    if i == 0 && c.input_asset(0) == [1; 32] && paid && rest { Expect::Accept } else { Expect::Reject }
}
#[simplex::fuzz]
fn partial(c: TestContext<FuzzMode>) { c.engine(scenario(400, true, base())).mutations(Mutations::default().layout().everywhere()).spec(rule).run(); }
#[simplex::fuzz]
fn whole(c: TestContext<FuzzMode>) { c.engine(scenario(1000, false, base())).mutations(Mutations::default().layout().everywhere()).spec(rule).run(); }
#[simplex::fuzz]
fn keeping_the_rest_is_rejected(c: TestContext<FuzzMode>) { c.engine(scenario(400, false, base())).spec(rule).allow_unspendable().run(); }
#[simplex::fuzz]
fn other_asset_is_rejected(c: TestContext<FuzzMode>) { c.engine(scenario(1000, false, AssetId::from_byte_array([9; 32]))).spec(rule).allow_unspendable().run(); }
#[simplex::fuzz]
fn another_maker_is_rejected(c: TestContext<FuzzMode>) {
    let mut t = FinalTransaction::new();
    t.add_input(PartialInput::new(UTXO::explicit(OutPoint::default(), Script::new(), 1000, base())), None);
    t.add_output(PartialOutput::new(Script::new_op_return(b"thief"), 1000 * PRICE, quote()));
    let mut s = Scenario::new(t);
    s.add::<ContractProgram>("o").spends(0).bind_arguments(|a, _| { a.base = [1; 32]; a.quote = [2; 32]; a.maker = hash(&maker()); a.price = PRICE; }).bind_witness(|w, _| w.take = (1000, false));
    c.engine(s).spec(rule).allow_unspendable().run();
}
