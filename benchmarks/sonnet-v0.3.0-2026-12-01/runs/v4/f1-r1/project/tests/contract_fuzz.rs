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

fn hash_of(data: &[u8; 32]) -> [u8; 32] {
    sha256::Hash::hash(data).to_byte_array()
}

#[derive(Clone, Copy, PartialEq)]
enum Signer {
    /// the signing key is the sender's (recipient is a random key)
    Sender,
    /// the signing key is the recipient's (sender is a random key)
    Recipient,
    /// neither configured key signs
    Neither,
}

#[derive(Clone, Copy)]
struct Setup {
    left: bool,
    signer: Signer,
    locktime: u32,
    sequence: u32,
    preimage: [u8; 32],
}

fn scenario(context: &TestContext<FuzzMode>, s: Setup) -> Scenario {
    let me = context.get_default_signer().get_schnorr_public_key().serialize();
    let other1 = context.random_signer().get_schnorr_public_key().serialize();
    let other2 = context.random_signer().get_schnorr_public_key().serialize();
    let (sender, recipient) = match s.signer {
        Signer::Sender => (me, other1),
        Signer::Recipient => (other1, me),
        Signer::Neither => (other1, other2),
    };
    let args = move || ContractArguments {
        sender,
        recipient,
        hash: hash_of(&PREIMAGE),
        timeout: TIMEOUT,
    };
    let asset = AssetId::from_byte_array([1; 32]);
    let program = ContractProgram::new(args()).as_ref().clone();

    let mut witness = ContractWitness::default();
    let sig_path;
    if s.left {
        witness.path = Either::Left([0u8; 64]);
        sig_path = ProgramSignature::new("PATH").at_path(["Left"]);
    } else {
        witness.path = Either::Right((s.preimage, [0u8; 64]));
        sig_path = ProgramSignature::new("PATH").at_path(["Right", "1"]);
    }

    let mut tx = FinalTransaction::new();
    tx.set_locktime(LockTime::from_consensus(s.locktime));
    tx.add_program_input(
        PartialInput::new(UTXO::explicit(OutPoint::default(), Script::new(), 1000, asset))
            .with_sequence(Sequence::from_consensus(s.sequence)),
        ProgramInput::new(Box::new(program), witness),
        Some(sig_path),
    );
    tx.add_output(PartialOutput::new(Script::new(), 1000, asset));
    let mut sc = Scenario::new(tx);
    let branch = if s.left { "Left" } else { "Right" };
    let preimage = s.preimage;
    let left = s.left;
    sc.add::<ContractProgram>("c")
        .spends(0)
        .spending_path("PATH", [branch])
        .bind_arguments(move |a, _| *a = args())
        .bind_witness(move |w, _| {
            if !left {
                if let Either::Right((p, _)) = &mut w.path {
                    *p = preimage;
                }
            }
        });
    sc
}

fn setup(left: bool, signer: Signer, locktime: u32) -> Setup {
    Setup { left, signer, locktime, sequence: 0xffff_fffe, preimage: PREIMAGE }
}

/// The specification, computed from the transaction.
fn rule(case: &FuzzCase<'_>) -> Expect {
    let c = case.program::<ContractProgram>("c");
    let w = c.witness();
    let ok = match &w.path {
        Either::Left(_) => case.lock_height() >= TIMEOUT,
        Either::Right((preimage, _)) => hash_of(preimage) == hash_of(&PREIMAGE),
    };
    if ok { Expect::Accept } else { Expect::Reject }
}

// ---------- Left (sender, timeout) ----------

#[simplex::fuzz]
fn left_follows_the_rule(context: TestContext<FuzzMode>) {
    let sc = scenario(&context, setup(true, Signer::Sender, TIMEOUT));
    context.engine(sc).mutations(Mutations::default()).spec(rule).run();
}

#[simplex::fuzz]
fn left_at_exact_timeout_accepted(context: TestContext<FuzzMode>) {
    context.engine(scenario(&context, setup(true, Signer::Sender, TIMEOUT))).run();
}

#[simplex::fuzz]
fn left_after_timeout_accepted(context: TestContext<FuzzMode>) {
    context.engine(scenario(&context, setup(true, Signer::Sender, TIMEOUT + 12345))).run();
    context.engine(scenario(&context, setup(true, Signer::Sender, 499_999_999))).run();
}

