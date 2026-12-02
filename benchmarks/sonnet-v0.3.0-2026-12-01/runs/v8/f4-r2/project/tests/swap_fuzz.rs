use std::collections::BTreeMap;

use simplex::fuzz::{Expect, FuzzCase, Mutations, Scenario};
use simplex::simplicityhl::elements::hashes::sha256;
use simplex::simplicityhl::elements::{AssetId, OutPoint, Script};
use simplex::transaction::{FinalTransaction, PartialInput, PartialOutput, ProgramInput, UTXO};
use simplex::{FuzzMode, TestContext};
use simplex_contract::artifacts::contract::ContractProgram;
use simplex_contract::artifacts::contract::derived_contract::{ContractArguments, ContractWitness};

const BASE: [u8; 32] = [0xB1; 32];
const QUOTE: [u8; 32] = [0xC2; 32];
const OTHER: [u8; 32] = [0xD3; 32];

fn maker_script() -> Script {
    Script::new_op_return(b"maker")
}
fn taker_script() -> Script {
    Script::new_op_return(b"taker")
}
fn script_hash(s: &Script) -> [u8; 32] {
    sha256::Hash::hash(s.as_bytes()).to_byte_array()
}
fn outpoint(n: u32) -> OutPoint {
    OutPoint { vout: n, ..OutPoint::default() }
}

/// One spend attempt. Every field can be set independently of the others.
#[derive(Clone)]
struct Cfg {
    price: u64,
    avail: u64,
    take: u64,
    change: bool,
    /// Amount / asset / script placed at output 0 (None = what the specification demands).
    quote_amount: Option<u64>,
    quote_asset: [u8; 32],
    quote_script: Script,
    /// Amount / asset placed at output 1 when change is requested.
    left_amount: Option<u64>,
    left_asset: [u8; 32],
    /// Asset held by the offer UTXO.
    offer_asset: [u8; 32],
    /// Put the offer at input 1 behind an identical plain input at index 0.
    offer_second: bool,
}
impl Default for Cfg {
    fn default() -> Self {
        Cfg {
            price: 3,
            avail: 1000,
            take: 400,
            change: true,
            quote_amount: None,
            quote_asset: QUOTE,
            quote_script: maker_script(),
            left_amount: None,
            left_asset: BASE,
            offer_asset: BASE,
            offer_second: false,
        }
    }
}

fn arguments(price: u64) -> ContractArguments {
    ContractArguments { base: BASE, quote: QUOTE, price, maker: script_hash(&maker_script()) }
}

