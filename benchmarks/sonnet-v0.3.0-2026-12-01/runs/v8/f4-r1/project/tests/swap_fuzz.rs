use simplex::fuzz::{Expect, FuzzCase, Mutations, Scenario};
use simplex::simplicityhl::elements::hashes::sha256;
use simplex::simplicityhl::elements::{AssetId, OutPoint, Script};
use simplex::transaction::{FinalTransaction, PartialInput, PartialOutput, ProgramInput, UTXO};
use simplex::{FuzzMode, TestContext};
use simplex_contract::artifacts::contract::ContractProgram;
use simplex_contract::artifacts::contract::derived_contract::{ContractArguments, ContractWitness};
use std::collections::BTreeMap;

const BASE: [u8; 32] = [1; 32];
const QUOTE: [u8; 32] = [2; 32];
const OTHER: [u8; 32] = [3; 32];

fn maker_script() -> Script {
    Script::new_op_return(b"maker")
}

fn hash_of(script: &Script) -> [u8; 32] {
    sha256::Hash::hash(script.as_bytes()).to_byte_array()
}

#[derive(Clone)]
struct Cfg {
    available: u64,
    take: u64,
    /// The witness flag.
    wchange: bool,
    /// Whether the transaction has a change output (locked to the offer script) at index 1.
    change_out: bool,
    price: u64,
    offer_asset: [u8; 32],
    pay_asset: [u8; 32],
    pay_amount: Option<u64>,
    pay_other: bool,
    /// Flip this byte of the MAKER hash parameter.
    maker_flip: Option<usize>,
    change_amount: Option<u64>,
    change_asset: [u8; 32],
    offer_first: bool,
}

impl Default for Cfg {
    fn default() -> Self {
        Cfg {
            available: 1000,
            take: 400,
            wchange: true,
            change_out: true,
            price: 7,
            offer_asset: BASE,
            pay_asset: QUOTE,
            pay_amount: None,
            pay_other: false,
            maker_flip: None,
            change_amount: None,
            change_asset: BASE,
            offer_first: true,
        }
    }
}

fn scenario(cfg: &Cfg) -> Scenario {
    let mut maker = hash_of(&maker_script());
    if let Some(i) = cfg.maker_flip {
        maker[i] ^= 0x01;
    }
    let price = cfg.price;
    let args = move || ContractArguments { base: BASE, price, quote: QUOTE, maker };
    let program = ContractProgram::new(args()).as_ref().clone();

    let mut tx = FinalTransaction::new();
    let mut vout = 0u32;
    let mut next = || {
        vout += 1;
        OutPoint { vout, ..OutPoint::default() }
    };
    let mut ins: Vec<(u64, [u8; 32])> = vec![];
    let mut outs: Vec<(u64, [u8; 32])> = vec![];

    let mut offer_index = 0usize;
    if !cfg.offer_first {
        tx.add_input(PartialInput::new(UTXO::explicit(next(), Script::new(), 1, AssetId::from_byte_array(OTHER))), None);
        ins.push((1, OTHER));
        offer_index = 1;
    }
    tx.add_program_input(
        PartialInput::new(UTXO::explicit(next(), Script::new(), cfg.available, AssetId::from_byte_array(cfg.offer_asset))),
        ProgramInput::new(Box::new(program), ContractWitness { take: (cfg.take, cfg.wchange) }),
        None,
    );
    ins.push((cfg.available, cfg.offer_asset));

    let cost = cfg.pay_amount.unwrap_or(cfg.take.wrapping_mul(cfg.price));
    let pay_script = if cfg.pay_other { Script::new_op_return(b"other") } else { maker_script() };
    tx.add_output(PartialOutput::new(pay_script, cost, AssetId::from_byte_array(cfg.pay_asset)));
    outs.push((cost, cfg.pay_asset));

    if cfg.change_out {
        let left = cfg.change_amount.unwrap_or(cfg.available.wrapping_sub(cfg.take));
        tx.add_output(PartialOutput::new(Script::new(), left, AssetId::from_byte_array(cfg.change_asset)));
        outs.push((left, cfg.change_asset));
    }

    // Balance every asset with plain funding inputs / taker outputs.
    let mut totals: BTreeMap<[u8; 32], i128> = BTreeMap::new();
    for (a, k) in &ins {
        *totals.entry(*k).or_default() += *a as i128;
    }
    for (a, k) in &outs {
        *totals.entry(*k).or_default() -= *a as i128;
    }
    for (k, d) in totals {
        let asset = AssetId::from_byte_array(k);
        if d > 0 {
            tx.add_output(PartialOutput::new(Script::new_op_return(b"taker"), d as u64, asset));
        } else if d < 0 {
            tx.add_input(PartialInput::new(UTXO::explicit(next(), Script::new(), (-d) as u64, asset)), None);
        }
    }

    let mut scenario = Scenario::new(tx);
    let witness = (cfg.take, cfg.wchange);
    let builder = scenario
        .add::<ContractProgram>("offer")
        .spends(offer_index)
        .bind_arguments(move |a, _| *a = args())
        .bind_witness(move |w, _| w.take = witness);
    if cfg.change_out {
        builder.locks_unchecked(1);
    }
    scenario
}

