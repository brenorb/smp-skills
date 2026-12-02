use simplex::fuzz::{Expect, FuzzCase, Mutations, Scenario};
use simplex::simplicityhl::elements::hashes::{Hash as _, sha256};
use simplex::simplicityhl::elements::{AssetId, OutPoint, Script, Sequence};
use simplex::transaction::{FinalTransaction, PartialInput, PartialOutput, ProgramInput, ProgramSignature, UTXO};
use simplex::{FuzzMode, TestContext};
use simplex_contract::artifacts::contract::ContractProgram;
use simplex_contract::artifacts::contract::derived_contract::{ContractArguments, ContractWitness};

const DELAY: u16 = 10;
const AMOUNT: u64 = 1000;
const FEE: u64 = 20;
const FINAL: u32 = 0xffff_fffe;

#[derive(Clone, Copy, PartialEq)]
enum Path {
    Heir,
    Cold,
    Hot,
}

impl Path {
    fn branch(self) -> Vec<&'static str> {
        match self {
            Path::Heir => vec!["Left"],
            Path::Cold => vec!["Right", "Left"],
            Path::Hot => vec!["Right", "Right"],
        }
    }
}

/// Output layout of the starting transaction (mutations may then change it).
#[derive(Clone, Copy)]
enum Outs {
    /// out0 = vault script (set by `locks` on the hot path), out1 = fee.
    Good,
    /// out0 = vault, out1 = payment (not a fee).
    SecondNotFee,
    /// out0 = foreign script, out1 = fee.
    FirstForeign,
    /// out0 = vault, out1 = fee, out2 = payment.
    Three,
    /// out0 = vault only.
    One,
    /// out0 = vault, out1 = fee, out2 = fee.
    ThreeFees,
    /// out0 = fee, out1 = vault.
    Swapped,
}

fn foreign() -> Script {
    Script::new_op_return(b"elsewhere")
}

fn empty_hash() -> [u8; 32] {
    sha256::Hash::hash(&[]).to_byte_array()
}

fn scenario(context: &TestContext<FuzzMode>, path: Path, sequence: u32, outs: Outs) -> Scenario {
    // The signer holds only the key of the branch under test; the others are random.
    let signer = context.get_default_signer().get_schnorr_public_key().serialize();
    let other = || context.random_signer().get_schnorr_public_key().serialize();
    let (heir, cold, hot) = match path {
        Path::Heir => (signer, other(), other()),
        Path::Cold => (other(), signer, other()),
        Path::Hot => (other(), other(), signer),
    };
    let args = move || ContractArguments { heir, cold, hot, delay: DELAY };
    let asset = AssetId::from_byte_array([1; 32]);
    let program = ContractProgram::new(args()).as_ref().clone();
    let mut tx = FinalTransaction::new();
    tx.add_program_input(
        PartialInput::new(UTXO::explicit(OutPoint::default(), Script::new(), AMOUNT, asset)).with_sequence(Sequence(sequence)),
        ProgramInput::new(Box::new(program), ContractWitness::default()),
        Some(ProgramSignature::new("PATH").at_path(path.branch())),
    );
    let pay = |v: u64| PartialOutput::new(foreign(), v, asset);
    let fee = |v: u64| PartialOutput::new(Script::new(), v, asset);
    let vault = |v: u64| PartialOutput::new(Script::new(), v, asset);
    match outs {
        Outs::Good => {
            tx.add_output(vault(AMOUNT - FEE));
            tx.add_output(fee(FEE));
        }
        Outs::SecondNotFee => {
            tx.add_output(vault(AMOUNT - FEE));
            tx.add_output(pay(FEE));
        }
        Outs::FirstForeign => {
            tx.add_output(pay(AMOUNT - FEE));
            tx.add_output(fee(FEE));
        }
        Outs::Three => {
            tx.add_output(vault(AMOUNT - FEE - 5));
            tx.add_output(fee(FEE));
            tx.add_output(pay(5));
        }
        Outs::One => {
            tx.add_output(vault(AMOUNT));
        }
        Outs::ThreeFees => {
            tx.add_output(vault(AMOUNT - FEE - 5));
            tx.add_output(fee(FEE));
            tx.add_output(fee(5));
        }
        Outs::Swapped => {
            tx.add_output(fee(FEE));
            tx.add_output(vault(AMOUNT - FEE));
        }
    }
    let mut scenario = Scenario::new(tx);
    let mut builder = scenario.add::<ContractProgram>("vault").spends(0).bind_arguments(move |a, _| *a = args());
    // Only the hot branch constrains the outputs, and only when the layout is the valid one.
    if path == Path::Hot && matches!(outs, Outs::Good) {
        builder = builder.locks(0);
    }
    builder.spending_path("PATH", path.branch());
    scenario
}

/// Relative block delay: disable flag (bit 31) clear, type flag (bit 22) clear, 16-bit value >= DELAY.
fn sequence_ok(seq: u32) -> bool {
    seq & (1 << 31) == 0 && seq & (1 << 22) == 0 && (seq & 0xffff) as u16 >= DELAY
}