fn scenario(cfg: Cfg) -> Scenario {
    let args = move || arguments(cfg.price);
    let program = ContractProgram::new(args()).as_ref().clone();

    let cost = cfg.take.wrapping_mul(cfg.price);
    let quote_amount = cfg.quote_amount.unwrap_or(cost);
    let left = cfg.left_amount.unwrap_or(cfg.avail.wrapping_sub(cfg.take));
    // Taker funds in the quote asset, enough to cover the payment.
    let funds = quote_amount.saturating_add(5000);

    let mut tx = FinalTransaction::new();
    let offer_input = |tx: &mut FinalTransaction, n: u32| {
        tx.add_program_input(
            PartialInput::new(UTXO::explicit(
                outpoint(n),
                Script::new(),
                cfg.avail,
                AssetId::from_byte_array(cfg.offer_asset),
            )),
            ProgramInput::new(Box::new(program.clone()), ContractWitness::default()),
            None,
        );
    };
    let mut next = 0u32;
    if cfg.offer_second {
        // plain input with the same asset and amount at index 0
        tx.add_input(
            PartialInput::new(UTXO::explicit(
                outpoint(next),
                taker_script(),
                cfg.avail,
                AssetId::from_byte_array(BASE),
            )),
            None,
        );
        next += 1;
    }
    offer_input(&mut tx, next);
    next += 1;
    tx.add_input(
        PartialInput::new(UTXO::explicit(
            outpoint(next),
            taker_script(),
            funds,
            AssetId::from_byte_array(QUOTE),
        )),
        None,
    );

    tx.add_output(PartialOutput::new(
        cfg.quote_script.clone(),
        quote_amount,
        AssetId::from_byte_array(cfg.quote_asset),
    ));
    if cfg.change {
        // placeholder script, replaced by the contract's own script via locks_unchecked(1)
        tx.add_output(PartialOutput::new(Script::new(), left, AssetId::from_byte_array(cfg.left_asset)));
        tx.add_output(PartialOutput::new(
            taker_script(),
            cfg.avail.saturating_sub(left),
            AssetId::from_byte_array(BASE),
        ));
    } else {
        tx.add_output(PartialOutput::new(taker_script(), cfg.avail, AssetId::from_byte_array(BASE)));
    }
    tx.add_output(PartialOutput::new(taker_script(), funds.saturating_sub(quote_amount), AssetId::from_byte_array(QUOTE)));

    // Balance every asset so the engine accepts the transaction: surplus goes back to the taker,
    // a deficit is funded by extra taker inputs (in u64-sized pieces).
    let mut delta: BTreeMap<[u8; 32], i128> = BTreeMap::new();
    *delta.entry(cfg.offer_asset).or_default() += cfg.avail as i128;
    if cfg.offer_second {
        *delta.entry(BASE).or_default() += cfg.avail as i128;
    }
    *delta.entry(QUOTE).or_default() += funds as i128;
    *delta.entry(cfg.quote_asset).or_default() -= quote_amount as i128;
    if cfg.change {
        *delta.entry(cfg.left_asset).or_default() -= left as i128;
        *delta.entry(BASE).or_default() -= cfg.avail.saturating_sub(left) as i128;
    } else {
        *delta.entry(BASE).or_default() -= cfg.avail as i128;
    }
    // the unconditional leftover output above is already part of `delta` only partly:
    *delta.entry(QUOTE).or_default() -= funds.saturating_sub(quote_amount) as i128;
    let mut vout = 100u32;
    for (asset, d) in delta {
        let mut rest = d.unsigned_abs();
        while rest > 0 {
            let piece = rest.min(u64::MAX as u128) as u64;
            rest -= piece as u128;
            if d > 0 {
                tx.add_output(PartialOutput::new(taker_script(), piece, AssetId::from_byte_array(asset)));
            } else {
                tx.add_input(
                    PartialInput::new(UTXO::explicit(
                        outpoint(vout),
                        taker_script(),
                        piece,
                        AssetId::from_byte_array(asset),
                    )),
                    None,
                );
                vout += 1;
            }
        }
    }

    let (take, change) = (cfg.take, cfg.change);
    let spender = if cfg.offer_second { 1 } else { 0 };
    let mut scenario = Scenario::new(tx);
    let b = scenario
        .add::<ContractProgram>("offer")
        .spends(spender)
        .bind_arguments(move |a, _| *a = args())
        .bind_witness(move |w, _| *w = ContractWitness { take: (take, change) });
    if cfg.change {
        b.locks_unchecked(1);
    }
    scenario
}

/// The specification, computed from the transaction alone.
fn rule(case: &FuzzCase<'_>) -> Expect {
    let offer = case.program::<ContractProgram>("offer");
    let args = offer.arguments();
    let (take, change) = offer.witness().take;
    // The offer must be input 0 and the executing input.
    if offer.inputs() != [0] {
        return Expect::Reject;
    }
    let (base, quote) = (args.base, args.quote);
    if case.input_asset(0) != base {
        return Expect::Reject;
    }
    let available = case.input_amount(0);
    let Some(cost) = take.checked_mul(args.price) else { return Expect::Reject };
    if case.output_asset(0) != quote
        || case.output_amount(0) != cost
        || case.output_script_hash(0) != args.maker
    {
        return Expect::Reject;
    }
    if change {
        let Some(left) = available.checked_sub(take) else { return Expect::Reject };
        if case.output_asset(1) != base
            || case.output_amount(1) != left
            || case.output_script_hash(1) != offer.script_hash()
        {
            return Expect::Reject;
        }
    } else if take != available {
        return Expect::Reject;
    }
    Expect::Accept
}

fn accepted(context: &TestContext<FuzzMode>, cfg: Cfg) {
    context.engine(scenario(cfg)).mutations(Mutations::none().timelocks()).spec(rule).run();
}
fn rejected(context: &TestContext<FuzzMode>, cfg: Cfg) {
    context
        .engine(scenario(cfg))
        .mutations(Mutations::none().timelocks())
        .spec(|_| Expect::Reject)
        .allow_unspendable()
        .run();
}
fn ruled(context: &TestContext<FuzzMode>, cfg: Cfg) {
    context.engine(scenario(cfg)).mutations(Mutations::default().layout()).spec(rule).run();
}

