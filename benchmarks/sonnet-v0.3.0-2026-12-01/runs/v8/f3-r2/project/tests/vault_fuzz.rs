use simplex::fuzz::{Expect, FuzzCase, Mutations, Scenario};
use simplex::simplicityhl::elements::{AssetId, OutPoint, Script, Sequence};
use simplex::transaction::{FinalTransaction, PartialInput, PartialOutput, ProgramInput, ProgramSignature, UTXO};
use simplex::{FuzzMode, TestContext};
use simplex_contract::artifacts::contract::ContractProgram;
use simplex_contract::artifacts::contract::derived_contract::{ContractArguments, ContractWitness};

const DELAY: u16 = 100;
const DISABLE: u32 = 1 << 31;
const TIME: u32 = 1 << 22;

#[derive(Clone, Copy, PartialEq)]
enum Path {
    Heir,
    Cold,
    Hot,
}

#[derive(Clone, Copy)]
struct Opts {
    path: Path,
    seq: u32,
    /// the branch's own key is the signer's key
    key_ok: bool,
    out0_vault: bool,
    out1_fee: bool,
    extra_output: bool,
}

impl Opts {
    fn new(path: Path) -> Self {
        Opts { path, seq: DELAY as u32, key_ok: true, out0_vault: true, out1_fee: true, extra_output: false }
    }
    fn seq(mut self, seq: u32) -> Self {
        self.seq = seq;
        self
    }
    fn wrong_key(mut self) -> Self {
        self.key_ok = false;
        self
    }
}

fn scenario(context: &TestContext<FuzzMode>, o: Opts) -> Scenario {
    let me = context.get_default_signer().get_schnorr_public_key().serialize();
    let r = |_: usize| context.random_signer().get_schnorr_public_key().serialize();
    let (mut heir, mut cold, mut hot) = (r(0), r(1), r(2));
    match o.path {
        Path::Heir if o.key_ok => heir = me,
        Path::Cold if o.key_ok => cold = me,
        Path::Hot if o.key_ok => hot = me,
        // wrong key: the signer owns the other two keys
        Path::Heir => {
            cold = me;
            hot = me;
        }
        Path::Cold => {
            heir = me;
            hot = me;
        }
        Path::Hot => {
            heir = me;
            cold = me;
        }
    }
    let args = move || ContractArguments { heir, cold, hot, delay: DELAY };
    let asset = AssetId::from_byte_array([1; 32]);
    let program = ContractProgram::new(args()).as_ref().clone();
    let (sig_path, branch): (Vec<&str>, Vec<&str>) = match o.path {
        Path::Heir => (vec!["Left"], vec!["Left"]),
        Path::Cold => (vec!["Right", "Left"], vec!["Right", "Left"]),
        Path::Hot => (vec!["Right", "Right"], vec!["Right", "Right"]),
    };
    let mut tx = FinalTransaction::new();
    tx.add_program_input(
        PartialInput::new(UTXO::explicit(OutPoint::default(), Script::new(), 1000, asset)).with_sequence(Sequence(o.seq)),
        ProgramInput::new(Box::new(program), ContractWitness::default()),
        Some(ProgramSignature::new("PATH").at_path(sig_path)),
    );
    let other = Script::new_op_return(b"other");
    tx.add_output(PartialOutput::new(if o.out0_vault { Script::new() } else { other.clone() }, 990, asset));
    tx.add_output(PartialOutput::new(if o.out1_fee { Script::new() } else { other.clone() }, 10, asset));
    if o.extra_output {
        tx.add_output(PartialOutput::new(Script::new(), 0, asset));
    }
    let mut scenario = Scenario::new(tx);
    let b = scenario.add::<ContractProgram>("vault");
    let b = b.spends(0);
    // locks* writes the vault script into output 0, so skip it to test a foreign output 0
    let b = if !o.out0_vault {
        b
    } else if o.path == Path::Hot {
        b.locks(0)
    } else {
        b.locks_unchecked(0)
    };
    b.spending_path("PATH", branch).bind_arguments(move |a, _| *a = args());
    scenario
}

/// The specification, computed from the transaction.
fn rule(path: Path) -> impl Fn(&FuzzCase<'_>) -> Expect {
    move |case| {
        let vault = case.program::<ContractProgram>("vault");
        let i = vault.inputs()[0];
        let ok = match path {
            Path::Cold => true,
            Path::Heir => {
                // the framework builds version-2 transactions and never changes the version
                let seq = case.input_sequence(i).0;
                seq & (DISABLE | TIME) == 0 && (seq & 0xffff) >= DELAY as u32
            }
            Path::Hot => {
                let tx = case.transaction();
                tx.outputs().len() == 2
                    && case.output_script_hash(0) == vault.script_hash()
                    && tx.outputs()[1].script_pubkey.is_empty()
            }
        };
        if ok { Expect::Accept } else { Expect::Reject }
    }
}

fn run(context: &TestContext<FuzzMode>, o: Opts) {
    context.engine(scenario(context, o)).mutations(Mutations::default().layout()).spec(rule(o.path)).allow_unspendable().run();
}

