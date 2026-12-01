mod common;

use common::{Input, Output, Spend, Tx, sha256};
use simplex::simplicityhl::simplicity::bitcoin::secp256k1::{Scalar, Secp256k1, XOnlyPublicKey};
use std::cell::Cell;

const SOURCE: &str = include_str!("../simf/contract.simf");

// Asset tags (32 bytes each).
const CA: u8 = 0xa1; // collateral asset
const PA: u8 = 0xb2; // principal asset
const LN: u8 = 0xc3; // lender NFT
const BN: u8 = 0xd4; // borrower NFT
const EXTRA: u8 = 0xe5; // unrelated asset

// Deployment parameters: C=1_000_000, P=100_000, R=1000bps => I=10_000, T=110_000, Q(I)=1_000.
const C: u64 = 1_000_000;
const P: u64 = 100_000;
const T: u64 = 110_000;
const E: u32 = 800_000;
const INTERNAL: &str = "50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0";

// Vault / principal-output scripts; their hashes are the LA, LF, FA, FF, PH parameters.
const LA_SCRIPT: [u8; 1] = [0x51];
const LF_SCRIPT: [u8; 1] = [0x52];
const FA_SCRIPT: [u8; 1] = [0x53];
const FF_SCRIPT: [u8; 1] = [0x54];
const PH_SCRIPT: [u8; 1] = [0x55];
// Unconstrained script for NFT inputs.
const PLAIN: [u8; 1] = [0x51];
// Null-datum (burn) script: OP_RETURN OP_1.
const BURN_SCRIPT: [u8; 2] = [0x6a, 0x51];

const ACCEPT: &str = "Left(Left(()))";
const CANCEL: &str = "Left(Right(()))";

fn lit(bytes: &[u8]) -> String {
    format!("0x{}", hex::encode(bytes))
}

fn base<'a>() -> Spend<'a> {
    Spend::new(SOURCE)
        .param("CA", &lit(&[CA; 32]))
        .param("C", &C.to_string())
        .param("PA", &lit(&[PA; 32]))
        .param("P", &P.to_string())
        .param("R", "1000")
        .param("E", &E.to_string())
        .param("BN", &lit(&[BN; 32]))
        .param("LN", &lit(&[LN; 32]))
        .param("PH", &lit(&sha256(&PH_SCRIPT)))
        .param("LA", &lit(&sha256(&LA_SCRIPT)))
        .param("LF", &lit(&sha256(&LF_SCRIPT)))
        .param("FA", &lit(&sha256(&FA_SCRIPT)))
        .param("FF", &lit(&sha256(&FF_SCRIPT)))
}

// ---- independent taproot computation (BIP341 tagged hashes, Schnorr tweak) ----

fn tagged(tag: &str, parts: &[&[u8]]) -> [u8; 32] {
    let t = sha256(tag.as_bytes());
    let mut msg = Vec::new();
    msg.extend_from_slice(&t);
    msg.extend_from_slice(&t);
    for part in parts {
        msg.extend_from_slice(part);
    }
    sha256(&msg)
}

fn tap_branch(a: [u8; 32], b: [u8; 32]) -> [u8; 32] {
    let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
    tagged("TapBranch/elements", &[&lo[..], &hi[..]])
}

// Leaf of a state field: tapdata over the zero-extended 32-byte big-endian value.
fn state_leaf(value: u64) -> [u8; 32] {
    let mut word = [0u8; 32];
    word[24..].copy_from_slice(&value.to_be_bytes());
    tagged("TapData", &[&word[..]])
}

fn tap_tweak(root: [u8; 32]) -> [u8; 32] {
    let internal = hex::decode(INTERNAL).unwrap();
    let tweak = tagged("TapTweak/elements", &[&internal[..], &root[..]]);
    let secp = Secp256k1::new();
    let key = XOnlyPublicKey::from_slice(&internal).unwrap();
    let scalar = Scalar::from_be_bytes(tweak).unwrap();
    key.add_tweak(&secp, &scalar).unwrap().0.serialize()
}

