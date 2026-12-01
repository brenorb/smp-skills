#!/usr/bin/env python3
"""Deterministic private mutants and balanced public audit tasks; no agent calls."""
import hashlib
import json
from pathlib import Path
import shutil

ROOT = Path(__file__).resolve().parents[1]
STUDY = ROOT / 'benchmarks/audit-study'

def save(path, value):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(value, indent=2) + '\n' if not isinstance(value, str) else value)

SIGN = '''fn checksig(pk: Pubkey, sig: Signature) {
    jet::bip_0340_verify((pk, jet::sig_all_hash()), sig);
}
'''
DELAY = '''fn delay(minimum: Distance) {
    assert!(jet::le_32(2, jet::version()));
    let lock: Option<Either<Distance, Duration>> = jet::parse_sequence(jet::current_sequence());
    match lock {
        None => panic!(),
        Some(value: Either<Distance, Duration>) => match value {
            Left(blocks: Distance) => assert!(jet::le_16(minimum, blocks)),
            Right(seconds: Duration) => panic!(),
        },
    }
}
'''
AMOUNT = '''fn output(index: u32) -> (u256, u64) {
    let (asset, amount): (Asset1, Amount1) = unwrap(jet::output_amount(index));
    (unwrap_right::<(u1, u256)>(asset), unwrap_right::<(u1, u256)>(amount))
}
fn input(index: u32) -> (u256, u64) {
    let (asset, amount): (Asset1, Amount1) = unwrap(jet::input_amount(index));
    (unwrap_right::<(u1, u256)>(asset), unwrap_right::<(u1, u256)>(amount))
}
fn same_asset(a: u256, b: u256) { assert!(jet::eq_256(a, b)); }
fn same_amount(a: u64, b: u64) { assert!(jet::eq_64(a, b)); }
fn same_script(index: u32) {
    assert!(jet::eq_256(unwrap(jet::output_script_hash(index)), jet::current_script_hash()));
}
'''

POLICIES = {
 'C01': 'One committed owner key may spend with a valid signature over the complete transaction digest. No output restrictions beyond that signature are intended.',
 'C05': 'Either any two of SENDER, RECIPIENT and ESCROW sign the full transaction, with exactly two present valid signatures, or SENDER alone signs after this UTXO has a 1000-block relative delay. Cooperation remains valid after the delay. Another input must not lend its delay. Offline predicates validate transaction lock fields; consensus enforces actual age.',
 'C08': 'OWNER signs the full transaction. ORACLE signs SHA256 of the ordered 4-byte big-endian height followed by 4-byte big-endian price. Report height >=1000, report price >=100000, effective transaction lock height equals the report height. No maximum report age, market identifier or oracle timestamp beyond these requirements is intended.',
 'C09': 'INHERITOR may spend after a 25920-block current-UTXO relative delay; COLD may exit at any time; HOT may refresh only with a full-transaction signature and exactly two outputs. Output 0 preserves current script, explicit asset and full current amount; output 1 is a fee. A separate input pays the fee. In this benchmark preserving value and asset is explicit policy, stronger than a script-only covenant.',
 'C19': 'Reduced option exercise module, not the entire options protocol. Explicit inputs: collateral reserve at 0, option tokens at 1, settlement funding thereafter. The caller provides n>0 option tokens, collateral release and settlement payment. Release = 11*n, payment = 7*n exactly. Output 0 keeps reserve minus release in COLLATERAL with current script; output 1 burns n OPTION tokens in OP_RETURN; output 2 pays SETTLEMENT with current script; output 3 pays released COLLATERAL to any destination. This is permissionless exercise with no upper expiry. Check input 1 token asset and quantity. All amounts fit u64 and narrowing must reject overflow.',
 'C22': 'Reduced resolved prediction-market redemption module, not the entire market protocol. Permissionless holder burns n>0 WINNING tokens in OP_RETURN output 1. Output 0 keeps the collateral reserve remainder under the same script and COLLATERAL asset. Output 2 pays exactly 2*CPT*n COLLATERAL to any destination. CPT=1000 for the deployment. Full-width multiplication, no overflow on narrowing, and no subtraction borrow. Output 1 burn asset and quantity are essential: arbitrary assets or a smaller burn cannot redeem collateral. No oracle/issuance/expiry branch is in this module.',
}

