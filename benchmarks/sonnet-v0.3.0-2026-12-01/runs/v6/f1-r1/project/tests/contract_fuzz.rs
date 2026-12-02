use simplex::fuzz::{Expect, FuzzCase, Mutations, Scenario};
use simplex::simplicityhl::elements::hashes::sha256;
use simplex::simplicityhl::elements::{AssetId, LockTime, OutPoint, Script};
use simplex::transaction::{FinalTransaction, PartialInput, PartialOutput, ProgramInput, ProgramSignature, UTXO};
use simplex::{FuzzMode, TestContext};
use simplex_contract::artifacts::contract::ContractProgram;
use simplex_contract::artifacts::contract::derived_contract::{ContractArguments, ContractWitness};

const TIMEOUT: u32 = 1000;
const PREIMAGE: [u8; 32] = [7; 32];

fn hash_of(data: &[u8; 32]) -> [u8; 32] {
    sha256::Hash::hash(data).to_byte_array()
}

#[derive(Clone, Copy)]
enum Branch {
    Left,
    Right,
}

/// Builds a spend of one contract input. `signer_is_right_key` false makes the signer a stranger key.
fn scenario(context: &TestContext<FuzzMode>, branch: Branch, locktime: u32, sequence: u32, hash: [u8; 32], timeout: u32) -> Scenario {
    let me = context.get_default_signer().get_schnorr_public_key().serialize();
    let other_a = context.random_signer().get_schnorr_public_key().serialize();
    let other_b = context.random_signer().get_schnorr_public_key().serialize();
    // The signer owns only the key the branch needs.
    let (sender, recipient) = match branch {
        Branch::Left => (me, other_a),
        Branch::Right => (other_b, me),
    };
    let args = move || ContractArguments { sender, recipient, hash, timeout };
    let asset = AssetId::from_byte_array([1; 32]);
    let program = ContractProgram::new(args()).as_ref().clone();
    let path = match branch {
        Branch::Left => ProgramSignature::new("PATH").at_path(["Left"]),
        Branch::Right => ProgramSignature::new("PATH").at_path(["Right", "1"]),
    };
    let mut tx = FinalTransaction::new();
    tx.set_locktime(LockTime::from_consensus(locktime));
    tx.add_program_input(
        PartialInput::new(UTXO::explicit(OutPoint::default(), Script::new(), 1000, asset)).with_sequence(simplex::simplicityhl::elements::Sequence(sequence)),
        ProgramInput::new(Box::new(program), ContractWitness::default()),
        Some(path),
    );
    tx.add_output(PartialOutput::new(Script::new_op_return(b"dest"), 900, asset));
    tx.add_output(PartialOutput::new(Script::new(), 100, asset));
    let mut scenario = Scenario::new(tx);
    let spend = scenario.add::<ContractProgram>("swap").spends(0).spending_path("PATH", [match branch {
        Branch::Left => "Left",
        Branch::Right => "Right",
    }]);
    let spend = spend.bind_arguments(move |a, _| *a = args());
    if let Branch::Right = branch {
        let _ = spend.bind_witness(|w, _| w.path = simplex::either::Either::Right((PREIMAGE, [0u8; 64])));
    }
    scenario
}

/// The specification for the Left branch, computed from the transaction.
fn left_rule(case: &FuzzCase<'_>) -> Expect {
    if case.lock_height() >= TIMEOUT { Expect::Accept } else { Expect::Reject }
}

const FINAL: u32 = 0xffff_ffff;
const NON_FINAL: u32 = 0xffff_fffe;

#[simplex::fuzz]
fn left_follows_the_rule(context: TestContext<FuzzMode>) {
    context
        .engine(scenario(&context, Branch::Left, TIMEOUT, NON_FINAL, hash_of(&PREIMAGE), TIMEOUT))
        .mutations(Mutations::default().layout())
        .spec(left_rule)
        .run();
}

#[simplex::fuzz]
fn left_accepted_exactly_at_timeout(context: TestContext<FuzzMode>) {
    context.engine(scenario(&context, Branch::Left, TIMEOUT, NON_FINAL, hash_of(&PREIMAGE), TIMEOUT)).run();
}

#[simplex::fuzz]
fn left_accepted_after_timeout(context: TestContext<FuzzMode>) {
    context.engine(scenario(&context, Branch::Left, TIMEOUT + 5000, NON_FINAL, hash_of(&PREIMAGE), TIMEOUT)).run();
}

