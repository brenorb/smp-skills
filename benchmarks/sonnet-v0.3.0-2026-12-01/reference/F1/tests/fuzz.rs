use simplex::either::{Left, Right};
use simplex::fuzz::{Expect, Mutations, Scenario};
use simplex::simplicityhl::elements::LockTime;
use simplex::simplicityhl::elements::hashes::sha256;
use simplex::transaction::{FinalTransaction, PartialInput, ProgramInput, ProgramSignature};
use simplex::{FuzzMode, TestContext};
use simplex_contract::artifacts::contract::ContractProgram;
use simplex_contract::artifacts::contract::derived_contract::{ContractArguments, ContractWitness};
const TIMEOUT: u32 = 1000;
const PREIMAGE: [u8; 32] = [7; 32];
fn args(sender: [u8; 32], recipient: [u8; 32]) -> ContractArguments {
    ContractArguments { hash: sha256::Hash::hash(&PREIMAGE).to_byte_array(), timeout: TIMEOUT, sender, recipient }
}
fn keys(c: &TestContext<FuzzMode>) -> ([u8; 32], [u8; 32]) {
    (c.get_default_signer().get_schnorr_public_key().serialize(), c.random_signer().get_schnorr_public_key().serialize())
}
fn tx(a: ContractArguments, w: ContractWitness, s: ProgramSignature) -> FinalTransaction {
    let mut t = FinalTransaction::new();
    t.add_program_input(PartialInput::default(), ProgramInput::new(Box::new(ContractProgram::new(a).as_ref().clone()), w), Some(s));
    t.set_locktime(LockTime::from_consensus(TIMEOUT));
    t
}
#[simplex::fuzz]
fn refund_after_timeout_only(c: TestContext<FuzzMode>) {
    let (us, other) = keys(&c);
    let mut s = Scenario::new(tx(args(us, other), ContractWitness { path: Left([0; 64]) }, ProgramSignature::new("PATH").at_path(["Left"])));
    s.add::<ContractProgram>("c").spends(0).spending_path("PATH", ["Left"]).bind_arguments(move |a, _| *a = args(us, other));
    c.engine(s).mutations(Mutations::none().timelocks()).spec(|k| if k.lock_height() >= TIMEOUT { Expect::Accept } else { Expect::Reject }).run();
}
#[simplex::fuzz]
fn claim_needs_preimage(c: TestContext<FuzzMode>) {
    let (us, other) = keys(&c);
    let mut s = Scenario::new(tx(args(other, us), ContractWitness { path: Right(([0; 32], [0; 64])) }, ProgramSignature::new("PATH").at_path(["Right", "1"])));
    s.add::<ContractProgram>("c").spends(0).spending_path("PATH", ["Right"]).bind_arguments(move |a, _| *a = args(other, us))
        .requires_witness(|w, _| if let Right((p, _)) = &mut w.path { *p = PREIMAGE });
    c.engine(s).mutations(Mutations::none().timelocks()).run();
}
#[simplex::fuzz]
fn every_part_of_the_hash_counts(c: TestContext<FuzzMode>) {
    let (us, other) = keys(&c);
    for byte in [0, 31] {
        let altered = move || { let mut a = args(other, us); a.hash[byte] ^= 1; a };
        let mut s = Scenario::new(tx(altered(), ContractWitness { path: Right((PREIMAGE, [0; 64])) }, ProgramSignature::new("PATH").at_path(["Right", "1"])));
        s.add::<ContractProgram>("c").spends(0).spending_path("PATH", ["Right"]).bind_arguments(move |a, _| *a = altered()).bind_witness(|w, _| if let Right((p, _)) = &mut w.path { *p = PREIMAGE });
        c.engine(s).spec(|_| Expect::Reject).allow_unspendable().run();
    }
}