fn heir_rule(case: &FuzzCase<'_>) -> Expect {
    let i = case.program::<ContractProgram>("vault").inputs()[0];
    if sequence_ok(case.input_sequence(i).0) { Expect::Accept } else { Expect::Reject }
}

fn cold_rule(_: &FuzzCase<'_>) -> Expect {
    Expect::Accept
}

fn hot_rule(case: &FuzzCase<'_>) -> Expect {
    let i = case.program::<ContractProgram>("vault").inputs()[0];
    let ok = case.transaction().outputs().len() == 2
        && case.output_script_hash(0) == case.input_script_hash(i)
        && case.output_script_hash(1) == empty_hash();
    if ok { Expect::Accept } else { Expect::Reject }
}

fn mutations() -> Mutations {
    Mutations::default().layout()
}

const SEQUENCES: [u32; 14] = [
    0,
    1,
    DELAY as u32 - 1,
    DELAY as u32,
    DELAY as u32 + 1,
    0xffff,
    0x0001_0000 | DELAY as u32,
    0x003f_0000 | (DELAY as u32 - 1),
    (1 << 22) | DELAY as u32,
    (1 << 22) | 0xffff,
    (1 << 31) | DELAY as u32,
    (1 << 31) | 0xffff,
    FINAL,
    0xffff_ffff,
];

const ALL_OUTS: [Outs; 7] =
    [Outs::Good, Outs::SecondNotFee, Outs::FirstForeign, Outs::Three, Outs::One, Outs::ThreeFees, Outs::Swapped];

fn run(
    context: &TestContext<FuzzMode>,
    path: Path,
    seq: u32,
    outs: Outs,
    rule: fn(&FuzzCase<'_>) -> Expect,
) {
    context.engine(scenario(context, path, seq, outs)).mutations(mutations()).spec(rule).allow_unspendable().run();
}

// ---------------------------------------------------------------- heir

#[simplex::fuzz]
fn heir_follows_the_rule(context: TestContext<FuzzMode>) {
    context
        .engine(scenario(&context, Path::Heir, DELAY as u32, Outs::Good))
        .mutations(mutations())
        .spec(heir_rule)
        .run();
}

#[simplex::fuzz]
fn heir_exact_delay_is_accepted(context: TestContext<FuzzMode>) {
    // The exact boundary: the unmutated case must be accepted, so something is accepted.
    context.engine(scenario(&context, Path::Heir, DELAY as u32, Outs::Good)).spec(heir_rule).run();
}

#[simplex::fuzz]
fn heir_sequence_boundaries(context: TestContext<FuzzMode>) {
    for seq in SEQUENCES {
        run(&context, Path::Heir, seq, Outs::Good, heir_rule);
    }
}

#[simplex::fuzz]
fn heir_below_delay_is_rejected(context: TestContext<FuzzMode>) {
    // Mutations keep the sequence (the rule is evaluated on the mutated case), so no spend is
    // accepted unless the mutated sequence satisfies the rule.
    for seq in [0, 1, DELAY as u32 - 1, (1 << 22) | DELAY as u32, (1 << 31) | DELAY as u32, 0xffff_ffff] {
        run(&context, Path::Heir, seq, Outs::Good, heir_rule);
    }
}

#[simplex::fuzz]
fn heir_ignores_outputs(context: TestContext<FuzzMode>) {
    for outs in ALL_OUTS {
        run(&context, Path::Heir, DELAY as u32, outs, heir_rule);
        run(&context, Path::Heir, 0xffff, outs, heir_rule);
    }
}

// ---------------------------------------------------------------- cold

#[simplex::fuzz]
fn cold_always_accepted(context: TestContext<FuzzMode>) {
    context
        .engine(scenario(&context, Path::Cold, FINAL, Outs::Good))
        .mutations(mutations())
        .spec(cold_rule)
        .run();
}

#[simplex::fuzz]
fn cold_ignores_sequence_and_outputs(context: TestContext<FuzzMode>) {
    for seq in SEQUENCES {
        for outs in ALL_OUTS {
            run(&context, Path::Cold, seq, outs, cold_rule);
        }
    }
}

// ---------------------------------------------------------------- hot

#[simplex::fuzz]
fn hot_follows_the_rule(context: TestContext<FuzzMode>) {
    context
        .engine(scenario(&context, Path::Hot, FINAL, Outs::Good))
        .mutations(mutations())
        .spec(hot_rule)
        .run();
}

#[simplex::fuzz]
fn hot_valid_layout_is_accepted(context: TestContext<FuzzMode>) {
    context.engine(scenario(&context, Path::Hot, FINAL, Outs::Good)).run();
}

#[simplex::fuzz]
fn hot_ignores_sequence(context: TestContext<FuzzMode>) {
    for seq in SEQUENCES {
        run(&context, Path::Hot, seq, Outs::Good, hot_rule);
    }
}

#[simplex::fuzz]
fn hot_bad_layouts(context: TestContext<FuzzMode>) {
    for outs in ALL_OUTS {
        run(&context, Path::Hot, FINAL, outs, hot_rule);
    }
}
