use simplex::either::{Either, Left, Right};
use simplex::fuzz::{Expect, FuzzCase, Mutations, Scenario};
use simplex::simplicityhl::elements::{AssetId, OutPoint, Script, Sequence};
use simplex::transaction::{FinalTransaction, PartialInput, PartialOutput, ProgramInput, ProgramSignature, UTXO};
use simplex::{FuzzMode, TestContext};
use simplex_contract::artifacts::contract::ContractProgram;
use simplex_contract::artifacts::contract::derived_contract::{ContractArguments, ContractWitness};
const DELAY: u16 = 100;
type Path = Either<[u8; 64], Either<[u8; 64], [u8; 64]>>;
/// role: 0 heir, 1 cold, 2 hot; the signer holds only that role's key.
fn scenario(c: &TestContext<FuzzMode>, role: usize, outputs: Vec<Script>, lock_first: bool) -> Scenario {
    let us = c.get_default_signer().get_schnorr_public_key().serialize();
    let o = |_: usize| c.random_signer().get_schnorr_public_key().serialize();
    let k: [[u8; 32]; 3] = std::array::from_fn(|i| if i == role { us } else { o(i) });
    let args = move || ContractArguments { heir: k[0], cold: k[1], hot: k[2], delay: DELAY };
    let (path, steps): (Path, Vec<&str>) = match role { 0 => (Left([0; 64]), vec!["Left"]), 1 => (Right(Left([0; 64])), vec!["Right", "Left"]), _ => (Right(Right([0; 64])), vec!["Right", "Right"]) };
    let asset = AssetId::from_byte_array([1; 32]);
    let mut t = FinalTransaction::new();
    let utxo = UTXO::explicit(OutPoint::default(), Script::new(), 1000, asset);
    let input = PartialInput::new(utxo).with_sequence(Sequence::from_height(DELAY));
    t.add_program_input(input, ProgramInput::new(Box::new(ContractProgram::new(args()).as_ref().clone()), ContractWitness { path }), Some(ProgramSignature::new("PATH").at_path(steps.clone())));
    let n = outputs.len() as u64;
    for (i, x) in outputs.into_iter().enumerate() { t.add_output(PartialOutput::new(x, if i == 0 { 1000 - (n - 1) } else { 1 }, asset)); }
    let mut s = Scenario::new(t);
    let b = s.add::<ContractProgram>("w").spends(0).spending_path("PATH", steps).bind_arguments(move |a, _| *a = args());
    if lock_first { b.locks_unchecked(0); }
    s
}
fn out(x: &[u8]) -> Script { Script::new_op_return(x) }
fn delayed(c: &FuzzCase<'_>) -> Expect {
    let q = c.input_sequence(c.program::<ContractProgram>("w").inputs()[0]).0;
    if q >> 31 == 0 && q >> 22 & 1 == 0 && (q & 0xffff) as u16 >= DELAY { Expect::Accept } else { Expect::Reject }
}
#[simplex::fuzz]
fn heir_waits(c: TestContext<FuzzMode>) { c.engine(scenario(&c, 0, vec![out(b"a")], false)).mutations(Mutations::none().timelocks()).spec(delayed).run(); }
#[simplex::fuzz]
fn heir_at_the_exact_delay(c: TestContext<FuzzMode>) { c.engine(scenario(&c, 0, vec![out(b"a")], false)).run(); }
#[simplex::fuzz]
fn cold_is_free(c: TestContext<FuzzMode>) { c.engine(scenario(&c, 1, vec![out(b"a"), out(b"b"), out(b"c")], false)).mutations(Mutations::none().timelocks()).run(); }
#[simplex::fuzz]
fn hot_repeats_the_covenant(c: TestContext<FuzzMode>) { c.engine(scenario(&c, 2, vec![out(b"a"), Script::new()], true)).run(); }
fn hot_rejects(c: &TestContext<FuzzMode>, outputs: Vec<Script>, lock: bool) { c.engine(scenario(c, 2, outputs, lock)).spec(|_| Expect::Reject).allow_unspendable().run(); }
#[simplex::fuzz]
fn hot_rejects_other_shapes(c: TestContext<FuzzMode>) {
    hot_rejects(&c, vec![out(b"a"), Script::new()], false);
    hot_rejects(&c, vec![out(b"a"), out(b"b")], true);
    hot_rejects(&c, vec![out(b"a"), Script::new(), out(b"b")], true);
}