fn run_expect(context: &TestContext<FuzzMode>, o: Opts, e: Expect) {
    let e2 = e.clone();
    context.engine(scenario(context, o)).spec(move |_| e2.clone()).allow_unspendable().run();
}

// ---- spec-driven fuzzing per branch -------------------------------------------------

#[simplex::fuzz]
fn heir_follows_the_rule(context: TestContext<FuzzMode>) {
    run(&context, Opts::new(Path::Heir));
}

#[simplex::fuzz]
fn cold_follows_the_rule(context: TestContext<FuzzMode>) {
    run(&context, Opts::new(Path::Cold));
}

#[simplex::fuzz]
fn hot_follows_the_rule(context: TestContext<FuzzMode>) {
    run(&context, Opts::new(Path::Hot));
}

// ---- heir delay boundaries ----------------------------------------------------------

#[simplex::fuzz]
fn heir_exact_delay_accepted(context: TestContext<FuzzMode>) {
    run_expect(&context, Opts::new(Path::Heir).seq(DELAY as u32), Expect::Accept);
}

#[simplex::fuzz]
fn heir_large_delay_accepted(context: TestContext<FuzzMode>) {
    run_expect(&context, Opts::new(Path::Heir).seq(0xffff), Expect::Accept);
    run_expect(&context, Opts::new(Path::Heir).seq((1 << 16) | DELAY as u32), Expect::Accept);
}

#[simplex::fuzz]
fn heir_one_short_rejected(context: TestContext<FuzzMode>) {
    run_expect(&context, Opts::new(Path::Heir).seq(DELAY as u32 - 1), Expect::Reject);
    run_expect(&context, Opts::new(Path::Heir).seq(0), Expect::Reject);
    run_expect(&context, Opts::new(Path::Heir).seq((1 << 16) | (DELAY as u32 - 1)), Expect::Reject);
}

#[simplex::fuzz]
fn heir_time_unit_rejected(context: TestContext<FuzzMode>) {
    run_expect(&context, Opts::new(Path::Heir).seq(TIME | DELAY as u32), Expect::Reject);
    run_expect(&context, Opts::new(Path::Heir).seq(TIME | 0xffff), Expect::Reject);
}

#[simplex::fuzz]
fn heir_disable_flag_rejected(context: TestContext<FuzzMode>) {
    run_expect(&context, Opts::new(Path::Heir).seq(DISABLE | DELAY as u32), Expect::Reject);
    run_expect(&context, Opts::new(Path::Heir).seq(0xffff_ffff), Expect::Reject);
    run_expect(&context, Opts::new(Path::Heir).seq(DISABLE | TIME | 0xffff), Expect::Reject);
}

#[simplex::fuzz]
fn heir_wrong_key_rejected(context: TestContext<FuzzMode>) {
    run_expect(&context, Opts::new(Path::Heir).wrong_key(), Expect::Reject);
}

// ---- cold ---------------------------------------------------------------------------

#[simplex::fuzz]
fn cold_needs_no_other_condition(context: TestContext<FuzzMode>) {
    // no delay, disabled sequence, wrong outputs
    let mut o = Opts::new(Path::Cold).seq(0xffff_ffff);
    o.out0_vault = false;
    o.out1_fee = false;
    run_expect(&context, o, Expect::Accept);
    run_expect(&context, Opts::new(Path::Cold).seq(0), Expect::Accept);
}

#[simplex::fuzz]
fn cold_wrong_key_rejected(context: TestContext<FuzzMode>) {
    run_expect(&context, Opts::new(Path::Cold).wrong_key(), Expect::Reject);
}

// ---- hot ----------------------------------------------------------------------------

#[simplex::fuzz]
fn hot_exact_covenant_accepted(context: TestContext<FuzzMode>) {
    // sequence is irrelevant for the hot key
    run_expect(&context, Opts::new(Path::Hot).seq(0), Expect::Accept);
    run_expect(&context, Opts::new(Path::Hot).seq(0xffff_ffff), Expect::Accept);
}

#[simplex::fuzz]
fn hot_wrong_script_rejected(context: TestContext<FuzzMode>) {
    let mut o = Opts::new(Path::Hot);
    o.out0_vault = false;
    run_expect(&context, o, Expect::Reject);
}

#[simplex::fuzz]
fn hot_second_output_must_be_fee(context: TestContext<FuzzMode>) {
    let mut o = Opts::new(Path::Hot);
    o.out1_fee = false;
    run_expect(&context, o, Expect::Reject);
}

#[simplex::fuzz]
fn hot_exactly_two_outputs(context: TestContext<FuzzMode>) {
    let mut o = Opts::new(Path::Hot);
    o.extra_output = true;
    run_expect(&context, o, Expect::Reject);
}

#[simplex::fuzz]
fn hot_wrong_key_rejected(context: TestContext<FuzzMode>) {
    run_expect(&context, Opts::new(Path::Hot).wrong_key(), Expect::Reject);
}
