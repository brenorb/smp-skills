//! Acceptance/rejection execution tests for the lending spending predicate.
//! Parameters: CA=asset 0xc0, C=2000, PA=asset 0xa0, P=1000, R=1000 (I=100, T=1100,
//! Q(I)=10), E=500. Expected numbers are computed by hand from the specification:
//! U(300)=545, U(5)=9, U(100)=181, Q(95)=9, Q(5)=0, Q(300)=30, Q(1000)=100.
mod common;
use common::*;

fn ok(c: Case) {
    if let Err(e) = run(&c) {
        panic!("expected acceptance, got: {e}");
    }
}

fn reject(c: Case) {
    match run(&c) {
        Ok(()) => panic!("expected rejection, but the program accepted"),
        Err(e) => assert!(e.starts_with("execution"), "rejected at unexpected stage: {e}"),
    }
}

// ---------- acceptance ----------

fn accept_inputs() -> Vec<Io> {
    vec![io(CA, C, Spk::State(false, 1100)), io(LN, 1, Spk::Raw(ANY))]
}

fn accept_outputs() -> Vec<Io> {
    vec![
        io(CA, C, Spk::State(true, 1100)),
        io(PA, P, Spk::Raw(PH_S)),
        io(LN, 1, Spk::Raw(ANY)),
    ]
}

#[test]
fn acceptance_ok() {
    ok(case(accept_inputs(), accept_outputs(), 0, "Left(Left(()))"));
}

#[test]
fn acceptance_rejects_wrong_collateral_state() {
    let mut o = accept_outputs();
    o[0] = io(CA, C, Spk::State(true, 1000));
    reject(case(accept_inputs(), o, 0, "Left(Left(()))"));
}

#[test]
fn acceptance_rejects_active_input_state() {
    let mut i = accept_inputs();
    i[0] = io(CA, C, Spk::State(true, 1100));
    reject(case(i, accept_outputs(), 0, "Left(Left(()))"));
}

#[test]
fn acceptance_rejects_short_principal() {
    let mut o = accept_outputs();
    o[1] = io(PA, P - 1, Spk::Raw(PH_S));
    reject(case(accept_inputs(), o, 0, "Left(Left(()))"));
}

#[test]
fn acceptance_rejects_wrong_principal_script() {
    let mut o = accept_outputs();
    o[1] = io(PA, P, Spk::Raw(LA_S));
    reject(case(accept_inputs(), o, 0, "Left(Left(()))"));
}

#[test]
fn acceptance_rejects_lender_nft_not_preserved() {
    let mut o = accept_outputs();
    o[2] = io(PA, 1, Spk::Raw(ANY));
    reject(case(accept_inputs(), o, 0, "Left(Left(()))"));
}

#[test]
fn acceptance_rejects_wrong_current_index() {
    reject(case(accept_inputs(), accept_outputs(), 1, "Left(Left(()))"));
}

// ---------- cancellation ----------

fn cancel_inputs() -> Vec<Io> {
    vec![
        io(CA, C, Spk::State(false, 1100)),
        io(LN, 1, Spk::Raw(ANY)),
        io(BN, 1, Spk::Raw(ANY)),
    ]
}

fn cancel_outputs() -> Vec<Io> {
    vec![io(LN, 1, Spk::Null), io(BN, 1, Spk::Null)]
}

#[test]
fn cancellation_ok() {
    ok(case(cancel_inputs(), cancel_outputs(), 0, "Left(Right(()))"));
}

#[test]
fn cancellation_rejects_non_burn_nft_output() {
    let mut o = cancel_outputs();
    o[1] = io(BN, 1, Spk::Raw(ANY));
    reject(case(cancel_inputs(), o, 0, "Left(Right(()))"));
}

#[test]
fn cancellation_rejects_wrong_burn_amount() {
    let mut o = cancel_outputs();
    o[0] = io(LN, 2, Spk::Null);
    reject(case(cancel_inputs(), o, 0, "Left(Right(()))"));
}

#[test]
fn cancellation_rejects_active_collateral() {
    let mut i = cancel_inputs();
    i[0] = io(CA, C, Spk::State(true, 1100));
    reject(case(i, cancel_outputs(), 0, "Left(Right(()))"));
}

