use simplex::either::Either;
use simplex::fuzz::{Expect, FuzzCase, Mutations, Scenario};
use simplex::simplicityhl::elements::hashes::sha256;
use simplex::simplicityhl::elements::{AssetId, LockTime, OutPoint, Script, Sequence};
use simplex::transaction::{FinalTransaction, PartialInput, PartialOutput, ProgramInput, ProgramSignature, UTXO};
use simplex::{FuzzMode, TestContext};
use simplex_contract::artifacts::contract::derived_contract::{ContractArguments, ContractWitness};
use simplex_contract::artifacts::contract::ContractProgram;

const TIMEOUT: u32 = 1000;
const PREIMAGE: [u8; 32] = [7; 32];
const NON_FINAL: u32 = 0xffff_fffe;

fn hash_of(data: &[u8; 32]) -> [u8; 32] {
    sha256::Hash::hash(data).to_byte_array()
}

#[derive(Clone, Copy, PartialEq)]
enum Branch {
    Left,
    Right,
}

/// Contract input 0 pays output 0; output 1 is the fee. The signer holds the key that the branch
/// requires (`key_ok`) or, when `key_ok` is false, the key of the other role, with a random key
/// in the required slot.
fn scenario(
    context: &TestContext<FuzzMode>,
    branch: Branch,
    key_ok: bool,
    locktime: u32,
    sequence: u32,
    preimage: [u8; 32],
) -> Scenario {
    let signer = context.get_default_signer().get_schnorr_public_key().serialize();
    let other = context.random_signer().get_schnorr_public_key().serialize();
    let signer_is_sender = (branch == Branch::Left) == key_ok;
    let (sender, recipient) = if signer_is_sender { (signer, other) } else { (other, signer) };
    let hash = hash_of(&PREIMAGE);
    let args = move || ContractArguments { sender, recipient, hash, timeout: TIMEOUT };
    let asset = AssetId::from_byte_array([1; 32]);
    let program = ContractProgram::new(args()).as_ref().clone();
    let (sig_path, witness) = match branch {
        Branch::Left => (
            ProgramSignature::new("PATH").at_path(["Left"]),
            ContractWitness { path: Either::Left([0; 64]) },
        ),
        Branch::Right => (
            ProgramSignature::new("PATH").at_path(["Right", "1"]),
            ContractWitness { path: Either::Right((preimage, [0; 64])) },
        ),
    };
    let mut tx = FinalTransaction::new();
    tx.add_program_input(
        PartialInput::new(UTXO::explicit(OutPoint::default(), Script::new(), 1000, asset))
            .with_sequence(Sequence(sequence)),
        ProgramInput::new(Box::new(program), witness),
        Some(sig_path),
    );
    tx.add_output(PartialOutput::new(Script::new_op_return(b"dest"), 980, asset));
    tx.add_output(PartialOutput::new(Script::new(), 20, asset));
    tx.set_locktime(LockTime::from_consensus(locktime));
    let mut scenario = Scenario::new(tx);
    let b = scenario.add::<ContractProgram>("swap").spends(0).bind_arguments(move |a, _| *a = args());
    match branch {
        Branch::Left => {
            b.spending_path("PATH", ["Left"]);
        }
        Branch::Right => {
            b.spending_path("PATH", ["Right"]).bind_witness(move |w, _| {
                w.path = Either::Right((preimage, [0; 64]));
            });
        }
    }
    scenario
}

/// Specification of the sender branch: the effective lock height must reach TIMEOUT.
fn left_rule(case: &FuzzCase<'_>) -> Expect {
    if case.lock_height() >= TIMEOUT { Expect::Accept } else { Expect::Reject }
}

/// Specification of the recipient branch: only the preimage matters; the lock is irrelevant.
fn right_rule(case: &FuzzCase<'_>) -> Expect {
    let program = case.program::<ContractProgram>("swap");
    let witness = program.witness();
    match witness.path {
        Either::Right((preimage, _)) if hash_of(&preimage) == hash_of(&PREIMAGE) => Expect::Accept,
        _ => Expect::Reject,
    }
}

// ---- sender (Left) branch ----

#[simplex::fuzz]
fn left_follows_the_rule(context: TestContext<FuzzMode>) {
    context
        .engine(scenario(&context, Branch::Left, true, TIMEOUT, NON_FINAL, PREIMAGE))
        .mutations(Mutations::default().layout())
        .spec(left_rule)
        .run();
}

