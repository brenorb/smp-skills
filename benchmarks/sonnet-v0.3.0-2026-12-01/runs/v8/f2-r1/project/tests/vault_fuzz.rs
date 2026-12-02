use simplex::fuzz::{Expect, FuzzCase, Mutations, Scenario};
use simplex::simplicityhl::elements::hashes::sha256;
use simplex::simplicityhl::elements::{AssetId, OutPoint, Script};
use simplex::transaction::{FinalTransaction, PartialInput, PartialOutput, ProgramInput, UTXO};
use simplex::{FuzzMode, TestContext};
use simplex_contract::artifacts::contract::derived_contract::{ContractArguments, ContractWitness};
use simplex_contract::artifacts::contract::ContractProgram;

const VAULT: u64 = 1000;
const EXTRA: u64 = 5000;

fn asset_a() -> AssetId {
    AssetId::from_byte_array([1; 32])
}
fn asset_b() -> AssetId {
    AssetId::from_byte_array([2; 32])
}
fn dest_script() -> Script {
    Script::new_op_return(b"dest")
}
fn other_script() -> Script {
    Script::new_op_return(b"other")
}
fn hash_of(s: &Script) -> [u8; 32] {
    sha256::Hash::hash(s.as_bytes()).to_byte_array()
}

#[derive(Clone)]
struct Knobs {
    /// position of the vault among the inputs (0 or 1)
    vault_at: usize,
    out_script: Script,
    out_amount: u64,
    out_asset: AssetId,
    vault_asset: AssetId,
    /// DEST argument given to the contract
    dest: [u8; 32],
}

impl Default for Knobs {
    fn default() -> Self {
        Knobs {
            vault_at: 0,
            out_script: dest_script(),
            out_amount: VAULT,
            out_asset: asset_a(),
            vault_asset: asset_a(),
            dest: hash_of(&dest_script()),
        }
    }
}

fn scenario(_context: &TestContext<FuzzMode>, k: Knobs) -> Scenario {
    let dest = k.dest;
    let args = move || ContractArguments { dest };
    let program = ContractProgram::new(args()).as_ref().clone();
    let mut tx = FinalTransaction::new();

    // Plain funding inputs (both assets) keep every asset balanced.
    let plain = |vout: u32, amount: u64, asset: AssetId| {
        PartialInput::new(UTXO::explicit(
            OutPoint { vout, ..OutPoint::default() },
            Script::new(),
            amount,
            asset,
        ))
    };
    let vault_input = PartialInput::new(UTXO::explicit(
        OutPoint { vout: 10, ..OutPoint::default() },
        Script::new(),
        VAULT,
        k.vault_asset,
    ));
    let add_vault = |tx: &mut FinalTransaction| {
        tx.add_program_input(
            vault_input.clone(),
            ProgramInput::new(Box::new(program.clone()), ContractWitness::default()),
            None,
        );
    };
    // The plain input mirroring the vault (same asset and amount) makes a vault at
    // index 1 look valid to a contract that forgets to check its own index.
    if k.vault_at == 0 {
        add_vault(&mut tx);
        tx.add_input(plain(1, VAULT, asset_a()), None);
    } else {
        tx.add_input(plain(1, VAULT, asset_a()), None);
        add_vault(&mut tx);
    }
    tx.add_input(plain(2, EXTRA, asset_b()), None);
    tx.add_input(plain(3, EXTRA, asset_a()), None);

    // Output 0 is the candidate payment; the rest are fees balancing each asset.
    tx.add_output(PartialOutput::new(k.out_script.clone(), k.out_amount, k.out_asset));
    let total = |a: AssetId| {
        EXTRA
            + if a == asset_a() { VAULT } else { 0 }
            + if k.vault_asset == a { VAULT } else { 0 }
            - if k.out_asset == a { k.out_amount } else { 0 }
    };
    tx.add_output(PartialOutput::new(Script::new(), total(asset_a()), asset_a()));
    tx.add_output(PartialOutput::new(Script::new(), total(asset_b()), asset_b()));

    let mut scenario = Scenario::new(tx);
    scenario
        .add::<ContractProgram>("vault")
        .spends(vault_index(&k))
        .bind_arguments(move |a, _| *a = args());
    scenario
}

fn vault_index(k: &Knobs) -> usize {
    k.vault_at
}