// ---------- partial repayment, no interest paid yet (paid = 0) ----------

fn partial_zero_inputs() -> Vec<Io> {
    vec![
        io(BN, 1, Spk::Raw(ANY)),
        io(CA, C, Spk::State(true, 1100)),
        io(PA, 500, Spk::Raw(LA_S)),
        io(PA, 50, Spk::Raw(FA_S)),
    ]
}

fn partial_zero_outputs() -> Vec<Io> {
    vec![
        io(BN, 1, Spk::Raw(ANY)),
        io(CA, 1455, Spk::State(true, 800)),
        io(PA, 290, Spk::Raw(LA_S)),
        io(PA, 10, Spk::Raw(FF_S)),
    ]
}

#[test]
fn partial_repayment_before_interest_ok() {
    ok(case(partial_zero_inputs(), partial_zero_outputs(), 1, "Right(Left(Left((1100,300))))"));
}

#[test]
fn partial_rejects_protocol_output_short() {
    let mut o = partial_zero_outputs();
    o[3] = io(PA, 9, Spk::Raw(FF_S));
    reject(case(partial_zero_inputs(), o, 1, "Right(Left(Left((1100,300))))"));
}

#[test]
fn partial_rejects_collateral_off_by_one() {
    let mut o = partial_zero_outputs();
    o[1] = io(CA, 1456, Spk::State(true, 800));
    reject(case(partial_zero_inputs(), o, 1, "Right(Left(Left((1100,300))))"));
}

#[test]
fn partial_rejects_full_lender_script_when_debt_remains() {
    let mut o = partial_zero_outputs();
    o[2] = io(PA, 290, Spk::Raw(LF_S));
    reject(case(partial_zero_inputs(), o, 1, "Right(Left(Left((1100,300))))"));
}

#[test]
fn partial_rejects_zero_payment() {
    reject(case(partial_zero_inputs(), partial_zero_outputs(), 1, "Right(Left(Left((1100,0))))"));
}

#[test]
fn partial_rejects_payment_equal_to_debt() {
    reject(case(partial_zero_inputs(), partial_zero_outputs(), 1, "Right(Left(Left((1100,1100))))"));
}

// ---------- partial repayment after interest is fully paid ----------

fn partial_full_interest_inputs() -> Vec<Io> {
    vec![
        io(BN, 1, Spk::Raw(ANY)),
        io(CA, 1819, Spk::State(true, 1000)),
        io(PA, 500, Spk::Raw(LA_S)),
        io(PA, 50, Spk::Raw(FA_S)),
    ]
}

fn partial_full_interest_outputs() -> Vec<Io> {
    vec![
        io(BN, 1, Spk::Raw(ANY)),
        io(CA, 1274, Spk::State(true, 700)),
        io(PA, 800, Spk::Raw(LA_S)),
        io(PA, 50, Spk::Raw(FF_S)),
    ]
}

#[test]
fn partial_after_interest_ok() {
    ok(case(partial_full_interest_inputs(), partial_full_interest_outputs(), 1, "Right(Left(Left((1000,300))))"));
}

#[test]
fn partial_after_interest_rejects_short_lender_output() {
    let mut o = partial_full_interest_outputs();
    o[2] = io(PA, 799, Spk::Raw(LA_S));
    reject(case(partial_full_interest_inputs(), o, 1, "Right(Left(Left((1000,300))))"));
}

#[test]
fn partial_after_interest_rejects_collateral_off_by_one() {
    let mut o = partial_full_interest_outputs();
    o[1] = io(CA, 1273, Spk::State(true, 700));
    reject(case(partial_full_interest_inputs(), o, 1, "Right(Left(Left((1000,300))))"));
}

// ---------- partial repayment with protocol fee still accruing ----------

fn partial_fee_inputs() -> Vec<Io> {
    vec![
        io(BN, 1, Spk::Raw(ANY)),
        io(CA, 1991, Spk::State(true, 1095)),
        io(PA, 500, Spk::Raw(LA_S)),
        io(PA, 50, Spk::Raw(FA_S)),
    ]
}