#[simplex::fuzz]
fn left_accepts_exactly_at_timeout(context: TestContext<FuzzMode>) {
    context.engine(scenario(&context, Branch::Left, true, TIMEOUT, NON_FINAL, PREIMAGE)).run();
}

#[simplex::fuzz]
fn left_accepts_above_timeout(context: TestContext<FuzzMode>) {
    context.engine(scenario(&context, Branch::Left, true, TIMEOUT + 1, NON_FINAL, PREIMAGE)).run();
}

#[simplex::fuzz]
fn left_rejects_one_below_timeout(context: TestContext<FuzzMode>) {
    context
        .engine(scenario(&context, Branch::Left, true, TIMEOUT - 1, NON_FINAL, PREIMAGE))
        .spec(|_| Expect::Reject)
        .allow_unspendable()
        .run();
}

#[simplex::fuzz]
fn left_rejects_zero_lock(context: TestContext<FuzzMode>) {
    context
        .engine(scenario(&context, Branch::Left, true, 0, NON_FINAL, PREIMAGE))
        .spec(|_| Expect::Reject)
        .allow_unspendable()
        .run();
}

#[simplex::fuzz]
fn left_rejects_final_sequence(context: TestContext<FuzzMode>) {
    context
        .engine(scenario(&context, Branch::Left, true, TIMEOUT + 5, 0xffff_ffff, PREIMAGE))
        .spec(|_| Expect::Reject)
        .allow_unspendable()
        .run();
}

#[simplex::fuzz]
fn left_rejects_time_based_lock(context: TestContext<FuzzMode>) {
    context
        .engine(scenario(&context, Branch::Left, true, 500_000_000 + TIMEOUT, NON_FINAL, PREIMAGE))
        .spec(|_| Expect::Reject)
        .allow_unspendable()
        .run();
}

#[simplex::fuzz]
fn left_rejects_recipient_key(context: TestContext<FuzzMode>) {
    context
        .engine(scenario(&context, Branch::Left, false, TIMEOUT, NON_FINAL, PREIMAGE))
        .spec(|_| Expect::Reject)
        .allow_unspendable()
        .run();
}

// ---- recipient (Right) branch ----

#[simplex::fuzz]
fn right_follows_the_rule(context: TestContext<FuzzMode>) {
    context
        .engine(scenario(&context, Branch::Right, true, 0, NON_FINAL, PREIMAGE))
        .mutations(Mutations::default().layout())
        .spec(right_rule)
        .run();
}

#[simplex::fuzz]
fn right_accepts_without_lock(context: TestContext<FuzzMode>) {
    context.engine(scenario(&context, Branch::Right, true, 0, 0xffff_ffff, PREIMAGE)).run();
}

#[simplex::fuzz]
fn right_accepts_with_lock_and_before_timeout(context: TestContext<FuzzMode>) {
    context.engine(scenario(&context, Branch::Right, true, TIMEOUT - 1, NON_FINAL, PREIMAGE)).run();
    // after the timeout the recipient can still claim
}

#[simplex::fuzz]
fn right_accepts_after_timeout(context: TestContext<FuzzMode>) {
    context.engine(scenario(&context, Branch::Right, true, TIMEOUT + 10, NON_FINAL, PREIMAGE)).run();
}

#[simplex::fuzz]
fn right_rejects_wrong_preimage_first_byte(context: TestContext<FuzzMode>) {
    let mut bad = PREIMAGE;
    bad[0] ^= 1;
    context
        .engine(scenario(&context, Branch::Right, true, 0, NON_FINAL, bad))
        .spec(|_| Expect::Reject)
        .allow_unspendable()
        .run();
}

#[simplex::fuzz]
fn right_rejects_wrong_preimage_last_byte(context: TestContext<FuzzMode>) {
    let mut bad = PREIMAGE;
    bad[31] ^= 0x80;
    context
        .engine(scenario(&context, Branch::Right, true, TIMEOUT, NON_FINAL, bad))
        .spec(|_| Expect::Reject)
        .allow_unspendable()
        .run();
}

#[simplex::fuzz]
fn right_rejects_zero_preimage(context: TestContext<FuzzMode>) {
    context
        .engine(scenario(&context, Branch::Right, true, 0, NON_FINAL, [0; 32]))
        .spec(|_| Expect::Reject)
        .allow_unspendable()
        .run();
}

#[simplex::fuzz]
fn right_rejects_sender_key(context: TestContext<FuzzMode>) {
    context
        .engine(scenario(&context, Branch::Right, false, TIMEOUT + 10, NON_FINAL, PREIMAGE))
        .spec(|_| Expect::Reject)
        .allow_unspendable()
        .run();
}