#[simplex::fuzz]
fn left_rejected_one_before_timeout(context: TestContext<FuzzMode>) {
    context
        .engine(scenario(&context, Branch::Left, TIMEOUT - 1, NON_FINAL, hash_of(&PREIMAGE), TIMEOUT))
        .spec(|_| Expect::Reject)
        .allow_unspendable()
        .run();
}

#[simplex::fuzz]
fn left_rejected_at_zero_lock(context: TestContext<FuzzMode>) {
    context
        .engine(scenario(&context, Branch::Left, 0, NON_FINAL, hash_of(&PREIMAGE), TIMEOUT))
        .spec(|_| Expect::Reject)
        .allow_unspendable()
        .run();
}

#[simplex::fuzz]
fn left_rejected_with_final_sequence(context: TestContext<FuzzMode>) {
    context
        .engine(scenario(&context, Branch::Left, TIMEOUT + 10, FINAL, hash_of(&PREIMAGE), TIMEOUT))
        .spec(|_| Expect::Reject)
        .allow_unspendable()
        .run();
}

#[simplex::fuzz]
fn left_rejected_when_lock_is_a_time(context: TestContext<FuzzMode>) {
    // 500_000_000 and above is a timestamp, not a height.
    context
        .engine(scenario(&context, Branch::Left, 600_000_000, NON_FINAL, hash_of(&PREIMAGE), TIMEOUT))
        .spec(|_| Expect::Reject)
        .allow_unspendable()
        .run();
}

#[simplex::fuzz]
fn left_ignores_hash_and_needs_no_preimage(context: TestContext<FuzzMode>) {
    context.engine(scenario(&context, Branch::Left, TIMEOUT, NON_FINAL, [0xaa; 32], TIMEOUT)).run();
}

#[simplex::fuzz]
fn left_timeout_zero_accepts_any_height_lock(context: TestContext<FuzzMode>) {
    context.engine(scenario(&context, Branch::Left, 0, NON_FINAL, hash_of(&PREIMAGE), 0)).run();
}

#[simplex::fuzz]
fn right_accepted_at_any_time(context: TestContext<FuzzMode>) {
    for (lock, seq) in [(0, NON_FINAL), (0, FINAL), (TIMEOUT - 1, NON_FINAL), (TIMEOUT + 1, NON_FINAL), (600_000_000, NON_FINAL)] {
        context.engine(scenario(&context, Branch::Right, lock, seq, hash_of(&PREIMAGE), TIMEOUT)).run();
    }
}

#[simplex::fuzz]
fn right_follows_the_rule(context: TestContext<FuzzMode>) {
    // About half of the cases carry a wrong preimage and must be rejected.
    context
        .engine(scenario(&context, Branch::Right, 0, NON_FINAL, hash_of(&PREIMAGE), TIMEOUT))
        .mutations(Mutations::default().layout())
        .spec(|case| {
            let prog = case.program::<ContractProgram>("swap");
            let w = prog.witness();
            match w.path {
                simplex::either::Either::Right((preimage, _)) if hash_of(&preimage) == hash_of(&PREIMAGE) => Expect::Accept,
                _ => Expect::Reject,
            }
        })
        .run();
}

#[simplex::fuzz]
fn right_rejects_hash_differing_in_first_byte(context: TestContext<FuzzMode>) {
    let mut h = hash_of(&PREIMAGE);
    h[0] ^= 1;
    context.engine(scenario(&context, Branch::Right, 0, NON_FINAL, h, TIMEOUT)).spec(|_| Expect::Reject).allow_unspendable().run();
}

#[simplex::fuzz]
fn right_rejects_hash_differing_in_last_byte(context: TestContext<FuzzMode>) {
    let mut h = hash_of(&PREIMAGE);
    h[31] ^= 1;
    context.engine(scenario(&context, Branch::Right, 0, NON_FINAL, h, TIMEOUT)).spec(|_| Expect::Reject).allow_unspendable().run();
}

#[simplex::fuzz]
fn right_rejects_hash_of_nothing_special(context: TestContext<FuzzMode>) {
    // The raw preimage itself is not the hash.
    context.engine(scenario(&context, Branch::Right, 0, NON_FINAL, PREIMAGE, TIMEOUT)).spec(|_| Expect::Reject).allow_unspendable().run();
}
