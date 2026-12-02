use simplex::either::Either::Right;
use simplex::fuzz::{Expect, FuzzCase, Mutations, Scenario};
use simplex::simplicityhl::elements::hashes::{Hash, sha256};
use simplex::simplicityhl::elements::{AssetId, LockTime, OutPoint, Script, Sequence};
use simplex::transaction::{FinalTransaction, PartialInput, PartialOutput, ProgramInput, ProgramSignature, UTXO};
use simplex::{FuzzMode, TestContext};
use simplex_contract::artifacts::contract::ContractProgram;
use simplex_contract::artifacts::contract::derived_contract::{ContractArguments, ContractWitness};

const TIMEOUT: u32 = 1000;
const PREIMAGE: [u8; 32] = [7; 32];
const FINAL: u32 = 0xffff_ffff;
const NONFINAL: u32 = 0xffff_fffe;

fn hash_of(data: [u8; 32]) -> [u8; 32] {
    sha256::Hash::hash(&data).to_byte_array()
}

#[derive(Clone, Copy, PartialEq)]
enum Who {
    Sender,
    Recipient,
}

#[derive(Clone, Copy)]
struct Setup {
    /// which of the two contract keys the default signer holds (the other is random)
    signer_is: Who,
    path: &'static str,
    /// preimage put in the witness (Right only)
    preimage: [u8; 32],
    /// preimage the contract's HASH was computed from
    hash_preimage: [u8; 32],
    locktime: u32,
    sequence: u32,
}

fn left(signer_is: Who, locktime: u32, sequence: u32) -> Setup {
    Setup { signer_is, path: "Left", preimage: PREIMAGE, hash_preimage: PREIMAGE, locktime, sequence }
}

fn right(signer_is: Who, preimage: [u8; 32], locktime: u32, sequence: u32) -> Setup {
    Setup { signer_is, path: "Right", preimage, hash_preimage: PREIMAGE, locktime, sequence }
}

fn scenario(context: &TestContext<FuzzMode>, s: Setup) -> Scenario {
    let me = context.get_default_signer().get_schnorr_public_key().serialize();
    let other = context.random_signer().get_schnorr_public_key().serialize();
    let (sender, recipient) = match s.signer_is {
        Who::Sender => (me, other),
        Who::Recipient => (other, me),
    };
    let hash = hash_of(s.hash_preimage);
    let args = move || ContractArguments { sender, recipient, hash, timeout: TIMEOUT };
    let asset = AssetId::from_byte_array([1; 32]);
    let program = ContractProgram::new(args()).as_ref().clone();
    let is_right = s.path == "Right";
    let sig_path = if is_right {
        ProgramSignature::new("PATH").at_path(["Right", "1"])
    } else {
        ProgramSignature::new("PATH").at_path(["Left"])
    };
    let mut tx = FinalTransaction::new();
    tx.set_locktime(LockTime::from_consensus(s.locktime));
    tx.add_program_input(
        PartialInput::new(UTXO::explicit(OutPoint::default(), Script::new(), 1000, asset)).with_sequence(Sequence(s.sequence)),
        ProgramInput::new(Box::new(program), ContractWitness::default()),
        Some(sig_path),
    );
    tx.add_output(PartialOutput::new(Script::new_op_return(b"dest"), 900, asset));
    tx.add_output(PartialOutput::new(Script::new(), 100, asset));
    let mut sc = Scenario::new(tx);
    let preimage = s.preimage;
    sc.add::<ContractProgram>("transfer")
        .spends(0)
        .bind_arguments(move |a, _| *a = args())
        .bind_witness(move |w, _| {
            if is_right {
                w.path = Right((preimage, [0u8; 64]));
            }
        })
        .spending_path("PATH", [s.path]);
    sc
}

fn reject(context: &TestContext<FuzzMode>, s: Setup) {
    context.engine(scenario(context, s)).spec(|_| Expect::Reject).allow_unspendable().run();
}

fn accept(context: &TestContext<FuzzMode>, s: Setup) {
    context.engine(scenario(context, s)).run();
}

// ---------- Left: sender after TIMEOUT ----------

/// Specification: Left is accepted exactly when the effective lock height >= TIMEOUT
/// (the sender signs). Timelock and layout mutations vary the transaction.
fn left_rule(case: &FuzzCase<'_>) -> Expect {
    if case.lock_height() >= TIMEOUT { Expect::Accept } else { Expect::Reject }
}

