use simplex::fuzz::{Expect, FuzzCase, Mutations, Scenario};
use simplex::simplicityhl::elements::hashes::sha256;
use simplex::simplicityhl::elements::{AssetId, OutPoint, Script};
use simplex::transaction::{FinalTransaction, PartialInput, PartialOutput, ProgramInput, UTXO};
use simplex::{FuzzMode, TestContext};
use simplex_contract::artifacts::contract::ContractProgram;
use simplex_contract::artifacts::contract::derived_contract::{ContractArguments, ContractWitness};

const VAULT: u64 = 1000;
const EXTRA: u64 = 10;

fn asset(n: u8) -> AssetId {
    AssetId::from_byte_array([n; 32])
}

fn dest_script() -> Script {
    Script::new_op_return(b"destination")
}

fn other_script() -> Script {
    Script::new_op_return(b"destinatioN")
}

fn hash_of(script: &Script) -> [u8; 32] {
    sha256::Hash::hash(script.as_bytes()).to_byte_array()
}

/// One attempted spend. Defaults describe a spend the specification accepts.
#[derive(Clone)]
struct Shape {
    /// DEST argument the vault is built with.
    dest: [u8; 32],
    out_script: Script,
    out_amount: u64,
    out_asset: AssetId,
    /// A plain input placed before the vault (so the vault is input 1).
    plain_first: bool,
    /// An extra plain input after the vault, plus an extra output.
    extras: bool,
}

impl Default for Shape {
    fn default() -> Self {
        Shape {
            dest: hash_of(&dest_script()),
            out_script: dest_script(),
            out_amount: VAULT,
            out_asset: asset(1),
            plain_first: false,
            extras: true,
        }
    }
}

fn scenario(shape: Shape) -> Scenario {
    let vault_asset = asset(1);
    let dest = shape.dest;
    let args = move || ContractArguments { dest };
    let program = ContractProgram::new(args()).as_ref().clone();
    let mut tx = FinalTransaction::new();
    let mut vout = 0u32;
    let mut next = || {
        vout += 1;
        OutPoint { vout, ..OutPoint::default() }
    };
    let mut in_total = VAULT;
    let plain = |tx: &mut FinalTransaction, a: AssetId, amount: u64, op: OutPoint| {
        tx.add_input(PartialInput::new(UTXO::explicit(op, Script::new(), amount, a)), None);
    };
    let mut vault_index = 0;
    if shape.plain_first {
        // Same asset and amount as the vault: only the index check can reject this spend.
        plain(&mut tx, vault_asset, VAULT, next());
        in_total += VAULT;
        vault_index = 1;
    }
    tx.add_program_input(
        PartialInput::new(UTXO::explicit(next(), Script::new(), VAULT, vault_asset)),
        ProgramInput::new(Box::new(program), ContractWitness::default()),
        None,
    );
    if shape.extras {
        plain(&mut tx, vault_asset, EXTRA, next());
        in_total += EXTRA;
    }
    // Output 0 is the one under test; add whatever balances every asset.
    tx.add_output(PartialOutput::new(shape.out_script.clone(), shape.out_amount, shape.out_asset));
    let spent_main = if shape.out_asset == vault_asset { shape.out_amount } else { 0 };
    if shape.out_asset != vault_asset {
        plain(&mut tx, shape.out_asset, shape.out_amount, next());
    }
    let rest = in_total - spent_main;
    // Two change outputs, so that the mutation engine can move value between them.
    if rest > 1 {
        tx.add_output(PartialOutput::new(Script::new(), rest - 1, vault_asset));
        tx.add_output(PartialOutput::new(Script::new(), 1, vault_asset));
    } else if rest == 1 {
        tx.add_output(PartialOutput::new(Script::new(), 1, vault_asset));
    }
    let mut scenario = Scenario::new(tx);
    scenario
        .add::<ContractProgram>("vault")
        .spends(vault_index)
        .bind_arguments(move |a, _| *a = args());
    scenario
}

/// The specification, computed from the transaction.
fn rule(case: &FuzzCase<'_>) -> Expect {
    rule_for(case, hash_of(&dest_script()))
}

fn rule_for(case: &FuzzCase<'_>, dest: [u8; 32]) -> Expect {
    let vault = case.program::<ContractProgram>("vault");
    let ok = vault.inputs()[0] == 0
        && case.output_script_hash(0) == dest
        && case.output_asset(0) == case.input_asset(0)
        && case.output_amount(0) == case.input_amount(0);
    if ok { Expect::Accept } else { Expect::Reject }
}