// Script bytes 0x5120 || tweaked_x for state (active, debt). Its SHA256 is S(active, debt).
fn state_script(tapleaf: [u8; 32], active: bool, debt: u64) -> Vec<u8> {
    let root = tap_branch(
        tap_branch(tapleaf, state_leaf(active as u64)),
        state_leaf(debt),
    );
    [vec![0x51, 0x20], tap_tweak(root).to_vec()].concat()
}

// The executing leaf's tapleaf hash, read from the native jet in the signed environment.
fn tapleaf() -> [u8; 32] {
    let cell = Cell::new([0u8; 32]);
    let _ = base()
        .message(|env| {
            let bytes = env.jet("tapleaf_hash");
            let arr: [u8; 32] = bytes.try_into().unwrap();
            cell.set(arr);
            [0u8; 32]
        })
        .run();
    cell.get()
}

// ---- transaction builders ----

fn inp(asset: u8, amount: u64, script: &[u8]) -> Input {
    Input { asset: [asset; 32], amount, script: script.to_vec(), ..Default::default() }
}

fn out(asset: u8, amount: u64, script: &[u8]) -> Output {
    Output { asset: [asset; 32], amount, script: script.to_vec() }
}

fn burn(asset: u8, amount: u64) -> Output {
    out(asset, amount, &BURN_SCRIPT)
}

fn tx(inputs: Vec<Input>, outputs: Vec<Output>, index: usize) -> Tx {
    Tx { inputs, outputs, index, ..Default::default() }
}

fn mutated(mut t: Tx, f: impl FnOnce(&mut Tx)) -> Tx {
    f(&mut t);
    t
}

fn run(selector: &str, t: Tx) -> Spend<'static> {
    base().witness("SELECTOR", selector).tx(t)
}

fn accept_tx(t: [u8; 32]) -> Tx {
    tx(
        vec![inp(CA, C, &state_script(t, false, T)), inp(LN, 1, &PLAIN)],
        vec![out(CA, C, &state_script(t, true, T)), out(PA, P, &PH_SCRIPT), out(LN, 1, &LF_SCRIPT)],
        0,
    )
}

fn cancel_tx(t: [u8; 32]) -> Tx {
    tx(
        vec![inp(CA, C, &state_script(t, false, T)), inp(LN, 1, &PLAIN), inp(BN, 1, &PLAIN)],
        vec![burn(LN, 1), burn(BN, 1)],
        0,
    )
}

// Liquidation of the untouched loan (debt T), executing at input 0.
fn liquidate_tx(t: [u8; 32], debt: u64) -> Tx {
    tx(
        vec![inp(CA, C, &state_script(t, true, debt)), inp(LN, 1, &PLAIN)],
        vec![burn(LN, 1)],
        0,
    )
}

// First installment x = 11_000 at debt T: paid = 0, so vault outputs 2 and 3 are created.
// Lender share 10_000 at LA; protocol share 1_000 at FF; collateral 900_000 at S(true, 99_000).
fn partial_first(t: [u8; 32]) -> Tx {
    tx(
        vec![
            inp(BN, 1, &PLAIN),
            inp(CA, C, &state_script(t, true, T)),
            inp(EXTRA, 1, &PLAIN),
            inp(EXTRA, 1, &PLAIN),
        ],
        vec![
            out(BN, 1, &LF_SCRIPT),
            out(CA, 900_000, &state_script(t, true, 99_000)),
            out(PA, 10_000, &LA_SCRIPT),
            out(PA, 1_000, &FF_SCRIPT),
        ],
        1,
    )
}

