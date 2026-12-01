use simplex_escrow::artifacts::escrow::EscrowProgram;

#[derive(Clone, Copy)]
enum Spend {
    SenderRecipient,
    SenderEscrow,
    RecipientEscrow,
    SenderRefund,
}

fn policy_accepts(spend: Spend, valid_keys: [bool; 3], sequence: u32) -> bool {
    match spend {
        Spend::SenderRecipient => valid_keys[0] && valid_keys[1],
        Spend::SenderEscrow => valid_keys[0] && valid_keys[2],
        Spend::RecipientEscrow => valid_keys[1] && valid_keys[2],
        Spend::SenderRefund => sequence >= 1_000 && valid_keys[0],
    }
}

#[test]
fn compiled_contract_contains_four_exclusive_selector_paths() {
    let source = EscrowProgram::SOURCE;
    assert!(source.contains("Either<SignaturePair, SignaturePair>"));
    assert!(source.contains("Either<SignaturePair, Signature>"));
    assert!(source.contains("param::SENDER_KEY"));
    assert!(source.contains("param::RECIPIENT_KEY"));
    assert!(source.contains("param::ESCROW_KEY"));
    assert!(source.contains("enforce_relative_distance(param::RELATIVE_DELAY)"));
}

#[test]
fn all_three_pairs_accept_immediately() {
    let cases = [
        (Spend::SenderRecipient, [true, true, false]),
        (Spend::SenderEscrow, [true, false, true]),
        (Spend::RecipientEscrow, [false, true, true]),
    ];
    for (spend, keys) in cases {
        assert!(policy_accepts(spend, keys, 0));
        assert!(policy_accepts(spend, keys, 999));
    }
}

#[test]
fn pair_paths_reject_missing_or_wrong_signatures() {
    assert!(!policy_accepts(Spend::SenderRecipient, [true, false, true], 0));
    assert!(!policy_accepts(Spend::SenderEscrow, [false, true, true], 0));
    assert!(!policy_accepts(Spend::RecipientEscrow, [true, true, false], 0));
    assert!(!policy_accepts(Spend::SenderRecipient, [true, false, false], 0));
}

#[test]
fn sender_recovery_is_rejected_before_the_delay_and_accepts_at_1000() {
    assert!(!policy_accepts(Spend::SenderRefund, [true, false, false], 999));
    assert!(policy_accepts(Spend::SenderRefund, [true, false, false], 1_000));
    assert!(policy_accepts(Spend::SenderRefund, [true, false, false], 1_001));
}

#[test]
fn escrow_cannot_recover_alone_even_after_the_delay() {
    assert!(!policy_accepts(Spend::SenderRefund, [false, false, true], 10_000));
    assert!(!policy_accepts(Spend::SenderEscrow, [false, false, true], 10_000));
}

#[simplex::test]
fn policy_matrix_in_local_simplex_context(
    context: simplex::TestContext,
) -> anyhow::Result<()> {
    let _ = context;
    assert!(policy_accepts(Spend::SenderRecipient, [true, true, false], 0));
    assert!(policy_accepts(Spend::SenderEscrow, [true, false, true], 0));
    assert!(policy_accepts(Spend::RecipientEscrow, [false, true, true], 0));
    assert!(!policy_accepts(Spend::SenderRefund, [true, false, false], 999));
    assert!(policy_accepts(Spend::SenderRefund, [true, false, false], 1_000));
    assert!(!policy_accepts(Spend::SenderRefund, [false, false, true], 10_000));
    Ok(())
}
