use simplex::fuzz::{Expect, FuzzCase, Mutations, Scenario};
use simplex::simplicityhl::elements::hashes::sha256;
use simplex::simplicityhl::elements::{AssetId, OutPoint, Script};
use simplex::transaction::{FinalTransaction, PartialInput, PartialOutput, ProgramInput, UTXO};
use simplex::{FuzzMode, TestContext};
use simplex_contract::artifacts::contract::ContractProgram;
use simplex_contract::artifacts::contract::derived_contract::{ContractArguments, ContractWitness};

const VAULT_AMOUNT: u64 = 1000;

fn asset_a() -> AssetId {
    AssetId::from_byte_array([1; 32])
}
fn asset_b() -> AssetId {
    AssetId::from_byte_array([2; 32])
}
fn dest_script() -> Script {
    Script::new_op_return(b"destination")
}
fn other_script() -> Script {
    Script::new_op_return(b"somewhere else")
}
fn hash_of(script: &Script) -> [u8; 32] {
    sha256::Hash::hash(script.as_bytes()).to_byte_array()
}

/// Knobs for one transaction. Defaults are the single valid spend.
#[derive(Clone)]
struct Setup {
    vault_index: usize,
    out_asset: AssetId,
    out_amount: u64,
    out_script: Script,
    dest: [u8; 32],
}
impl Default for Setup {
    fn default() -> Self {
        Setup {
            vault_index: 0,
            out_asset: asset_a(),
            out_amount: VAULT_AMOUNT,
            out_script: dest_script(),
            dest: hash_of(&dest_script()),
        }
    }
}

/// Inputs: the vault (A, 1000) plus plain (A, 1000) and (B, 1000), the vault at `vault_index`.
/// Output 0 is as configured; the rest of each asset goes to later outputs, so it is balanced.
fn scenario(setup: Setup) -> Scenario {
    let dest = setup.dest;
    let args = move || ContractArguments { dest };
    let program = ContractProgram::new(args()).as_ref().clone();
    let mut tx = FinalTransaction::new();
    let plain = [(1000u64, asset_a()), (1000u64, asset_b())];
    let mut plain_iter = plain.iter();
    for slot in 0..3usize {
        let outpoint = OutPoint { vout: slot as u32, ..OutPoint::default() };
        if slot == setup.vault_index {
            tx.add_program_input(
                PartialInput::new(UTXO::explicit(outpoint, Script::new(), VAULT_AMOUNT, asset_a())),
                ProgramInput::new(Box::new(program.clone()), ContractWitness::default()),
                None,
            );
        } else {
            let (amount, asset) = *plain_iter.next().unwrap();
            tx.add_input(PartialInput::new(UTXO::explicit(outpoint, Script::new(), amount, asset)), None);
        }
    }
    tx.add_output(PartialOutput::new(setup.out_script.clone(), setup.out_amount, setup.out_asset));
    let rest_a = 2000u64.saturating_sub(if setup.out_asset == asset_a() { setup.out_amount } else { 0 });
    let rest_b = 1000u64.saturating_sub(if setup.out_asset == asset_b() { setup.out_amount } else { 0 });
    if rest_a > 0 {
        tx.add_output(PartialOutput::new(Script::new_op_return(b"change a"), rest_a, asset_a()));
    }
    if rest_b > 0 {
        tx.add_output(PartialOutput::new(Script::new_op_return(b"change b"), rest_b, asset_b()));
    }
    let mut scenario = Scenario::new(tx);
    scenario
        .add::<ContractProgram>("vault")
        .spends(setup.vault_index)
        .bind_arguments(move |a, _| *a = args());
    scenario
}

/// The specification, computed from the transaction alone.
fn rule(case: &FuzzCase<'_>) -> Expect {
    let vault = case.program::<ContractProgram>("vault");
    let dest = hash_of(&dest_script());
    let ok = vault.inputs()[0] == 0
        && case.output_asset(0) == case.input_asset(0)
        && case.output_amount(0) == case.input_amount(0)
        && case.output_script_hash(0) == dest;
    if ok { Expect::Accept } else { Expect::Reject }
}

fn rejected(setup: Setup, context: &TestContext<FuzzMode>) {
    context.engine(scenario(setup)).spec(|_| Expect::Reject).allow_unspendable().run();
}

#[simplex::fuzz]
fn valid_spend_is_accepted(context: TestContext<FuzzMode>) {
    context.engine(scenario(Setup::default())).run();
}

#[simplex::fuzz]
fn follows_the_rule_under_mutations(context: TestContext<FuzzMode>) {
    context
        .engine(scenario(Setup::default()))
        .mutations(Mutations::default().layout())
        .spec(rule)
        .run();
}

#[simplex::fuzz]
fn follows_the_rule_when_vault_is_not_first(context: TestContext<FuzzMode>) {
    let setup = Setup { vault_index: 1, ..Setup::default() };
    context
        .engine(scenario(setup))
        .mutations(Mutations::default().layout())
        .spec(rule)
        .allow_unspendable()
        .run();
}

#[simplex::fuzz]
fn vault_at_other_index_is_rejected(context: TestContext<FuzzMode>) {
    // Plain input 0 is (A, 1000), identical to the vault, and output 0 is the valid payment.
    rejected(Setup { vault_index: 1, ..Setup::default() }, &context);
    rejected(Setup { vault_index: 2, ..Setup::default() }, &context);
}

#[simplex::fuzz]
fn amount_off_by_one_is_rejected(context: TestContext<FuzzMode>) {
    rejected(Setup { out_amount: VAULT_AMOUNT - 1, ..Setup::default() }, &context);
    rejected(Setup { out_amount: VAULT_AMOUNT + 1, ..Setup::default() }, &context);
    rejected(Setup { out_amount: 1, ..Setup::default() }, &context);
}

#[simplex::fuzz]
fn wrong_asset_is_rejected(context: TestContext<FuzzMode>) {
    rejected(Setup { out_asset: asset_b(), ..Setup::default() }, &context);
}

#[simplex::fuzz]
fn wrong_script_is_rejected(context: TestContext<FuzzMode>) {
    rejected(Setup { out_script: other_script(), ..Setup::default() }, &context);
}

#[simplex::fuzz]
fn dest_differing_in_one_byte_is_rejected(context: TestContext<FuzzMode>) {
    let good = hash_of(&dest_script());
    for byte in [0usize, 15, 31] {
        let mut dest = good;
        dest[byte] ^= 0x01;
        rejected(Setup { dest, ..Setup::default() }, &context);
    }
}

#[simplex::fuzz]
fn other_destination_is_accepted_when_it_is_the_parameter(context: TestContext<FuzzMode>) {
    // The same payment to another script is valid for a vault configured with that script.
    let setup = Setup { out_script: other_script(), dest: hash_of(&other_script()), ..Setup::default() };
    context.engine(scenario(setup)).run();
}
