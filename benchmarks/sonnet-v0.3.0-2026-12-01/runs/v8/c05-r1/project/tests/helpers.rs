mod common;
use common::{Spend, pubkey};

const A: &str = "0x79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";

fn count(expected: u8, w: &str) -> Spend<'static> {
    let src: &'static str = Box::leak(
        format!(
            "use crate::lib::auth::count_sig; fn main() {{ let s: Option<Signature> = witness::S; assert!(jet::eq_8(count_sig({A}, s), {expected})); }}"
        )
        .into_boxed_str(),
    );
    Spend::new(src).witness("S", w)
}

fn require() -> Spend<'static> {
    Spend::new(&*Box::leak(
        format!("use crate::lib::auth::require_sig; fn main() {{ let s: Signature = witness::S; require_sig({A}, s) }}").into_boxed_str(),
    ))
}

#[test]
fn count_sig_absent_is_zero() {
    count(0, "None").accepts();
    count(1, "None").rejects();
}

#[test]
fn count_sig_valid_is_one() {
    count(1, "Some(@SIG1)").accepts();
    count(0, "Some(@SIG1)").rejects();
}

#[test]
fn count_sig_invalid_or_wrong_key_rejects() {
    count(1, "Some(@INVALID)").rejects();
    count(1, "Some(@SIG2)").rejects();
}

#[test]
fn require_sig_checks() {
    require().witness("S", "@SIG1").accepts();
    require().witness("S", "@SIG2").rejects();
    require().witness("S", "@INVALID").rejects();
}

#[test]
fn keys_match_literals() {
    let src = format!(
        "use crate::lib::keys::{{sender, recipient, escrow}}; fn main() {{ assert!(jet::eq_256(sender(), {})); assert!(jet::eq_256(recipient(), {})); assert!(jet::eq_256(escrow(), {})); }}",
        pubkey(1), pubkey(2), pubkey(3)
    );
    Spend::new(&src).accepts();
    let bad = format!("use crate::lib::keys::sender; fn main() {{ assert!(jet::eq_256(sender(), {})); }}", pubkey(2));
    Spend::new(&bad).rejects();
}

#[test]
fn min_distance_is_1000() {
    Spend::new("use crate::branches::recover::min_distance; fn main() { assert!(jet::eq_16(min_distance(), 1000)); }").accepts();
    Spend::new("use crate::branches::recover::min_distance; fn main() { assert!(jet::eq_16(min_distance(), 999)); }").rejects();
}