/// The specification, computed from the transaction only.
fn rule(case: &FuzzCase<'_>) -> Expect {
    let vault = case.program::<ContractProgram>("vault");
    let dest = vault.arguments().dest;
    let at_zero = vault.inputs()[0] == 0;
    let ok = at_zero
        && case.output_asset(0) == case.input_asset(0)
        && case.output_amount(0) == case.input_amount(0)
        && case.output_script_hash(0) == dest;
    if ok { Expect::Accept } else { Expect::Reject }
}

fn run(context: &TestContext<FuzzMode>, k: Knobs, m: Mutations) {
    context.engine(scenario(context, k)).mutations(m).spec(rule).allow_unspendable().run();
}

#[simplex::fuzz]
fn valid_spend_with_layout_mutations(context: TestContext<FuzzMode>) {
    run(&context, Knobs::default(), Mutations::default().layout());
}

#[simplex::fuzz]
fn valid_spend_accepted(context: TestContext<FuzzMode>) {
    // Without a spec every spend must be accepted.
    context.engine(scenario(&context, Knobs::default())).run();
}

#[simplex::fuzz]
fn amount_one_less_rejected(context: TestContext<FuzzMode>) {
    run(&context, Knobs { out_amount: VAULT - 1, ..Knobs::default() }, Mutations::default());
}

#[simplex::fuzz]
fn amount_one_more_rejected(context: TestContext<FuzzMode>) {
    run(&context, Knobs { out_amount: VAULT + 1, ..Knobs::default() }, Mutations::default());
}

#[simplex::fuzz]
fn zero_amount_rejected(context: TestContext<FuzzMode>) {
    run(&context, Knobs { out_amount: 1, ..Knobs::default() }, Mutations::default());
}

#[simplex::fuzz]
fn wrong_output_asset_rejected(context: TestContext<FuzzMode>) {
    run(&context, Knobs { out_asset: asset_b(), ..Knobs::default() }, Mutations::default());
}

#[simplex::fuzz]
fn vault_in_other_asset(context: TestContext<FuzzMode>) {
    // vault holds B, output pays A: rejected; the rule decides each mutation.
    run(&context, Knobs { vault_asset: asset_b(), ..Knobs::default() }, Mutations::default().layout());
}

#[simplex::fuzz]
fn vault_in_other_asset_paid_in_same(context: TestContext<FuzzMode>) {
    run(
        &context,
        Knobs { vault_asset: asset_b(), out_asset: asset_b(), ..Knobs::default() },
        Mutations::default().layout(),
    );
}

#[simplex::fuzz]
fn wrong_script_rejected(context: TestContext<FuzzMode>) {
    run(&context, Knobs { out_script: other_script(), ..Knobs::default() }, Mutations::default());
}

#[simplex::fuzz]
fn fee_script_rejected(context: TestContext<FuzzMode>) {
    run(&context, Knobs { out_script: Script::new(), ..Knobs::default() }, Mutations::default());
}

#[simplex::fuzz]
fn dest_first_byte_differs(context: TestContext<FuzzMode>) {
    let mut d = hash_of(&dest_script());
    d[0] ^= 1;
    run(&context, Knobs { dest: d, ..Knobs::default() }, Mutations::default());
}

#[simplex::fuzz]
fn dest_last_byte_differs(context: TestContext<FuzzMode>) {
    let mut d = hash_of(&dest_script());
    d[31] ^= 1;
    run(&context, Knobs { dest: d, ..Knobs::default() }, Mutations::default());
}

#[simplex::fuzz]
fn dest_is_plain_script_not_hash(context: TestContext<FuzzMode>) {
    // The raw script bytes (padded) are not the hash.
    let mut d = [0u8; 32];
    let b = dest_script();
    let n = b.as_bytes().len().min(32);
    d[..n].copy_from_slice(&b.as_bytes()[..n]);
    run(&context, Knobs { dest: d, ..Knobs::default() }, Mutations::default());
}

#[simplex::fuzz]
fn vault_at_index_one_rejected(context: TestContext<FuzzMode>) {
    run(&context, Knobs { vault_at: 1, ..Knobs::default() }, Mutations::default().layout());
}

#[simplex::fuzz]
fn vault_at_index_one_with_everything_else_valid(context: TestContext<FuzzMode>) {
    // Must be rejected: the vault is not the executing input at index 0.
    context
        .engine(scenario(&context, Knobs { vault_at: 1, ..Knobs::default() }))
        .spec(|_| Expect::Reject)
        .allow_unspendable()
        .run();
}
