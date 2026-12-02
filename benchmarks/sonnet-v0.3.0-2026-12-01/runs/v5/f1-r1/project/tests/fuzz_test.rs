use simplex::fuzz::{Expect, FuzzCase, Mutations, Scenario};
use simplex::simplicityhl::elements::hashes::sha256;
use simplex::simplicityhl::elements::{AssetId, LockTime, OutPoint, Script, Sequence};
use simplex::transaction::{FinalTransaction, PartialInput, PartialOutput, ProgramInput, ProgramSignature, UTXO};
use simplex::{FuzzMode, TestContext};
use simplex_contract::artifacts::contract::ContractProgram;
use simplex_contract::artifacts::contract::derived_contract::{ContractArguments, ContractWitness};

const TIMEOUT: u32 = 1000;
const PREIMAGE: [u8; 32] = [7; 32];

fn hash_of(data: &[u8; 32]) -> [u8; 32] {
    sha256::Hash::hash(data).to_byte_array()
}

#[derive(Clone, Copy, PartialEq)]
enum Branch {
    Left,
    Right,
}

/// One contract input, one payment output, one fee output.
/// `hash` lets a test commit to a different preimage hash.
fn scenario(context: &TestContext<FuzzMode>, branch: Branch, locktime: u32, sequence: u32, hash: [u8; 32]) -> Scenario {
    scenario_with(context, branch, locktime, sequence, hash, PREIMAGE)
}

fn scenario_with(
    context: &TestContext<FuzzMode>,
    branch: Branch,
    locktime: u32,
    sequence: u32,
    hash: [u8; 32],
    preimage: [u8; 32],
) -> Scenario {
    let signer = context.get_default_signer().get_schnorr_public_key().serialize();
    let other = context.random_signer().get_schnorr_public_key().serialize();
    // Only the key of the exercised branch belongs to the signer.
    let (sender, recipient) = if branch == Branch::Left { (signer, other) } else { (other, signer) };
    let args = move || ContractArguments { sender, recipient, hash, timeout: TIMEOUT };
    let asset = AssetId::from_byte_array([1; 32]);
    let program = ContractProgram::new(args()).as_ref().clone();
    let mut tx = FinalTransaction::new();
    tx.set_locktime(LockTime::from_consensus(locktime));
    let path = if branch == Branch::Left { vec!["Left"] } else { vec!["Right", "1"] };
    tx.add_program_input(
        PartialInput::new(UTXO::explicit(OutPoint::default(), Script::new(), 1000, asset)).with_sequence(Sequence(sequence)),
        ProgramInput::new(Box::new(program), ContractWitness::default()),
        Some(ProgramSignature::new("PATH").at_path(path)),
    );
    tx.add_output(PartialOutput::new(Script::new_op_return(b"dest"), 900, asset));
    tx.add_output(PartialOutput::new(Script::new(), 100, asset));
    let mut scenario = Scenario::new(tx);
    let handle = scenario.add::<ContractProgram>("swap").spends(0).bind_arguments(move |a, _| *a = args());
    match branch {
        Branch::Left => {
            handle.spending_path("PATH", ["Left"]);
        }
        Branch::Right => {
            handle.spending_path("PATH", ["Right"]).bind_witness(move |w, _| {
                w.path = simplex::either::Either::Right((preimage, [0u8; 64]));
            });
        }
    }
    scenario
}

/// Specification, computed from the transaction only.
fn rule(case: &FuzzCase<'_>) -> Expect {
    let swap = case.program::<ContractProgram>("swap");
    let args = swap.arguments();
    match swap.witness().path {
        simplex::either::Either::Left(_) => {
            if case.lock_height() >= args.timeout { Expect::Accept } else { Expect::Reject }
        }
        simplex::either::Either::Right((preimage, _)) => {
            if hash_of(&preimage) == args.hash { Expect::Accept } else { Expect::Reject }
        }
    }
}

#[simplex::fuzz]
fn sender_branch_follows_the_rule(context: TestContext<FuzzMode>) {
    context
        .engine(scenario(&context, Branch::Left, TIMEOUT, 0xffff_fffe, hash_of(&PREIMAGE)))
        .mutations(Mutations::default().layout())
        .spec(rule)
        .run();
}