#[simplex::fuzz]
fn left_one_before_timeout_rejected(context: TestContext<FuzzMode>) {
    context
        .engine(scenario(&context, setup(true, Signer::Sender, TIMEOUT - 1)))
        .spec(|_| Expect::Reject)
        .allow_unspendable()
        .run();
}

#[simplex::fuzz]
fn left_zero_locktime_rejected(context: TestContext<FuzzMode>) {
    context
        .engine(scenario(&context, setup(true, Signer::Sender, 0)))
        .spec(|_| Expect::Reject)
        .allow_unspendable()
        .run();
}

#[simplex::fuzz]
fn left_final_sequence_rejected(context: TestContext<FuzzMode>) {
    let mut s = setup(true, Signer::Sender, TIMEOUT + 5);
    s.sequence = 0xffff_ffff;
    context.engine(scenario(&context, s)).spec(|_| Expect::Reject).allow_unspendable().run();
}

#[simplex::fuzz]
fn left_time_based_lock_rejected(context: TestContext<FuzzMode>) {
    // locktime >= 500_000_000 is a timestamp, not a height
    context
        .engine(scenario(&context, setup(true, Signer::Sender, 500_000_000)))
        .spec(|_| Expect::Reject)
        .allow_unspendable()
        .run();
    context
        .engine(scenario(&context, setup(true, Signer::Sender, 1_900_000_000)))
        .spec(|_| Expect::Reject)
        .allow_unspendable()
        .run();
}

#[simplex::fuzz]
fn left_recipient_key_cannot_sign(context: TestContext<FuzzMode>) {
    context
        .engine(scenario(&context, setup(true, Signer::Recipient, TIMEOUT + 1)))
        .spec(|_| Expect::Reject)
        .allow_unspendable()
        .run();
}

#[simplex::fuzz]
fn left_unrelated_key_cannot_sign(context: TestContext<FuzzMode>) {
    context
        .engine(scenario(&context, setup(true, Signer::Neither, TIMEOUT + 1)))
        .spec(|_| Expect::Reject)
        .allow_unspendable()
        .run();
}

// ---------- Right (preimage, recipient, any time) ----------

#[simplex::fuzz]
fn right_follows_the_rule(context: TestContext<FuzzMode>) {
    let sc = scenario(&context, setup(false, Signer::Recipient, 0));
    context.engine(sc).mutations(Mutations::default()).spec(rule).run();
}

#[simplex::fuzz]
fn right_accepted_without_any_lock(context: TestContext<FuzzMode>) {
    let mut s = setup(false, Signer::Recipient, 0);
    s.sequence = 0xffff_ffff;
    context.engine(scenario(&context, s)).run();
}

#[simplex::fuzz]
fn right_accepted_before_timeout(context: TestContext<FuzzMode>) {
    context.engine(scenario(&context, setup(false, Signer::Recipient, TIMEOUT - 1))).run();
}

#[simplex::fuzz]
fn right_accepted_after_timeout(context: TestContext<FuzzMode>) {
    context.engine(scenario(&context, setup(false, Signer::Recipient, TIMEOUT))).run();
    context.engine(scenario(&context, setup(false, Signer::Recipient, 1_900_000_000))).run();
}

#[simplex::fuzz]
fn right_wrong_preimage_rejected(context: TestContext<FuzzMode>) {
    let mut first = PREIMAGE;
    first[0] ^= 1;
    let mut last = PREIMAGE;
    last[31] ^= 1;
    for p in [first, last, [0u8; 32], [7u8; 32].map(|b| b.wrapping_add(1))] {
        let mut s = setup(false, Signer::Recipient, TIMEOUT + 1);
        s.preimage = p;
        context.engine(scenario(&context, s)).spec(|_| Expect::Reject).allow_unspendable().run();
    }
}

#[simplex::fuzz]
fn right_sender_key_cannot_sign(context: TestContext<FuzzMode>) {
    context
        .engine(scenario(&context, setup(false, Signer::Sender, TIMEOUT + 1)))
        .spec(|_| Expect::Reject)
        .allow_unspendable()
        .run();
}

#[simplex::fuzz]
fn right_unrelated_key_cannot_sign(context: TestContext<FuzzMode>) {
    context
        .engine(scenario(&context, setup(false, Signer::Neither, TIMEOUT + 1)))
        .spec(|_| Expect::Reject)
        .allow_unspendable()
        .run();
}
