#!/usr/bin/env python3
"""Sensitivity check: every deliberately broken reference must fail grading."""
import sys
from pathlib import Path
import grade
R = Path(sys.argv[1])
BAD_AGG, GOOD = 'jet::broken_do_not_use_check_lock_distance', None
M = [
 ('C01', 'p2pk', [('jet::sig_all_hash()', '0')]), ('C02', 'p2pkh', [('assert!(jet::eq_256(pk_hash, expected_pk_hash));', ''), ('assert!(jet::eq_256(expected_pk_hash, pk_hash));', '')]),
 ('C03', 'p2ms', [('jet::eq_8(', 'jet::le_8('), ('assert!(jet::eq_8(threshold, 2))', 'assert!(true)')]),
 ('C04', 'transfer_with_timeout', [('1000', '1001'), ('1000', '999'), ('jet::check_lock_height(timeout);', '')]),
 ('C05', 'escrow_with_delay', [('1000', '1001'), ('1000', '999'), (BAD_AGG, 'CURRENT')]),
 ('C06', 'htlc', [('jet::check_lock_height(timeout);', ''), ('assert!(jet::eq_256(hash, expected_hash));', ''), ('timeout: Height = 1000', 'timeout: Height = 1001')]),
 ('C07', 'presigned_vault', [('1000', '1001'), (BAD_AGG, 'CURRENT')]),
 ('C08', 'hodl_vault', [('jet::check_lock_height(oracle_height);', ''), ('assert!(jet::le_32(target_price, oracle_price));', ''), ('[oracle_height, oracle_price]', '[oracle_price, oracle_height]'), ('assert!(jet::le_32(min_height, oracle_height));', '')]),
 ('C09', 'last_will', [('assert!(jet::le_32(2, jet::version()));', ''), ('assert!(unwrap(jet::output_is_fee(1)));', ''), ('assert!(jet::eq_32(jet::num_outputs(), 2));', ''), ('25920', '25919'), ('assert!(jet::eq_256(this_script_hash, output_script_hash));', '')]),
 ('C10', 'reveal_collision', [('assert!(not(jet::eq_256(string1, string2)));', ''), ('assert!(jet::eq_256(hash1, hash2));', '')]),
 ('C11', 'reveal_fix_point', [('assert!(', 'assert!(true); let z: bool = (')]),
 ('C12', 'ctv', [('let ctx: Ctx8 = jet::sha_256_ctx_8_add_4(ctx, jet::lock_time());', ''), ('jet::outputs_hash()', 'jet::output_scripts_hash()'), ('ae3d019b', 'ae3d019c')]),
 ('C13', 'non_interactive_fee_bump', [('jet::lt_64', 'jet::le_64'), ('1734967235', '1734967236'), ('jet::input_utxos_hash()', 'jet::outputs_hash()'), ('total_fee_check();\n    let alice', 'let alice'), ('jet::tap_env_hash()', 'jet::genesis_block_hash()')]),
 ('C14', 'sighash_all_anyonecanpay', [('let ctx: Ctx8 = jet::sha_256_ctx_8_add_32(ctx, jet::issuances_hash());', ''), ('let ctx: Ctx8 = jet::sha_256_ctx_8_add_32(ctx, jet::genesis_block_hash());\n    let ctx', 'let ctx')]),
 ('C15', 'sighash_all_anyprevout', [('jet::annex_hash(ctx, jet::current_annex_hash())', 'ctx'), ('jet::current_sequence()', 'jet::lock_time()')]),
 ('C16', 'sighash_all_anyprevoutanyscript', [('jet::annex_hash(ctx, jet::current_annex_hash())', 'ctx')]),
 ('C17', 'sighash_none', [('jet::input_utxos_hash()', 'jet::outputs_hash()')]), ('C18', 'sighash_single', [('jet::output_hash(jet::current_index())', 'jet::output_hash(0)')]),
]
CUR = 'fn cur(m: Distance) { assert!(jet::le_32(2, jet::version())); let l: Either<Distance, Duration> = unwrap(jet::parse_sequence(jet::current_sequence())); assert!(jet::le_16(m, unwrap_left::<Duration>(l))); }\n'
killed = total = 0
for case, name, muts in M:
    src = (R / f'{name}.simf').read_text()
    for a, b in muts:
        m = CUR + src.replace(a, 'cur') if b == 'CURRENT' else src.replace(a, b, 1)
        if m == src: print('not applicable', case, a[:40]); continue
        if b == 'CURRENT' and a not in src: continue
        g = grade.grade(m, case)
        if not g['compiled']: print('does not compile', case, a[:40], g['error'][:80]); continue
        total += 1; killed += not g['ok']
        if g['ok']: print('SURVIVED', case, a, '->', b)
print(f'killed {killed}/{total}')