#[simplex::fuzz]
fn left_follows_the_rule(context: TestContext<FuzzMode>) {
    let s = left(Who::Sender, TIMEOUT, NONFINAL);
    context.engine(scenario(&context, s)).mutations(Mutations::default().layout()).spec(left_rule).run();
}

#[simplex::fuzz]
fn left_follows_the_rule_from_a_low_lock(context: TestContext<FuzzMode>) {
    let s = left(Who::Sender, TIMEOUT - 1, NONFINAL);
    context.engine(scenario(&context, s)).mutations(Mutations::default()).spec(left_rule).allow_unspendable().run();
}

#[simplex::fuzz]
fn left_exactly_at_timeout(context: TestContext<FuzzMode>) {
    accept(&context, left(Who::Sender, TIMEOUT, NONFINAL));
}

#[simplex::fuzz]
fn left_after_timeout_accepted(context: TestContext<FuzzMode>) {
    accept(&context, left(Who::Sender, TIMEOUT + 12345, 0));
    accept(&context, left(Who::Sender, TIMEOUT + 1, NONFINAL));
    accept(&context, left(Who::Sender, 499_999_999, NONFINAL));
}

#[simplex::fuzz]
fn left_one_before_timeout_rejected(context: TestContext<FuzzMode>) {
    reject(&context, left(Who::Sender, TIMEOUT - 1, NONFINAL));
}

#[simplex::fuzz]
fn left_zero_locktime_rejected(context: TestContext<FuzzMode>) {
    reject(&context, left(Who::Sender, 0, NONFINAL));
}

#[simplex::fuzz]
fn left_final_sequence_rejected(context: TestContext<FuzzMode>) {
    reject(&context, left(Who::Sender, TIMEOUT + 5, FINAL));
}

#[simplex::fuzz]
fn left_time_based_locktime_rejected(context: TestContext<FuzzMode>) {
    // 500_000_000 and above is a timestamp, not a height
    reject(&context, left(Who::Sender, 500_000_000, NONFINAL));
    reject(&context, left(Who::Sender, 600_000_000, NONFINAL));
}

#[simplex::fuzz]
fn left_requires_the_sender_key(context: TestContext<FuzzMode>) {
    // the signer holds only the recipient key; the sender key is random
    reject(&context, left(Who::Recipient, TIMEOUT + 1, NONFINAL));
}

// ---------- Right: recipient with the preimage, any time ----------

#[simplex::fuzz]
fn right_with_preimage_any_time(context: TestContext<FuzzMode>) {
    accept(&context, right(Who::Recipient, PREIMAGE, 0, FINAL));
    accept(&context, right(Who::Recipient, PREIMAGE, 0, NONFINAL));
    accept(&context, right(Who::Recipient, PREIMAGE, TIMEOUT - 1, NONFINAL));
    accept(&context, right(Who::Recipient, PREIMAGE, TIMEOUT, NONFINAL));
    accept(&context, right(Who::Recipient, PREIMAGE, 600_000_000, NONFINAL));
}

#[simplex::fuzz]
fn right_follows_the_rule_under_mutations(context: TestContext<FuzzMode>) {
    // The timelock is irrelevant for Right: always accepted.
    let s = right(Who::Recipient, PREIMAGE, 0, FINAL);
    context.engine(scenario(&context, s)).mutations(Mutations::default().layout()).spec(|_| Expect::Accept).run();
}

#[simplex::fuzz]
fn right_wrong_preimage_rejected(context: TestContext<FuzzMode>) {
    let mut first = PREIMAGE;
    first[0] ^= 1;
    let mut last = PREIMAGE;
    last[31] ^= 1;
    for p in [[0u8; 32], first, last, [8u8; 32]] {
        reject(&context, right(Who::Recipient, p, TIMEOUT + 1, NONFINAL));
        reject(&context, right(Who::Recipient, p, 0, FINAL));
    }
}

#[simplex::fuzz]
fn right_requires_the_recipient_key(context: TestContext<FuzzMode>) {
    // signer holds only the sender key; the recipient key is random
    reject(&context, right(Who::Sender, PREIMAGE, TIMEOUT + 1, NONFINAL));
    reject(&context, right(Who::Sender, PREIMAGE, 0, FINAL));
}

#[simplex::fuzz]
fn right_preimage_hashes_the_raw_32_bytes(context: TestContext<FuzzMode>) {
    // a HASH of the preimage's own hash must not match the preimage
    let mut s = right(Who::Recipient, PREIMAGE, 0, FINAL);
    s.hash_preimage = hash_of(PREIMAGE);
    reject(&context, s);
}