/// The shape itself must be accepted; mutated variants must follow the rule.
fn accept(context: &TestContext<FuzzMode>, shape: Shape) {
    let dest = shape.dest;
    context.engine(scenario(shape)).mutations(Mutations::default()).spec(move |c| rule_for(c, dest)).run();
}

/// Mutated variants must follow the rule; the shape itself is rejected by the rule.
fn reject(context: &TestContext<FuzzMode>, shape: Shape) {
    let dest = shape.dest;
    context
        .engine(scenario(shape))
        .mutations(Mutations::default())
        .spec(move |c| rule_for(c, dest))
        .allow_unspendable()
        .run();
}

#[simplex::fuzz]
fn follows_the_rule_with_mutations(context: TestContext<FuzzMode>) {
    context.engine(scenario(Shape::default())).mutations(Mutations::default().layout()).spec(rule).run();
}

#[simplex::fuzz]
fn follows_the_rule_with_extras(context: TestContext<FuzzMode>) {
    let shape = Shape { extras: true, ..Shape::default() };
    context.engine(scenario(shape)).mutations(Mutations::default().layout()).spec(rule).run();
}

#[simplex::fuzz]
fn exact_spend_is_accepted(context: TestContext<FuzzMode>) {
    accept(&context, Shape::default());
}

#[simplex::fuzz]
fn other_inputs_and_outputs_are_unrestricted(context: TestContext<FuzzMode>) {
    accept(&context, Shape { extras: true, ..Shape::default() });
}

#[simplex::fuzz]
fn vault_not_at_index_zero_is_rejected(context: TestContext<FuzzMode>) {
    reject(&context, Shape { plain_first: true, ..Shape::default() });
    reject(&context, Shape { plain_first: true, extras: true, ..Shape::default() });
}

#[simplex::fuzz]
fn amount_one_off_is_rejected(context: TestContext<FuzzMode>) {
    reject(&context, Shape { out_amount: VAULT - 1, ..Shape::default() });
    reject(&context, Shape { out_amount: VAULT + 1, ..Shape::default() });
    reject(&context, Shape { out_amount: 1, ..Shape::default() });
}

#[simplex::fuzz]
fn amount_including_the_extra_input_is_rejected(context: TestContext<FuzzMode>) {
    reject(&context, Shape { out_amount: VAULT + EXTRA - 2, ..Shape::default() });
}

#[simplex::fuzz]
fn wrong_asset_is_rejected(context: TestContext<FuzzMode>) {
    reject(&context, Shape { out_asset: asset(2), ..Shape::default() });
    let mut one_byte = [1u8; 32];
    one_byte[31] = 2;
    reject(&context, Shape { out_asset: AssetId::from_byte_array(one_byte), ..Shape::default() });
    let mut first = [1u8; 32];
    first[0] = 0;
    reject(&context, Shape { out_asset: AssetId::from_byte_array(first), ..Shape::default() });
}

#[simplex::fuzz]
fn wrong_destination_is_rejected(context: TestContext<FuzzMode>) {
    reject(&context, Shape { out_script: other_script(), ..Shape::default() });
    reject(&context, Shape { out_script: Script::new(), ..Shape::default() });
    reject(&context, Shape { out_script: Script::new_op_return(b"x"), extras: true, ..Shape::default() });
}

#[simplex::fuzz]
fn destination_hash_differs_in_one_byte(context: TestContext<FuzzMode>) {
    let good = hash_of(&dest_script());
    for i in [0usize, 15, 31] {
        let mut dest = good;
        dest[i] ^= 1;
        reject(&context, Shape { dest, ..Shape::default() });
    }
    // A hash of the destination's bytes, not the bytes themselves.
    let mut raw = [0u8; 32];
    let bytes = dest_script();
    let n = bytes.as_bytes().len().min(32);
    raw[..n].copy_from_slice(&bytes.as_bytes()[..n]);
    reject(&context, Shape { dest: raw, ..Shape::default() });
}

#[simplex::fuzz]
fn another_destination_is_accepted_when_configured(context: TestContext<FuzzMode>) {
    // DEST is a parameter: the contract built for another script accepts that script only.
    let dest = hash_of(&other_script());
    accept(&context, Shape { dest, out_script: other_script(), ..Shape::default() });
    reject(&context, Shape { dest, out_script: dest_script(), ..Shape::default() });
}
