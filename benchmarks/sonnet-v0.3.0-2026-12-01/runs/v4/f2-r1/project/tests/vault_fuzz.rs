use simplex::fuzz::{Expect, FuzzCase, Mutations, Scenario};
use simplex::simplicityhl::elements::hashes::sha256;
use simplex::simplicityhl::elements::{AssetId, OutPoint, Script};
use simplex::transaction::{FinalTransaction, PartialInput, PartialOutput, ProgramInput, UTXO};
use simplex::{FuzzMode, TestContext};
use simplex_contract::artifacts::contract::ContractProgram;
use simplex_contract::artifacts::contract::derived_contract::{ContractArguments, ContractWitness};

const AMOUNT: u64 = 1000;

fn dest_script() -> Script {
    Script::new_op_return(b"dest")
}

fn hash_of(script: &Script) -> [u8; 32] {
    sha256::Hash::hash(script.as_bytes()).to_byte_array()
}

#[derive(Clone)]
struct Setup {
    /// Parameter DEST given to the contract.
    dest: [u8; 32],
    /// Script, asset and amount that output 0 really pays.
    out_script: Script,
    out_asset: [u8; 32],
    out_amount: u64,
    /// Index of the vault among the inputs (0 or 1).
    vault_index: usize,
}

impl Setup {
    fn good() -> Self {
        Setup {
            dest: hash_of(&dest_script()),
            out_script: dest_script(),
            out_asset: [1; 32],
            out_amount: AMOUNT,
            vault_index: 0,
        }
    }
}

/// Inputs: the vault (AMOUNT of asset 1) and a plain input of the same
/// asset and amount (so swapping them changes only the position).
/// Outputs: 0 pays the destination, 1 takes the rest of asset 1 as a fee.
fn scenario(context: &TestContext<FuzzMode>, s: &Setup) -> Scenario {
    let _ = context;
    let asset = AssetId::from_byte_array([1; 32]);
    let dest = s.dest;
    let args = move || ContractArguments { dest };
    let program = ContractProgram::new(args()).as_ref().clone();

    let mut tx = FinalTransaction::new();
    let vault_in = PartialInput::new(UTXO::explicit(
        OutPoint { vout: s.vault_index as u32, ..OutPoint::default() },
        Script::new(),
        AMOUNT,
        asset,
    ));
    let plain_in = PartialInput::new(UTXO::explicit(
        OutPoint { vout: 1 - s.vault_index as u32, ..OutPoint::default() },
        Script::new(),
        AMOUNT,
        asset,
    ));
    let vault_pi = ProgramInput::new(Box::new(program), ContractWitness::default());
    if s.vault_index == 0 {
        tx.add_program_input(vault_in, vault_pi, None);
        tx.add_input(plain_in, None);
    } else {
        tx.add_input(plain_in, None);
        tx.add_program_input(vault_in, vault_pi, None);
    }
    let out_asset = AssetId::from_byte_array(s.out_asset);
    tx.add_output(PartialOutput::new(s.out_script.clone(), s.out_amount, out_asset));
    // Balance: total in = 2 * AMOUNT of asset 1.
    if s.out_asset == [1; 32] {
        tx.add_output(PartialOutput::new(Script::new(), 2 * AMOUNT - s.out_amount, asset));
    } else {
        tx.add_output(PartialOutput::new(Script::new(), 2 * AMOUNT, asset));
    }
    let mut scenario = Scenario::new(tx);
    scenario
        .add::<ContractProgram>("vault")
        .spends(s.vault_index)
        .bind_arguments(move |a, _| *a = args());
    scenario
}

/// The specification, computed from the transaction.
fn rule(case: &FuzzCase<'_>) -> Expect {
    let vault = case.program::<ContractProgram>("vault");
    let i = vault.inputs()[0];
    let ok = i == 0
        && case.output_script_hash(0) == vault.arguments().dest
        && case.output_asset(0) == case.input_asset(0)
        && case.output_amount(0) == case.input_amount(0);
    if ok { Expect::Accept } else { Expect::Reject }
}

#[simplex::fuzz]
fn follows_the_rule_with_mutations(context: TestContext<FuzzMode>) {
    context
        .engine(scenario(&context, &Setup::good()))
        .mutations(Mutations::default().layout())
        .spec(rule)
        .run();
}

#[simplex::fuzz]
fn follows_the_rule_when_vault_is_second(context: TestContext<FuzzMode>) {
    let s = Setup { vault_index: 1, ..Setup::good() };
    context
        .engine(scenario(&context, &s))
        .mutations(Mutations::default().layout())
        .spec(rule)
        .allow_unspendable()
        .run();
}

#[simplex::fuzz]
fn exact_spend_is_accepted(context: TestContext<FuzzMode>) {
    context.engine(scenario(&context, &Setup::good())).run();
}

#[simplex::fuzz]
fn vault_at_index_one_is_rejected(context: TestContext<FuzzMode>) {
    let s = Setup { vault_index: 1, ..Setup::good() };
    context.engine(scenario(&context, &s)).spec(|_| Expect::Reject).allow_unspendable().run();
}

#[simplex::fuzz]
fn amount_one_less_is_rejected(context: TestContext<FuzzMode>) {
    let s = Setup { out_amount: AMOUNT - 1, ..Setup::good() };
    context.engine(scenario(&context, &s)).spec(|_| Expect::Reject).allow_unspendable().run();
}

#[simplex::fuzz]
fn amount_one_more_is_rejected(context: TestContext<FuzzMode>) {
    let s = Setup { out_amount: AMOUNT + 1, ..Setup::good() };
    context.engine(scenario(&context, &s)).spec(|_| Expect::Reject).allow_unspendable().run();
}

#[simplex::fuzz]
fn other_asset_is_rejected(context: TestContext<FuzzMode>) {
    let s = Setup { out_asset: [2; 32], ..Setup::good() };
    context.engine(scenario(&context, &s)).spec(|_| Expect::Reject).allow_unspendable().run();
}

#[simplex::fuzz]
fn asset_differing_in_one_byte_is_rejected(context: TestContext<FuzzMode>) {
    for pos in [0usize, 31] {
        let mut a = [1u8; 32];
        a[pos] = 0;
        let s = Setup { out_asset: a, ..Setup::good() };
        context.engine(scenario(&context, &s)).spec(|_| Expect::Reject).allow_unspendable().run();
    }
}

#[simplex::fuzz]
fn other_destination_script_is_rejected(context: TestContext<FuzzMode>) {
    let s = Setup { out_script: Script::new_op_return(b"other"), ..Setup::good() };
    context.engine(scenario(&context, &s)).spec(|_| Expect::Reject).allow_unspendable().run();
    let s = Setup { out_script: Script::new(), ..Setup::good() };
    context.engine(scenario(&context, &s)).spec(|_| Expect::Reject).allow_unspendable().run();
}

#[simplex::fuzz]
fn dest_param_differing_in_one_byte_is_rejected(context: TestContext<FuzzMode>) {
    for pos in [0usize, 31] {
        let mut d = hash_of(&dest_script());
        d[pos] ^= 1;
        let s = Setup { dest: d, ..Setup::good() };
        context.engine(scenario(&context, &s)).spec(|_| Expect::Reject).allow_unspendable().run();
    }
}