fn partial_fee_outputs() -> Vec<Io> {
    vec![
        io(BN, 1, Spk::Raw(ANY)),
        io(CA, 1446, Spk::State(true, 795)),
        io(PA, 791, Spk::Raw(LA_S)),
        io(PA, 59, Spk::Raw(FA_S)),
    ]
}

#[test]
fn partial_fee_in_progress_ok() {
    ok(case(partial_fee_inputs(), partial_fee_outputs(), 1, "Right(Left(Left((1095,300))))"));
}

#[test]
fn partial_fee_in_progress_rejects_finalized_protocol_script() {
    let mut o = partial_fee_outputs();
    o[3] = io(PA, 59, Spk::Raw(FF_S));
    reject(case(partial_fee_inputs(), o, 1, "Right(Left(Left((1095,300))))"));
}

// ---------- full repayment ----------

#[test]
fn full_repayment_ok() {
    let i = partial_full_interest_inputs();
    // Protocol output (index 2) is unchecked once interest is fully paid.
    let o = vec![
        io(BN, 1, Spk::Null),
        io(PA, 1500, Spk::Raw(LF_S)),
        io(PA, 0, Spk::Raw(ANY)),
    ];
    ok(case(i, o, 1, "Right(Left(Right(1000)))"));
}

#[test]
fn full_repayment_rejects_active_lender_script() {
    let o = vec![
        io(BN, 1, Spk::Null),
        io(PA, 1500, Spk::Raw(LA_S)),
        io(PA, 0, Spk::Raw(ANY)),
    ];
    reject(case(partial_full_interest_inputs(), o, 1, "Right(Left(Right(1000)))"));
}

#[test]
fn full_repayment_rejects_short_lender_output() {
    let o = vec![
        io(BN, 1, Spk::Null),
        io(PA, 1499, Spk::Raw(LF_S)),
        io(PA, 0, Spk::Raw(ANY)),
    ];
    reject(case(partial_full_interest_inputs(), o, 1, "Right(Left(Right(1000)))"));
}

#[test]
fn full_repayment_rejects_non_burn_borrower_nft() {
    let o = vec![
        io(BN, 1, Spk::Raw(ANY)),
        io(PA, 1500, Spk::Raw(LF_S)),
        io(PA, 0, Spk::Raw(ANY)),
    ];
    reject(case(partial_full_interest_inputs(), o, 1, "Right(Left(Right(1000)))"));
}

#[test]
fn full_repayment_with_fee_in_progress_ok() {
    let i = partial_fee_inputs();
    let o = vec![
        io(BN, 1, Spk::Null),
        io(PA, 1586, Spk::Raw(LF_S)),
        io(PA, 59, Spk::Raw(FA_S)),
    ];
    ok(case(i, o, 1, "Right(Left(Right(1095)))"));
}

// ---------- liquidation ----------

fn liquidation_inputs() -> Vec<Io> {
    vec![io(CA, C, Spk::State(true, 1100)), io(LN, 1, Spk::Raw(ANY))]
}

fn liquidation_outputs() -> Vec<Io> {
    vec![io(LN, 1, Spk::Null)]
}

#[test]
fn liquidation_at_threshold_ok() {
    let c = Case { lock_time: E, ..case(liquidation_inputs(), liquidation_outputs(), 0, "Right(Right(1100))") };
    ok(c);
}

#[test]
fn liquidation_rejects_below_threshold() {
    let c = Case { lock_time: E - 1, ..case(liquidation_inputs(), liquidation_outputs(), 0, "Right(Right(1100))") };
    reject(c);
}

#[test]
fn liquidation_rejects_no_height_lock() {
    reject(case(liquidation_inputs(), liquidation_outputs(), 0, "Right(Right(1100))"));
}

#[test]
fn liquidation_rejects_wrong_debt_witness() {
    let c = Case { lock_time: E, ..case(liquidation_inputs(), liquidation_outputs(), 0, "Right(Right(1000))") };
    reject(c);
}

#[test]
fn liquidation_rejects_wrong_burn_amount() {
    let c = Case {
        lock_time: E,
        ..case(liquidation_inputs(), vec![io(LN, 2, Spk::Null)], 0, "Right(Right(1100))")
    };
    reject(c);
}