// Second installment x = 11_000 at debt 99_000: paid = 11_000 > 0, protocol already final.
fn partial_second(t: [u8; 32]) -> Tx {
    tx(
        vec![
            inp(BN, 1, &PLAIN),
            inp(CA, 900_000, &state_script(t, true, 99_000)),
            inp(PA, 10_000, &LA_SCRIPT),
        ],
        vec![
            out(BN, 1, &PLAIN),
            out(CA, 800_000, &state_script(t, true, 88_000)),
            out(PA, 21_000, &LA_SCRIPT),
        ],
        1,
    )
}

// Full repayment at debt 88_000 (paid = 22_000, protocol already final).
fn full_after_second(t: [u8; 32]) -> Tx {
    tx(
        vec![
            inp(BN, 1, &PLAIN),
            inp(CA, 800_000, &state_script(t, true, 88_000)),
            inp(PA, 21_000, &LA_SCRIPT),
        ],
        vec![burn(BN, 1), out(PA, 109_000, &LF_SCRIPT)],
        1,
    )
}

// Full repayment at debt T in one payment (paid = 0).
fn full_fresh(t: [u8; 32]) -> Tx {
    tx(
        vec![
            inp(BN, 1, &PLAIN),
            inp(CA, C, &state_script(t, true, T)),
            inp(EXTRA, 1, &PLAIN),
            inp(EXTRA, 1, &PLAIN),
        ],
        vec![burn(BN, 1), out(PA, 109_000, &LF_SCRIPT), out(PA, 1_000, &FF_SCRIPT)],
        1,
    )
}

// Full repayment at debt 109_995 (paid = 5, protocol_paid = 0 < Q(I)): protocol vault is checked.
// Protocol share this step 999 (floor of 9_995/10); successor stays FA since 999 != 1_000.
fn full_protocol_active(t: [u8; 32]) -> Tx {
    tx(
        vec![
            inp(BN, 1, &PLAIN),
            inp(CA, 999_955, &state_script(t, true, 109_995)),
            inp(PA, 10_000, &LA_SCRIPT),
            inp(PA, 1_000, &FA_SCRIPT),
        ],
        vec![burn(BN, 1), out(PA, 118_996, &LF_SCRIPT), out(PA, 1_999, &FA_SCRIPT)],
        1,
    )
}

// ---- acceptance ----

#[test]
fn acceptance_accepts_and_ignores_unrequested_fields() {
    let t = tapleaf();
    run(ACCEPT, accept_tx(t)).accepts();
    let mut extra = accept_tx(t);
    extra.outputs.push(out(EXTRA, 5, &[0x77]));
    extra.inputs.push(inp(EXTRA, 9, &[0x78]));
    extra.inputs[1].script = vec![0x79];
    extra.outputs[2].script = vec![0x7a];
    extra.version = 1;
    extra.locktime = 123;
    run(ACCEPT, extra).accepts();
}

#[test]
fn acceptance_rejects_each_mismatch() {
    let t = tapleaf();
    let cases = vec![
        mutated(accept_tx(t), |x| x.inputs[0].script = state_script(t, true, T)),
        mutated(accept_tx(t), |x| x.outputs[0].script = state_script(t, false, T)),
        mutated(accept_tx(t), |x| x.inputs[0].amount = C - 1),
        mutated(accept_tx(t), |x| x.outputs[0].amount = C - 1),
        mutated(accept_tx(t), |x| x.outputs[1].amount = P - 1),
        mutated(accept_tx(t), |x| x.outputs[1].script = LF_SCRIPT.to_vec()),
        mutated(accept_tx(t), |x| x.outputs[1].asset = [LN; 32]),
        mutated(accept_tx(t), |x| x.inputs[1].amount = 2),
        mutated(accept_tx(t), |x| x.inputs[1].asset = [PA; 32]),
        mutated(accept_tx(t), |x| x.outputs[2].amount = 2),
        mutated(accept_tx(t), |x| {
            x.outputs.pop();
        }),
        mutated(accept_tx(t), |x| x.index = 1),
    ];
    for case in cases {
        run(ACCEPT, case).rejects();
    }
}

