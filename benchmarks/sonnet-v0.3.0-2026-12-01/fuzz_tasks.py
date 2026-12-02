"""Fuzz tasks: a correct contract, what it must guarantee, and planted bugs the agent never sees.

Contracts are the pinned references of the anonymized requests, with their literals turned into
parameters where a fuzz test needs to choose them. `python3 fuzz_tasks.py ENGINE_CHECK` is in grade_fuzz.py.
"""
SIG = 'fn checksig(pk: Pubkey, sig: Signature) { jet::bip_0340_verify((pk, jet::sig_all_hash()), sig) }\n'
TASKS = {
 'F1': dict(split='dev', spec='''A transfer with a timeout. Witness `PATH: Either<Signature, (u256, Signature)>` selects the branch. `Left(sig)`: the sender's signature, only when the effective transaction lock height is at least `TIMEOUT`. `Right((preimage, sig))`: a preimage whose SHA-256 is `HASH`, with the recipient's signature, at any time. Parameters: SENDER, RECIPIENT (x-only keys), HASH (u256), TIMEOUT (u32).''',
  src=SIG + '''fn sha2(data: u256) -> u256 {
    jet::sha_256_ctx_8_finalize(jet::sha_256_ctx_8_add_32(jet::sha_256_ctx_8_init(), data))
}
fn main() {
    let path: Either<Signature, (u256, Signature)> = witness::PATH;
    match path {
        Left(sig: Signature) => {
            jet::check_lock_height(param::TIMEOUT);
            checksig(param::SENDER, sig)
        },
        Right(secret: (u256, Signature)) => {
            let (preimage, sig): (u256, Signature) = secret;
            assert!(jet::eq_256(sha2(preimage), param::HASH));
            checksig(param::RECIPIENT, sig)
        },
    }
}
''', bugs=[('jet::check_lock_height(param::TIMEOUT);', '{ let _: u32 = param::TIMEOUT; };'), ('jet::check_lock_height(param::TIMEOUT);', 'jet::check_lock_height(jet::right_shift_32(1, param::TIMEOUT));'), ('jet::check_lock_height(param::TIMEOUT);', 'jet::check_lock_time(param::TIMEOUT);'),
  ('assert!(jet::eq_256(sha2(preimage), param::HASH));', '{ let _: u256 = preimage; let _: u256 = param::HASH; };'), ('assert!(jet::eq_256(sha2(preimage), param::HASH));', 'assert!(jet::eq_128_stub(sha2(preimage), param::HASH));'), ('checksig(param::RECIPIENT, sig)', '{ let _: u256 = param::RECIPIENT; let _: Signature = sig; }'), ('checksig(param::SENDER, sig)', '{ let _: u256 = param::SENDER; let _: Signature = sig; }'), ('checksig(param::RECIPIENT, sig)', 'checksig(param::SENDER, sig); let _: u256 = param::RECIPIENT;'),
  ('            checksig(param::RECIPIENT, sig)', '            jet::bip_0340_verify((param::RECIPIENT, jet::outputs_hash()), sig)')]),
 'F2': dict(split='dev', spec='''A vault that can only be moved to a fixed destination. No witness and no signature. The vault is input 0. Output 0 must pay exactly input 0's explicit amount, in input 0's explicit asset, to the script whose SHA-256 is `DEST: u256`. The vault must be the executing input at index 0. Other inputs and outputs are unrestricted.''',
  src='''fn explicit(pair: (Asset1, Amount1)) -> (u256, u64) {
    let (asset, amount): (Asset1, Amount1) = pair;
    (unwrap_right::<Point>(asset), unwrap_right::<Point>(amount))
}
fn main() {
    assert!(jet::eq_32(jet::current_index(), 0));
    let (asset_in, amount_in): (u256, u64) = explicit(unwrap(jet::input_amount(0)));
    let (asset_out, amount_out): (u256, u64) = explicit(unwrap(jet::output_amount(0)));
    assert!(jet::eq_256(asset_in, asset_out));
    assert!(jet::eq_64(amount_in, amount_out));
    assert!(jet::eq_256(unwrap(jet::output_script_hash(0)), param::DEST));
}
''', bugs=[('assert!(jet::eq_32(jet::current_index(), 0));', ''), ('assert!(jet::eq_256(asset_in, asset_out));', ''), ('assert!(jet::eq_64(amount_in, amount_out));', ''), ('assert!(jet::eq_64(amount_in, amount_out));', 'assert!(jet::le_64(amount_in, amount_out));'), ('assert!(jet::eq_64(amount_in, amount_out));', 'assert!(jet::le_64(amount_out, amount_in));'), ('jet::eq_256(unwrap(jet::output_script_hash(0)), param::DEST)', 'jet::eq_256(param::DEST, param::DEST)'), ('unwrap(jet::output_amount(0))', 'unwrap(jet::output_amount(1))'), ('unwrap(jet::output_script_hash(0))', 'unwrap(jet::output_script_hash(1))'), ('unwrap(jet::input_amount(0))', 'unwrap(jet::input_amount(1))')]),
 'F3': dict(split='holdout', spec='''A last-will vault. Witness `PATH: Either<Signature, Either<Signature, Signature>>`. `Left(sig)`: the heir's signature, only if the transaction version is at least 2 and the current input's sequence encodes a relative block delay of at least `DELAY: u16` (disable flag clear, block units). `Right(Left(sig))`: the cold key's signature, no other condition. `Right(Right(sig))`: the hot key's signature, with exactly two outputs, output 0 paying the same script as the current input and output 1 a fee output. Parameters: HEIR, COLD, HOT (x-only keys), DELAY (u16).''',
  src=SIG + '''fn enforce_delay(minimum: Distance) {
    assert!(jet::le_32(2, jet::version()));
    let lock: Either<Distance, Duration> = unwrap(jet::parse_sequence(jet::current_sequence()));
    assert!(jet::le_16(minimum, unwrap_left::<Duration>(lock)));
}
fn covenant() {
    assert!(jet::eq_32(jet::num_outputs(), 2));
    assert!(jet::eq_256(jet::current_script_hash(), unwrap(jet::output_script_hash(0))));
    assert!(unwrap(jet::output_is_fee(1)));
}
fn main() {
    let path: Either<Signature, Either<Signature, Signature>> = witness::PATH;
    match path {
        Left(sig: Signature) => {
            enforce_delay(param::DELAY);
            checksig(param::HEIR, sig)
        },
        Right(rest: Either<Signature, Signature>) => match rest {
            Left(sig: Signature) => checksig(param::COLD, sig),
            Right(sig: Signature) => {
                covenant();
                checksig(param::HOT, sig)
            },
        },
    }
}
''', bugs=[('enforce_delay(param::DELAY);', '{ let _: u16 = param::DELAY; };'), ('assert!(jet::le_16(minimum, unwrap_left::<Duration>(lock)));', '{ let _: u16 = minimum; let _: Either<Distance, Duration> = lock; };'), ('jet::le_16(minimum, unwrap_left::<Duration>(lock))', 'jet::lt_16(minimum, unwrap_left::<Duration>(lock))'), ('assert!(jet::eq_32(jet::num_outputs(), 2));', ''), ('assert!(jet::eq_256(jet::current_script_hash(), unwrap(jet::output_script_hash(0))));', ''), ('assert!(unwrap(jet::output_is_fee(1)));', ''), ('checksig(param::HOT, sig)', '{ let _: u256 = param::HOT; let _: Signature = sig; }'), ('checksig(param::COLD, sig)', '{ let _: u256 = param::COLD; let _: Signature = sig; }'), ('checksig(param::HEIR, sig)', 'checksig(param::COLD, sig); let _: u256 = param::HEIR;')]),
 'F4': dict(split='holdout', spec='''A fixed-price swap. No signature; anyone may take it. Witness `TAKE: (u64, bool)` is the amount of the locked asset to take and whether change stays. The offer is input 0 and must be the executing input. It must hold explicit asset `BASE: u256`. Output 0 must pay explicit asset `QUOTE: u256`, amount exactly `take * PRICE: u64` (rejecting if that product does not fit in 64 bits), to the script whose SHA-256 is `MAKER: u256`. With change, output 1 must return explicit BASE, amount `input amount - take` (rejecting underflow), to input 0's own script. Without change, `take` must equal the whole input amount.''',
  src='''fn explicit(pair: (Asset1, Amount1)) -> (u256, u64) {
    let (asset, amount): (Asset1, Amount1) = pair;
    (unwrap_right::<Point>(asset), unwrap_right::<Point>(amount))
}
fn output_is(index: u32, asset: u256, amount: u64, script: u256) {
    let (a, v): (u256, u64) = explicit(unwrap(jet::output_amount(index)));
    assert!(jet::eq_256(a, asset));
    assert!(jet::eq_64(v, amount));
    assert!(jet::eq_256(unwrap(jet::output_script_hash(index)), script));
}
fn main() {
    let (take, change): (u64, bool) = witness::TAKE;
    assert!(jet::eq_32(jet::current_index(), 0));
    let (asset, available): (u256, u64) = explicit(unwrap(jet::input_amount(0)));
    assert!(jet::eq_256(asset, param::BASE));
    let (high, cost): (u64, u64) = <u128>::into(jet::multiply_64(take, param::PRICE));
    assert!(jet::is_zero_64(high));
    output_is(0, param::QUOTE, cost, param::MAKER);
    match change {
        true => {
            let (borrow, left): (bool, u64) = jet::subtract_64(available, take);
            assert!(<u1>::into(jet::complement_1(<bool>::into(borrow))));
            output_is(1, param::BASE, left, jet::current_script_hash())
        },
        false => assert!(jet::eq_64(take, available)),
    }
}
''', bugs=[('assert!(jet::eq_256(asset, param::BASE));', ''), ('output_is(0, param::QUOTE, cost, param::MAKER);', '{ let _: u256 = param::QUOTE; let _: u256 = param::MAKER; let _: u64 = cost; };'), ('false => assert!(jet::eq_64(take, available)),', 'false => assert!(jet::le_64(take, available)),'), ('output_is(1, param::BASE, left, jet::current_script_hash())', '{ let _: u64 = left; }'), ('    assert!(jet::eq_256(a, asset));\n', '    let _: u256 = a; let _: u256 = asset;\n'), ('    assert!(jet::eq_64(v, amount));\n', '    let _: u64 = v; let _: u64 = amount;\n'), ('    assert!(jet::eq_64(v, amount));\n', '    assert!(jet::le_64(v, amount));\n'), ('    assert!(jet::eq_256(unwrap(jet::output_script_hash(index)), script));\n', '    let _: u256 = script;\n'), ('assert!(jet::eq_256(asset, param::BASE));', 'assert!(jet::eq_256(asset, asset));')]),
}
# one planted bug above needs a helper to compile: compares only the low half of the hash
for t in TASKS.values():
    t['bugs'] = [(a, b.replace('jet::eq_128_stub(sha2(preimage), param::HASH)', '{ let (_, x): (u128, u128) = <u256>::into(sha2(preimage)); let (_, y): (u128, u128) = <u256>::into(param::HASH); jet::eq_256(<(u128, u128)>::into((0, x)), <(u128, u128)>::into((0, y))) }')) for a, b in t['bugs']]