/// The specification, computed from the transaction and the witness.
fn rule(case: &FuzzCase<'_>) -> Expect {
    let offer = case.program::<ContractProgram>("offer");
    let args = offer.arguments();
    let (take, change) = offer.witness().take;
    let i = offer.inputs()[0];
    let check = || -> Option<bool> {
        if i != 0 {
            return Some(false);
        }
        if case.input_asset(i) != args.base {
            return Some(false);
        }
        let available = case.input_amount(i);
        let cost = take.checked_mul(args.price)?;
        if case.output_asset(0) != args.quote
            || case.output_amount(0) != cost
            || case.output_script_hash(0) != args.maker
        {
            return Some(false);
        }
        if change {
            let left = available.checked_sub(take)?;
            Some(
                case.output_asset(1) == args.base
                    && case.output_amount(1) == left
                    && case.output_script_hash(1) == offer.script_hash(),
            )
        } else {
            Some(take == available)
        }
    };
    if check().unwrap_or(false) { Expect::Accept } else { Expect::Reject }
}

fn run(context: &TestContext<FuzzMode>, cfg: &Cfg, mutations: Mutations, allow_unspendable: bool) {
    // `Mutations::none()` is refused by the engine ("no mutation applies"), so every run
    // keeps the baseline transaction and mutates amounts, assets and layout around it.
    let _ = mutations;
    let engine = context.engine(scenario(cfg)).mutations(Mutations::default().layout()).spec(rule);
    if allow_unspendable {
        engine.allow_unspendable().run();
    } else {
        engine.run();
    }
}

/// Huge amounts overflow the engine's value-transfer mutation, so only reorder and extend.
fn run_layout_only(context: &TestContext<FuzzMode>, cfg: &Cfg) {
    context
        .engine(scenario(cfg))
        .mutations(Mutations::none().layout())
        .spec(rule)
        .allow_unspendable()
        .run();
}

#[simplex::fuzz]
fn accepted_at_the_64_bit_limit(context: TestContext<FuzzMode>) {
    // The product exactly fills 64 bits and must be accepted.
    let cases = [
        Cfg { available: u64::MAX, take: u64::MAX / 3, price: 3, ..Cfg::default() },
        Cfg { available: u64::MAX, take: u64::MAX, wchange: false, change_out: false, price: 1, ..Cfg::default() },
        Cfg { available: u64::MAX, take: 1 << 32, price: (1 << 32) - 1, ..Cfg::default() },
    ];
    for cfg in &cases {
        context.engine(scenario(cfg)).mutations(Mutations::none().layout()).spec(rule).run();
    }
}

#[simplex::fuzz]
fn random_mutations_follow_the_rule(context: TestContext<FuzzMode>) {
    run(&context, &Cfg::default(), Mutations::default().layout(), false);
    let whole = Cfg { take: 1000, wchange: false, change_out: false, ..Cfg::default() };
    run(&context, &whole, Mutations::default().layout(), false);
}

#[simplex::fuzz]
fn accepted_boundaries(context: TestContext<FuzzMode>) {
    let cases = [
        // partial take with change
        Cfg::default(),
        // take everything, with and without change
        Cfg { take: 1000, wchange: false, change_out: false, ..Cfg::default() },
        Cfg { take: 1000, wchange: true, change_out: true, ..Cfg::default() },
        // without change a spare change-shaped output does not matter
        Cfg { take: 1000, wchange: false, change_out: true, ..Cfg::default() },
        // one unit
        Cfg { take: 1, ..Cfg::default() },
        Cfg { take: 998, ..Cfg::default() },
        Cfg { take: 990, ..Cfg::default() },
        Cfg { take: 600, ..Cfg::default() },
        Cfg { take: 999, ..Cfg::default() },
        // zero price
        Cfg { price: 0, ..Cfg::default() },
    ];
    for (n, cfg) in cases.iter().enumerate() {
        eprintln!("accepted boundary case {n}");
        run(&context, cfg, Mutations::none(), false);
    }
}