// ---- cancellation ----

#[test]
fn cancellation_accepts_and_rejects_mismatches() {
    let t = tapleaf();
    run(CANCEL, cancel_tx(t)).accepts();
    let mut extra = cancel_tx(t);
    extra.outputs.push(out(EXTRA, 7, &[0x77]));
    run(CANCEL, extra).accepts();

    let cases = vec![
        mutated(cancel_tx(t), |x| x.outputs[0] = out(LN, 1, &LF_SCRIPT)),
        mutated(cancel_tx(t), |x| x.outputs[1] = burn(BN, 2)),
        mutated(cancel_tx(t), |x| x.outputs.pop().map(|_| ()).unwrap()),
        mutated(cancel_tx(t), |x| x.inputs[2].asset = [LN; 32]),
        mutated(cancel_tx(t), |x| x.inputs[0].script = state_script(t, true, T)),
        mutated(cancel_tx(t), |x| x.index = 1),
    ];
    for case in cases {
        run(CANCEL, case).rejects();
    }
}

// ---- liquidation ----

#[test]
fn liquidation_height_lock_is_a_lower_bound() {
    let t = tapleaf();
    let sel = "Right(Right(110000))";
    let at = |locktime: u32| {
        let mut x = liquidate_tx(t, T);
        x.locktime = locktime;
        x
    };
    run(sel, at(E)).accepts();
    run(sel, at(E + 1)).accepts();
    run(sel, at(E - 1)).rejects();
    run(sel, at(0)).rejects();
    // Timestamp-range lock time: effective height is zero.
    run(sel, at(500_000_001)).rejects();

    // One nonfinal input is enough; all final sequences disable the lock.
    let mut mixed = at(E);
    mixed.inputs[1].sequence = 0xffff_ffff;
    run(sel, mixed).accepts();
    let mut all_final = at(E);
    all_final.inputs[0].sequence = 0xffff_ffff;
    all_final.inputs[1].sequence = 0xffff_ffff;
    run(sel, all_final).rejects();
}

#[test]
fn liquidation_rejects_mismatches() {
    let t = tapleaf();
    let sel = "Right(Right(110000))";
    let mut ok = liquidate_tx(t, T);
    ok.locktime = E;
    run(sel, ok.clone()).accepts();

    run("Right(Right(109999))", ok.clone()).rejects(); // wrong debt -> wrong collateral script
    run(sel, mutated(ok.clone(), |x| x.outputs[0] = out(LN, 1, &LF_SCRIPT))).rejects();
    run(sel, mutated(ok.clone(), |x| x.inputs[1].asset = [BN; 32])).rejects();
    run(sel, mutated(ok.clone(), |x| x.inputs[0].script = state_script(t, false, T))).rejects();
    run(sel, mutated(ok, |x| x.index = 1)).rejects();

    // Liquidation after partial repayments uses the reduced debt and collateral.
    let mut later = tx(
        vec![inp(CA, 800_000, &state_script(t, true, 88_000)), inp(LN, 1, &PLAIN)],
        vec![burn(LN, 1)],
        0,
    );
    later.locktime = E;
    run("Right(Right(88000))", later).accepts();
}

// ---- partial repayment ----