// ---- randomized: mutated amounts, assets, layout checked against the rule ----

#[simplex::fuzz]
fn partial_fill_follows_the_rule(context: TestContext<FuzzMode>) {
    ruled(&context, Cfg::default());
}

#[simplex::fuzz]
fn full_fill_with_change_follows_the_rule(context: TestContext<FuzzMode>) {
    ruled(&context, Cfg { take: 1000, ..Cfg::default() });
}

#[simplex::fuzz]
fn full_fill_without_change_follows_the_rule(context: TestContext<FuzzMode>) {
    ruled(&context, Cfg { take: 1000, change: false, ..Cfg::default() });
}

#[simplex::fuzz]
fn big_price_follows_the_rule(context: TestContext<FuzzMode>) {
    ruled(&context, Cfg { price: u64::MAX / 1000, ..Cfg::default() });
}

// ---- accepted spends, at the boundaries ----

#[simplex::fuzz]
fn accepts_partial_fill(context: TestContext<FuzzMode>) {
    accepted(&context, Cfg::default());
}

#[simplex::fuzz]
fn accepts_taking_everything_with_change(context: TestContext<FuzzMode>) {
    accepted(&context, Cfg { take: 1000, ..Cfg::default() });
}

#[simplex::fuzz]
fn accepts_taking_everything_without_change(context: TestContext<FuzzMode>) {
    accepted(&context, Cfg { take: 1000, change: false, ..Cfg::default() });
}

#[simplex::fuzz]
fn accepts_taking_zero_with_change(context: TestContext<FuzzMode>) {
    accepted(&context, Cfg { take: 0, ..Cfg::default() });
}

#[simplex::fuzz]
fn accepts_taking_one_with_change(context: TestContext<FuzzMode>) {
    accepted(&context, Cfg { take: 1, ..Cfg::default() });
}

#[simplex::fuzz]
fn accepts_taking_all_but_one(context: TestContext<FuzzMode>) {
    accepted(&context, Cfg { take: 999, ..Cfg::default() });
}

#[simplex::fuzz]
fn accepts_product_exactly_u64_max(context: TestContext<FuzzMode>) {
    accepted(&context, Cfg { price: u64::MAX, take: 1, ..Cfg::default() });
}

#[simplex::fuzz]
fn accepts_largest_product_below_2_pow_64(context: TestContext<FuzzMode>) {
    // (2^32 - 1) * 2^32 < 2^64
    accepted(
        &context,
        Cfg { price: 1 << 32, take: (1 << 32) - 1, avail: 1 << 33, ..Cfg::default() },
    );
}

#[simplex::fuzz]
fn accepts_zero_price(context: TestContext<FuzzMode>) {
    accepted(&context, Cfg { price: 0, ..Cfg::default() });
}

#[simplex::fuzz]
fn accepts_max_amount_offer_fully_taken(context: TestContext<FuzzMode>) {
    accepted(&context, Cfg { price: 1, avail: u64::MAX, take: u64::MAX, change: false, ..Cfg::default() });
}

#[simplex::fuzz]
fn accepts_max_amount_offer_with_change(context: TestContext<FuzzMode>) {
    accepted(&context, Cfg { price: 1, avail: u64::MAX, take: u64::MAX - 1, ..Cfg::default() });
}

// ---- rejected spends, each requirement broken alone ----

#[simplex::fuzz]
fn rejects_offer_not_at_index_zero(context: TestContext<FuzzMode>) {
    rejected(&context, Cfg { offer_second: true, ..Cfg::default() });
}

#[simplex::fuzz]
fn rejects_offer_not_at_index_zero_without_change(context: TestContext<FuzzMode>) {
    rejected(&context, Cfg { offer_second: true, take: 1000, change: false, ..Cfg::default() });
}

#[simplex::fuzz]
fn rejects_wrong_offer_asset(context: TestContext<FuzzMode>) {
    rejected(&context, Cfg { offer_asset: OTHER, ..Cfg::default() });
    rejected(&context, Cfg { offer_asset: QUOTE, ..Cfg::default() });
}