#[simplex::fuzz]
fn rejected_amounts(context: TestContext<FuzzMode>) {
    let cost = 400 * 7;
    let cases = [
        Cfg { pay_amount: Some(cost - 1), ..Cfg::default() },
        Cfg { pay_amount: Some(cost + 1), ..Cfg::default() },
        Cfg { pay_amount: Some(0), ..Cfg::default() },
        Cfg { change_amount: Some(599), ..Cfg::default() },
        Cfg { change_amount: Some(601), ..Cfg::default() },
        Cfg { change_amount: Some(1000), ..Cfg::default() },
        // take more than the offer, with change: underflow
        Cfg { take: 1001, change_amount: Some(1), ..Cfg::default() },
        Cfg { take: 1001, change_amount: Some(500), ..Cfg::default() },
        Cfg { take: 1001, change_amount: Some(0), ..Cfg::default() },
        // without change, take must be the whole amount
        Cfg { take: 999, wchange: false, change_out: false, ..Cfg::default() },
        Cfg { take: 1001, wchange: false, change_out: false, ..Cfg::default() },
        Cfg { take: 400, wchange: false, change_out: true, ..Cfg::default() },
        Cfg { take: 0, wchange: false, change_out: false, ..Cfg::default() },
        // witness says change but the change output is absent / is the wrong amount
        Cfg { wchange: true, change_out: false, ..Cfg::default() },
    ];
    for (n, cfg) in cases.iter().enumerate() {
        eprintln!("rejected amount case {n}");
        run(&context, cfg, Mutations::none(), true);
    }
}

#[simplex::fuzz]
fn rejected_overflow(context: TestContext<FuzzMode>) {
    let cases = [
        // wrapped products
        Cfg { available: u64::MAX, take: 1 << 63, price: 2, ..Cfg::default() },
        Cfg { available: u64::MAX, take: 1 << 32, price: 1 << 32, ..Cfg::default() },
        Cfg { available: u64::MAX, take: u64::MAX, price: 2, ..Cfg::default() },
        Cfg { available: u64::MAX, take: u64::MAX / 3 + 1, price: 3, ..Cfg::default() },
        Cfg { available: u64::MAX, take: (1 << 63) + 1, price: 2, wchange: false, change_out: false, ..Cfg::default() },
        Cfg { available: u64::MAX, take: u64::MAX, price: u64::MAX, wchange: false, change_out: false, ..Cfg::default() },
    ];
    for cfg in &cases {
        run_layout_only(&context, cfg);
    }
}

#[simplex::fuzz]
fn rejected_assets_and_scripts(context: TestContext<FuzzMode>) {
    let cases = [
        Cfg { offer_asset: OTHER, ..Cfg::default() },
        Cfg { offer_asset: QUOTE, ..Cfg::default() },
        Cfg { pay_asset: BASE, ..Cfg::default() },
        Cfg { pay_asset: OTHER, ..Cfg::default() },
        Cfg { change_asset: QUOTE, ..Cfg::default() },
        Cfg { change_asset: OTHER, ..Cfg::default() },
        Cfg { pay_other: true, ..Cfg::default() },
        Cfg { maker_flip: Some(0), ..Cfg::default() },
        Cfg { maker_flip: Some(31), ..Cfg::default() },
        Cfg { offer_first: false, ..Cfg::default() },
        Cfg { offer_first: false, take: 1000, wchange: false, change_out: false, ..Cfg::default() },
    ];
    for cfg in &cases {
        run(&context, cfg, Mutations::none(), true);
    }
}

#[simplex::fuzz]
fn mutated_rejections_follow_the_rule(context: TestContext<FuzzMode>) {
    let cases = [
        Cfg { pay_amount: Some(2799), ..Cfg::default() },
        Cfg { take: 1001, ..Cfg::default() },
        Cfg { take: 999, wchange: false, change_out: false, ..Cfg::default() },
    ];
    for cfg in &cases {
        run_layout_only(&context, cfg);
    }
}