#[test]
fn partial_first_installment_accepts_and_rejects() {
    let t = tapleaf();
    let sel = "Right(Left(Left((110000, 11000))))";
    run(sel, partial_first(t)).accepts();

    let cases: Vec<(&str, Tx)> = vec![
        ("x = 0", partial_first(t)),
        ("x = d", partial_first(t)),
        ("collateral out off by one", mutated(partial_first(t), |x| x.outputs[1].amount = 900_001)),
        ("collateral out script", mutated(partial_first(t), |x| x.outputs[1].script = state_script(t, true, T))),
        ("lender out amount", mutated(partial_first(t), |x| x.outputs[2].amount = 10_001)),
        ("lender out script", mutated(partial_first(t), |x| x.outputs[2].script = LF_SCRIPT.to_vec())),
        ("protocol out amount", mutated(partial_first(t), |x| x.outputs[3].amount = 999)),
        ("protocol out script", mutated(partial_first(t), |x| x.outputs[3].script = FA_SCRIPT.to_vec())),
        ("protocol out missing", mutated(partial_first(t), |x| {
            x.outputs.pop();
        })),
        ("BN output not preserved", mutated(partial_first(t), |x| x.outputs[0].amount = 2)),
        ("collateral input short", mutated(partial_first(t), |x| x.inputs[1].amount = C - 1)),
        ("index 0", mutated(partial_first(t), |x| x.index = 0)),
    ];
    for (name, case) in cases {
        let spend_sel = if name == "x = 0" {
            "Right(Left(Left((110000, 0))))"
        } else if name == "x = d" {
            "Right(Left(Left((110000, 110000))))"
        } else {
            sel
        };
        let _ = name;
        run(spend_sel, case).rejects();
    }

    // Debt in selector must match the collateral's state script.
    run("Right(Left(Left((109000, 11000))))", partial_first(t)).rejects();
}

#[test]
fn partial_second_installment_accepts_without_finalized_protocol_vault() {
    let t = tapleaf();
    let sel = "Right(Left(Left((99000, 11000))))";
    // Protocol already final (protocol_paid = Q(I)): no protocol input or output is required.
    run(sel, partial_second(t)).accepts();

    run(sel, mutated(partial_second(t), |x| x.outputs[2].amount = 21_001)).rejects();
    run(sel, mutated(partial_second(t), |x| x.outputs[2].script = LF_SCRIPT.to_vec())).rejects();
    run(sel, mutated(partial_second(t), |x| x.inputs[2].script = LF_SCRIPT.to_vec())).rejects();
    run(sel, mutated(partial_second(t), |x| x.outputs[1].amount = 800_001)).rejects();
    run("Right(Left(Left((99000, 0))))", partial_second(t)).rejects();
}

// ---- full repayment ----

#[test]
fn full_repayment_accepts_and_rejects() {
    let t = tapleaf();
    let sel = "Right(Left(Right(88000)))";
    run(sel, full_after_second(t)).accepts();
    run(sel, mutated(full_after_second(t), |x| x.outputs[1].script = LA_SCRIPT.to_vec())).rejects();
    run(sel, mutated(full_after_second(t), |x| x.outputs[1].amount = 109_001)).rejects();
    run(sel, mutated(full_after_second(t), |x| x.outputs[0] = out(BN, 1, &PLAIN))).rejects();
    run(sel, mutated(full_after_second(t), |x| x.inputs[2].amount = 20_000)).rejects();

    // Paid = 0: lender output at 1 and protocol output at 2, both created.
    let fresh = "Right(Left(Right(110000)))";
    run(fresh, full_fresh(t)).accepts();
    run(fresh, mutated(full_fresh(t), |x| x.outputs[2].script = FA_SCRIPT.to_vec())).rejects();
    run(fresh, mutated(full_fresh(t), |x| x.outputs[1].amount = 108_999)).rejects();

    // Protocol vault still active: input 3 and output 2 are checked.
    let active = "Right(Left(Right(109995)))";
    run(active, full_protocol_active(t)).accepts();
    run(active, mutated(full_protocol_active(t), |x| x.outputs[2].script = FF_SCRIPT.to_vec())).rejects();
    run(active, mutated(full_protocol_active(t), |x| x.outputs[2].amount = 2_000)).rejects();
    run(active, mutated(full_protocol_active(t), |x| x.inputs[3].script = FF_SCRIPT.to_vec())).rejects();
}

#[test]
fn witness_is_required() {
    let t = tapleaf();
    let err = base().tx(accept_tx(t)).run().expect_err("missing selector must not run");
    assert_eq!(err.stage, "satisfaction");
}