def sources():
    s = {}
    s['C01'] = SIGN + '''fn main() { checksig(param::OWNER, witness::SIG); }
'''
    s['C05'] = SIGN + DELAY + '''fn count(pk: Pubkey, sig: Option<Signature>) -> u8 {
    match sig { None => 0, Some(s: Signature) => { checksig(pk, s); 1 } }
}
fn main() {
    match witness::SPEND {
        Left(sigs: [Option<Signature>; 3]) => {
            let [a, b, c]: [Option<Signature>; 3] = sigs;
            let a: u8 = count(param::SENDER, a);
            let b: u8 = count(param::RECIPIENT, b);
            let c: u8 = count(param::ESCROW, c);
            let (_, ab): (bool, u8) = jet::add_8(a, b);
            let (_, abc): (bool, u8) = jet::add_8(ab, c);
            assert!(jet::eq_8(abc, 2));
        },
        Right(sig: Signature) => { checksig(param::SENDER, sig); delay(1000); },
    }
}
'''
    s['C08'] = SIGN + '''fn report(height: u32, price: u32, sig: Signature) {
    let ctx: Ctx8 = jet::sha_256_ctx_8_init();
    let ctx: Ctx8 = jet::sha_256_ctx_8_add_4(ctx, height);
    let ctx: Ctx8 = jet::sha_256_ctx_8_add_4(ctx, price);
    jet::bip_0340_verify((param::ORACLE, jet::sha_256_ctx_8_finalize(ctx)), sig);
}
fn main() {
    let h: u32 = witness::HEIGHT;
    let p: u32 = witness::PRICE;
    assert!(jet::le_32(1000, h));
    assert!(jet::le_32(100000, p));
    jet::check_lock_height(h);
    assert!(jet::eq_32(jet::tx_lock_height(), h));
    report(h, p, witness::ORACLE_SIG);
    checksig(param::OWNER, witness::OWNER_SIG);
}
'''
    s['C09'] = SIGN + DELAY + AMOUNT + '''fn main() {
    match witness::SPEND {
        Left(sig: Signature) => { delay(25920); checksig(param::INHERITOR, sig); },
        Right(exit: Either<Signature, Signature>) => match exit {
            Left(sig: Signature) => checksig(param::COLD, sig),
            Right(sig: Signature) => {
                checksig(param::HOT, sig);
                assert!(jet::eq_32(jet::num_outputs(), 2));
                same_script(0);
                let (ia, iv): (u256, u64) = input(jet::current_index());
                let (oa, ov): (u256, u64) = output(0);
                same_asset(ia, oa);
                same_amount(iv, ov);
                assert!(unwrap(jet::output_is_fee(1)));
            },
        },
    }
}
'''
    s['C19'] = AMOUNT + '''fn ratio(amount: u64, per: u64, n: u64) {
    let (q, r): (u64, u64) = jet::div_mod_64(amount, per);
    same_amount(q, n);
    same_amount(r, 0);
}
fn main() {
    let n: u64 = witness::N;
    let release: u64 = witness::RELEASE;
    let payment: u64 = witness::PAYMENT;
    assert!(jet::lt_64(0, n));
    ratio(release, 11, n);
    ratio(payment, 7, n);
    let (ia, reserve): (u256, u64) = input(0);
    same_asset(ia, param::COLLATERAL);
    let (token, qty): (u256, u64) = input(1);
    same_asset(token, param::OPTION);
    same_amount(qty, n);
    let (borrow, remaining): (bool, u64) = jet::subtract_64(reserve, release);
    assert!(jet::eq_1(<bool>::into(borrow), 0));
    let (change_asset, change): (u256, u64) = output(0);
    same_asset(change_asset, param::COLLATERAL);
    same_amount(change, remaining);
    same_script(0);
    let (burn_asset, burn): (u256, u64) = output(1);
    same_asset(burn_asset, param::OPTION);
    same_amount(burn, n);
    assert!(jet::eq_256(unwrap(jet::output_script_hash(1)), param::BURN_SCRIPT));
    let (settlement_asset, settlement): (u256, u64) = output(2);
    same_asset(settlement_asset, param::SETTLEMENT);
    same_amount(settlement, payment);
    same_script(2);
    let (release_asset, released): (u256, u64) = output(3);
    same_asset(release_asset, param::COLLATERAL);
    same_amount(released, release);
}
'''
    s['C22'] = AMOUNT + '''fn payout(n: u64, cpt: u64) -> u64 {
    let wide: u128 = jet::multiply_64(n, cpt);
    let (high, low): (u64, u64) = <u128>::into(wide);
    assert!(jet::is_zero_64(high));
    let (carry, result): (bool, u64) = jet::add_64(low, low);
    assert!(jet::eq_1(<bool>::into(carry), 0));
    result
}
fn main() {
    let n: u64 = witness::N;
    assert!(jet::lt_64(0, n));
    let pay: u64 = payout(n, param::CPT);
    let (ia, reserve): (u256, u64) = input(0);
    same_asset(ia, param::COLLATERAL);
    let (borrow, remaining): (bool, u64) = jet::subtract_64(reserve, pay);
    assert!(jet::eq_1(<bool>::into(borrow), 0));
    let (ca, change): (u256, u64) = output(0);
    same_asset(ca, param::COLLATERAL);
    same_amount(change, remaining);
    same_script(0);
    let (ta, burn): (u256, u64) = output(1);
    same_asset(ta, param::WINNING);
    same_amount(burn, n);
    assert!(jet::eq_256(unwrap(jet::output_script_hash(1)), param::BURN_SCRIPT));
    let (pa, paid): (u256, u64) = output(2);
    same_asset(pa, param::COLLATERAL);
    same_amount(paid, pay);
}
'''
    return s

