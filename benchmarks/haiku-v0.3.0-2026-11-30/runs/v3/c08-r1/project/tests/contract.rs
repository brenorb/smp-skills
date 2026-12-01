mod common;
use common::{Input, Output, Spend, Tx, sha256};

const SOURCE: &str = include_str!("../simf/contract.simf");

// Test secret 1 is the generator point, i.e. key A (oracle).
// Test secret 2 is key B (owner), since B = 2G x-coordinate.
const ORACLE: &str = "@MSG1";
const WRONG_ORACLE: &str = "@MSG2";

/// Oracle digest: SHA256(BE32(height) || BE32(price)), exactly 8 preimage bytes.
fn oracle_digest(height: u32, price: u32) -> [u8; 32] {
    let mut bytes = height.to_be_bytes().to_vec();
    bytes.extend(price.to_be_bytes());
    assert_eq!(bytes.len(), 8);
    sha256(&bytes)
}

/// Transaction whose effective absolute height lock is `locktime` (nonfinal sequence).
fn lock(locktime: u32) -> Tx {
    Tx { locktime, ..Tx::sequence(0xffff_fffe) }
}

/// Valid report signed by oracle A and owner B, executing a height-locked transaction.
fn vault(height: u32, price: u32) -> Spend<'static> {
    Spend::new(SOURCE)
        .witness("REPORT_HEIGHT", &height.to_string())
        .witness("REPORT_PRICE", &price.to_string())
        .witness("ORACLE_SIG", ORACLE)
        .message(move |_| oracle_digest(height, price))
        .witness("OWNER_SIG", "@SIG2")
        .tx(lock(height))
}

// ---------- acceptance ----------

#[test]
fn accepts_at_exact_boundaries() {
    vault(1000, 100000).accepts();
    vault(1000, 100000).tx(lock(1000)).accepts();
}

#[test]
fn accepts_lock_above_report_height() {
    // Equality is not required: any effective lock >= report height is fine.
    vault(1000, 100000).tx(lock(1001)).accepts();
    vault(1000, 100000).tx(lock(499_999_999)).accepts();
}

#[test]
fn accepts_large_height_and_price() {
    // Largest height lock representable (below the 500000000 time threshold).
    vault(499_999_999, u32::MAX).accepts();
    vault(1000, u32::MAX).accepts();
}

#[test]
fn accepts_unrequested_fields_changing() {
    // Version, outputs and extra inputs are not restricted; the owner signs whatever executes.
    let changed = Tx {
        version: 2,
        outputs: vec![Output { amount: 1, ..Default::default() }, Output::fee(98_999)],
        ..lock(1000)
    };
    vault(1000, 100000).tx(changed).accepts();

    let mut more = lock(1000);
    more.inputs.push(Input { txid: [9; 32], ..Default::default() });
    vault(1000, 100000).tx(more).accepts();
}

// ---------- rejection: height / price thresholds ----------

#[test]
fn rejects_report_height_below_1000() {
    vault(999, 100000).rejects();
    vault(0, 100000).rejects();
}

#[test]
fn rejects_price_below_100000() {
    vault(1000, 99999).rejects();
    vault(1000, 0).rejects();
}

// ---------- rejection: transaction lock ----------

#[test]
fn rejects_lock_below_report_height() {
    vault(1000, 100000).tx(lock(999)).rejects();
    vault(5000, 100000).tx(lock(4999)).rejects();
}

#[test]
fn rejects_final_sequence_disabling_lock() {
    vault(1000, 100000).tx(Tx { locktime: 1000, ..Tx::sequence(0xffff_ffff) }).rejects();
}

#[test]
fn rejects_time_based_locktime() {
    // lock_time >= 500000000 is a timestamp: effective height is zero.
    vault(1000, 100000).tx(lock(500_000_000)).rejects();
}

// ---------- rejection: oracle signature ----------

#[test]
fn rejects_oracle_sig_for_other_height_or_price() {
    // Witness values differ from the values the oracle signed.
    vault(1000, 100000).witness("REPORT_HEIGHT", "1001").rejects();
    vault(1000, 100000).witness("REPORT_PRICE", "100001").rejects();
}

#[test]
fn rejects_oracle_signature_by_other_key() {
    vault(1000, 100000).witness("ORACLE_SIG", WRONG_ORACLE).rejects();
}

#[test]
fn rejects_invalid_oracle_signature() {
    vault(1000, 100000).witness("ORACLE_SIG", "@INVALID").rejects();
}

#[test]
fn rejects_oracle_signature_over_wrong_encoding() {
    // Little-endian fields instead of BE32 must not verify.
    vault(1000, 100000)
        .message(|_| {
            let mut bytes = 1000u32.to_le_bytes().to_vec();
            bytes.extend(100000u32.to_le_bytes());
            sha256(&bytes)
        })
        .rejects();
}

#[test]
fn rejects_oracle_signature_over_unhashed_preimage() {
    // The signed message must be H(preimage), not the 32-byte value padded from it.
    vault(1000, 100000)
        .message(|_| {
            let mut bytes = 1000u32.to_be_bytes().to_vec();
            bytes.extend(100000u32.to_be_bytes());
            bytes.resize(32, 0);
            let mut out = [0u8; 32];
            out.copy_from_slice(&bytes);
            out
        })
        .rejects();
}

// ---------- rejection: owner signature ----------

#[test]
fn rejects_owner_sig_by_other_key() {
    vault(1000, 100000).witness("OWNER_SIG", "@SIG1").rejects();
}

#[test]
fn rejects_invalid_owner_signature() {
    vault(1000, 100000).witness("OWNER_SIG", "@INVALID").rejects();
}

#[test]
fn owner_sig_commits_to_locktime() {
    vault(1000, 100000).signed_tx(lock(1000)).tx(lock(1001)).rejects();
}

#[test]
fn owner_sig_commits_to_outputs() {
    let changed = Tx {
        outputs: vec![Output { amount: 1, ..Default::default() }, Output::fee(98_999)],
        ..lock(1000)
    };
    vault(1000, 100000).signed_tx(lock(1000)).tx(changed).rejects();
}

#[test]
fn owner_sig_commits_to_inputs() {
    let mut more = lock(1000);
    more.inputs.push(Input { txid: [9; 32], ..Default::default() });
    vault(1000, 100000).signed_tx(lock(1000)).tx(more).rejects();
}