#[simplex::fuzz]
fn rejects_wrong_quote_asset(context: TestContext<FuzzMode>) {
    rejected(&context, Cfg { quote_asset: OTHER, ..Cfg::default() });
    rejected(&context, Cfg { quote_asset: BASE, ..Cfg::default() });
    rejected(&context, Cfg { quote_asset: OTHER, take: 1000, change: false, ..Cfg::default() });
}

#[simplex::fuzz]
fn rejects_quote_amount_off_by_one(context: TestContext<FuzzMode>) {
    rejected(&context, Cfg { quote_amount: Some(400 * 3 + 1), ..Cfg::default() });
    rejected(&context, Cfg { quote_amount: Some(400 * 3 - 1), ..Cfg::default() });
    rejected(&context, Cfg { quote_amount: Some(0), ..Cfg::default() });
    rejected(&context, Cfg { quote_amount: Some(3000 + 1), take: 1000, change: false, ..Cfg::default() });
    rejected(&context, Cfg { quote_amount: Some(3000 - 1), take: 1000, change: false, ..Cfg::default() });
}

#[simplex::fuzz]
fn rejects_quote_paid_to_wrong_script(context: TestContext<FuzzMode>) {
    rejected(&context, Cfg { quote_script: taker_script(), ..Cfg::default() });
    rejected(&context, Cfg { quote_script: Script::new_op_return(b"makes"), ..Cfg::default() });
    rejected(&context, Cfg { quote_script: Script::new_op_return(b"makeR"), ..Cfg::default() });
    rejected(&context, Cfg { quote_script: Script::new(), ..Cfg::default() });
    rejected(&context, Cfg { quote_script: taker_script(), take: 1000, change: false, ..Cfg::default() });
}

#[simplex::fuzz]
fn rejects_product_overflowing_64_bits(context: TestContext<FuzzMode>) {
    // the wrapped product is paid, so only the high-word check can reject
    rejected(&context, Cfg { price: 1 << 63, take: 2, ..Cfg::default() });
    rejected(&context, Cfg { price: 1 << 32, take: 1 << 32, avail: 1 << 33, ..Cfg::default() });
    rejected(&context, Cfg { price: u64::MAX, take: 2, ..Cfg::default() });
    rejected(&context, Cfg { price: 1 << 32, take: 1 << 32, avail: 1 << 32, change: false, ..Cfg::default() });
    rejected(&context, Cfg { price: 2, take: (1 << 63) + 1, avail: (1 << 63) + 1, change: false, ..Cfg::default() });
    rejected(&context, Cfg { price: 1 << 63, take: 2, avail: 2, change: false, ..Cfg::default() });
}

#[simplex::fuzz]
fn rejects_change_with_wrong_amount(context: TestContext<FuzzMode>) {
    rejected(&context, Cfg { left_amount: Some(601), ..Cfg::default() });
    rejected(&context, Cfg { left_amount: Some(599), ..Cfg::default() });
    rejected(&context, Cfg { left_amount: Some(0), ..Cfg::default() });
    rejected(&context, Cfg { left_amount: Some(1), take: 1000, ..Cfg::default() });
    rejected(&context, Cfg { left_amount: Some(999), take: 0, ..Cfg::default() });
}

#[simplex::fuzz]
fn rejects_change_with_wrong_asset(context: TestContext<FuzzMode>) {
    rejected(&context, Cfg { left_asset: QUOTE, ..Cfg::default() });
    rejected(&context, Cfg { left_asset: OTHER, ..Cfg::default() });
}

#[simplex::fuzz]
fn rejects_change_underflow(context: TestContext<FuzzMode>) {
    // take > available; the wrapped difference is what the change output carries
    rejected(&context, Cfg { take: 1001, price: 1, ..Cfg::default() });
    rejected(&context, Cfg { take: u64::MAX, price: 1, ..Cfg::default() });
    rejected(&context, Cfg { take: 1, avail: 0, price: 1, ..Cfg::default() });
}

#[simplex::fuzz]
fn rejects_partial_take_without_change(context: TestContext<FuzzMode>) {
    rejected(&context, Cfg { take: 400, change: false, ..Cfg::default() });
    rejected(&context, Cfg { take: 999, change: false, ..Cfg::default() });
    rejected(&context, Cfg { take: 1001, change: false, price: 1, ..Cfg::default() });
    rejected(&context, Cfg { take: 0, change: false, ..Cfg::default() });
}