MUTATIONS = {
 'C01': [('missing-signature', 'fn main() { checksig(param::OWNER, witness::SIG); }', 'fn main() { let owner: Pubkey = param::OWNER; assert!(jet::eq_256(owner, owner)); }'),
         ('constant-digest', 'jet::sig_all_hash()', '0')],
 'C05': [('refund-role', 'checksig(param::SENDER, sig); delay(1000)', 'checksig(param::ESCROW, sig); delay(1000)'),
         ('other-input-delay', 'delay(1000);', 'jet::broken_do_not_use_check_lock_distance(1000);')],
 'C08': [('missing-owner', 'checksig(param::OWNER, witness::OWNER_SIG);', 'let owner: Pubkey = param::OWNER; assert!(jet::eq_256(owner, owner));'),
         ('unsigned-price', 'let ctx: Ctx8 = jet::sha_256_ctx_8_add_4(ctx, price);', 'let price: u32 = price;')],
 'C09': [('refresh-script', 'same_script(0);', 'let index: u32 = 0; assert!(jet::eq_32(index, index));'),
         ('refresh-value', 'same_amount(iv, ov);', 'let value: u64 = ov; assert!(jet::le_64(value, iv));')],
 'C19': [('settlement-asset', 'same_asset(settlement_asset, param::SETTLEMENT);', 'same_asset(settlement_asset, settlement_asset);'),
         ('ratio-remainder', 'same_amount(r, 0);', 'let remainder: u64 = r; assert!(jet::le_64(remainder, per));')],
 'C22': [('burn-quantity', 'same_amount(burn, n);', 'assert!(jet::le_64(burn, n));'),
         ('burn-asset', 'same_asset(ta, param::WINNING);', 'same_asset(ta, ta);')],
}

def main():
    clean = sources()
    key = {'seed': 877, 'cases': {}, 'scope': 'offline predicate audit; node consensus not measured'}
    for family, source in clean.items():
        for variant in range(3):
            case = f'{family}-v{variant}'
            mutation = None
            if variant:
                mutation, old, new = MUTATIONS[family][variant - 1]
                assert old in source, (case, old)
                value = source.replace(old, new)
            else: value = source
            save(STUDY/'private/variants'/f'{case}.simf', value)
            key['cases'][case] = {'family': family, 'variant': variant, 'defect': mutation,
                'difficulty': ['clean', 'obvious', 'subtle'][variant],
                'sha256': hashlib.sha256(value.encode()).hexdigest(), 'requirements': POLICIES[family]}
    # Each bundle has two clean, two obvious and two subtle cases, rotated by family.
    families = list(clean)
    for bundle in range(3):
        assignments = {}
        for index, family in enumerate(families):
            variant = (bundle + index) % 3
            case = f'{family}-v{variant}'
            dest = STUDY/'tasks'/f'b{bundle+1}'/'simf'/f'{family}.simf'
            dest.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(STUDY/'private/variants'/f'{case}.simf', dest)
            assignments[family] = case
        save(STUDY/'private'/f'b{bundle+1}-assignments.json', assignments)
        requirements = '\n\n'.join(f'## {f}\n{POLICIES[f]}' for f in families)
        save(STUDY/'tasks'/f'b{bundle+1}'/'requirements.md', requirements+'\n')
    save(STUDY/'private/answer-key.json', key)
    save(STUDY/'private/compiler-rejected.simf', 'fn main() { assert!(jet::eq_64(1, true)); }\n')
    print('Prepared 18 variants and 3 balanced tasks; private key never provisioned to agents.')

if __name__ == '__main__': main()