#[simplex::fuzz]
fn recipient_branch_follows_the_rule(context: TestContext<FuzzMode>) {
    context
        .engine(scenario(&context, Branch::Right, 0, 0xffff_fffe, hash_of(&PREIMAGE)))
        .mutations(Mutations::default().layout())
        .spec(rule)
        .run();
}

#[simplex::fuzz]
fn sender_at_exact_timeout_is_accepted(context: TestContext<FuzzMode>) {
    context.engine(scenario(&context, Branch::Left, TIMEOUT, 0xffff_fffe, hash_of(&PREIMAGE))).run();
}

#[simplex::fuzz]
fn sender_after_timeout_is_accepted(context: TestContext<FuzzMode>) {
    context.engine(scenario(&context, Branch::Left, TIMEOUT + 5000, 0xffff_fffe, hash_of(&PREIMAGE))).run();
}

#[simplex::fuzz]
fn sender_one_before_timeout_is_rejected(context: TestContext<FuzzMode>) {
    context
        .engine(scenario(&context, Branch::Left, TIMEOUT - 1, 0xffff_fffe, hash_of(&PREIMAGE)))
        .spec(|_| Expect::Reject)
        .allow_unspendable()
        .run();
}

#[simplex::fuzz]
fn sender_without_locktime_is_rejected(context: TestContext<FuzzMode>) {
    context
        .engine(scenario(&context, Branch::Left, 0, 0xffff_fffe, hash_of(&PREIMAGE)))
        .spec(|_| Expect::Reject)
        .allow_unspendable()
        .run();
}

#[simplex::fuzz]
fn sender_with_final_sequence_is_rejected(context: TestContext<FuzzMode>) {
    // Final sequence disables the lock: effective height is zero.
    context
        .engine(scenario(&context, Branch::Left, TIMEOUT + 5000, 0xffff_ffff, hash_of(&PREIMAGE)))
        .spec(|_| Expect::Reject)
        .allow_unspendable()
        .run();
}

#[simplex::fuzz]
fn sender_with_time_based_lock_is_rejected(context: TestContext<FuzzMode>) {
    // A lock of 500_000_000 or more is a time, not a height.
    context
        .engine(scenario(&context, Branch::Left, 500_000_000, 0xffff_fffe, hash_of(&PREIMAGE)))
        .spec(|_| Expect::Reject)
        .allow_unspendable()
        .run();
}

#[simplex::fuzz]
fn recipient_with_preimage_is_accepted_at_any_time(context: TestContext<FuzzMode>) {
    context.engine(scenario(&context, Branch::Right, 0, 0xffff_ffff, hash_of(&PREIMAGE))).run();
    context.engine(scenario(&context, Branch::Right, TIMEOUT + 1, 0xffff_fffe, hash_of(&PREIMAGE))).run();
}

#[simplex::fuzz]
fn recipient_with_wrong_preimage_is_rejected(context: TestContext<FuzzMode>) {
    for index in [0usize, 31] {
        let mut wrong = PREIMAGE;
        wrong[index] ^= 1;
        context
            .engine(scenario_with(&context, Branch::Right, 0, 0xffff_fffe, hash_of(&PREIMAGE), wrong))
            .spec(|_| Expect::Reject)
            .allow_unspendable()
            .run();
    }
}

#[simplex::fuzz]
fn recipient_with_wrong_hash_first_byte_is_rejected(context: TestContext<FuzzMode>) {
    let mut hash = hash_of(&PREIMAGE);
    hash[0] ^= 1;
    context.engine(scenario(&context, Branch::Right, 0, 0xffff_fffe, hash)).spec(|_| Expect::Reject).allow_unspendable().run();
}

#[simplex::fuzz]
fn recipient_with_wrong_hash_last_byte_is_rejected(context: TestContext<FuzzMode>) {
    let mut hash = hash_of(&PREIMAGE);
    hash[31] ^= 1;
    context.engine(scenario(&context, Branch::Right, 0, 0xffff_fffe, hash)).spec(|_| Expect::Reject).allow_unspendable().run();
}
