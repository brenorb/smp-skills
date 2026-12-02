#!/usr/bin/env python3
"""Run every code sample of the skill. check_samples.py SKILL WORKDIR (simplex, regtest binaries and caches on PATH/env)."""
import re, shutil, subprocess, sys
from pathlib import Path
skill, work = Path(sys.argv[1]), Path(sys.argv[2])
blocks = lambda f, lang: re.findall(r'```' + lang + r'\n(.*?)```', (skill / 'references' / f).read_text(), re.S)
def sx(*a, cwd):
    r = subprocess.run(['simplex', *a], cwd=cwd, text=True, capture_output=True); o = re.sub(r'\x1b\[[0-9;]*m', '', r.stdout + r.stderr)
    m = re.findall(r'Summary[^\n]*', o); print(('ok   ' if r.returncode == 0 else 'FAIL ') + ' '.join(a), m[-1] if m else '', '' if r.returncode == 0 else o[-900:]); return r.returncode == 0
def project(name):
    p = work / name; sx('init', name, cwd=work)
    if name != 'p2pk': (p / 'simf/p2pk.simf').unlink()
    (p / 'tests/p2pk_test.rs').unlink(); (p / 'Cargo.toml').write_text((p / 'Cargo.toml').read_text() + 'anyhow = "1"\n\n[dev-dependencies]\nhex = "0.4"\n'); (p / 'tests/common').mkdir(); shutil.copy(skill / 'assets/contract_test_fixture.rs', p / 'tests/common/mod.rs'); return p
ok = []
RUST = blocks('testing.md', 'rust') + (blocks('regtest.md', 'rust') if (skill / 'references/regtest.md').exists() else [])
p = project('contract')   # language, timelocks, modules, std, fixture samples
(p / 'Simplex.toml').write_text((p / 'Simplex.toml').read_text() + '\n' + re.search(r'\[dependencies\]\n\s*std = [^\n]*', (skill / 'SKILL.md').read_text() + (skill / 'references/project.md').read_text())[0].replace('   std', 'std') + chr(10)); ok.append(sx('install', cwd=p))
mods = blocks('project.md', 'simplicityhl')
for b in mods:
    f = p / re.match(r'// (simf/\S+)', b)[1]; f.parent.mkdir(parents=True, exist_ok=True); f.write_text(b)
std = re.findall(r'`(use std::[\w:]+;)`', (skill / 'references/project.md').read_text()); n = 0; t = ['mod common;\nuse common::Spend;\n']
for f in ('language.md', 'timelocks.md'):
    for b in blocks(f, 'simplicityhl'):
        n += 1; t.append(f'#[test] fn s{n}() {{ Spend::new(r##"{b if "fn main" in b else b + chr(10) + "fn main() {}"}"##).accepts(); }}\n')
STATED = [f'std::lib::u64::math::{f}' for f in ('add_64', 'sub_64', 'mul_64', 'div_64', 'gt_64', 'ge_64', 'checked_add_64')] + [f'std::lib::u{w}::comparison::{f}_{w}' for w in (128, 256) for f in ('is_zero', 'lt', 'le', 'gt', 'ge')] + ['std::lib::u128::math::add_128_carry', 'std::lib::u128::math::sub_128_borrow', 'std::lib::u128::math::mul_128_wide', 'std::lib::u128::math::div_mod_128',
    'std::lib::u64::convert::u64_to_u128', 'std::lib::u128::convert::safe_u128_to_u64', 'std::lib::u128::convert::split_u128_into_u64', 'std::lib::asserts::assert_eq_32', 'std::lib::asserts::assert_eq_bool', 'std::lib::asserts::assert_none_8'] + [f'std::lib::binary::{f}' for f in ('not', 'and', 'or', 'xor')] + [f'std::lib::utxo::getters::{m}::get_{k}_{w}_{m}' for m in ('amount', 'asset_id', 'asset_id_with_amount') for k in ('explicit', 'confidential') for w in ('input', 'output', 'current')] + [f'std::lib::utxo::getters::script_hash::get_{w}_script_hash' for w in ('input', 'output')] + ['std::lib::op_return::is_output_op_return', 'std::lib::op_return::assert_output_is_op_return']
if 'std::lib::uN::math' in (skill / 'references/project.md').read_text(): std += [f'use {x};' for x in STATED]
for u in std: n += 1; t.append(f'#[test] fn s{n}() {{ Spend::new("{u} fn main() {{}}").accepts(); }}\n')
t.append('#[test] fn module_contract() { Spend::new(include_str!("../simf/contract.simf")).param("OWNER", "@PK1").witness("SIGNATURE", "@SIG1").accepts(); Spend::new(simplex_contract::artifacts::contract::ContractProgram::SOURCE).param("OWNER", "@PK1").witness("SIGNATURE", "@SIG2").rejects(); }\n')
(p / 'tests/samples.rs').write_text(''.join(t)); ok.append(sx('build', cwd=p)); ok.append(sx('test', '--no-simplex', '--no-fail-fast', cwd=p)); (p / 'tests/samples.rs').unlink()
r = [b for b in RUST if 'fund_and_spend' not in b]; first = next(b for b in r if b.startswith('mod common')); edit = next(b for b in r if 'SurjectionProof' in b); cust = next(b for b in r if 'fn digest' in b)
(p / 'simf/contract.simf').write_text('fn main() { jet::bip_0340_verify((param::OWNER, jet::sig_all_hash()), witness::AUTH) }'); shutil.rmtree(p / 'simf/lib')
(p / 'tests/contract.rs').write_text(first + edit)
(p / 'tests/custom.rs').write_text('mod common;\nuse common::Spend;\nconst SOURCE: &str = "fn main() { let c: Ctx8 = jet::sha_256_ctx_8_add_32(jet::sha_256_ctx_8_init(), jet::inputs_hash()); let c: Ctx8 = jet::annex_hash(jet::sha_256_ctx_8_add_4(c, jet::current_index()), jet::current_annex_hash()); let c: Ctx8 = jet::sha_256_ctx_8_add_32(c, unwrap(jet::output_hash(0))); jet::bip_0340_verify((0x79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798, jet::sha_256_ctx_8_finalize(c)), witness::SIG) }";\n' + cust)
ok.append(sx('build', cwd=p)); ok.append(sx('test', '--no-simplex', '--no-fail-fast', cwd=p)); [x.unlink() for x in (p / 'tests').glob('*.rs')]
(p / 'simf/contract.simf').write_text(blocks('fuzz.md', 'simplicityhl')[0]); (p / 'tests/fuzz.rs').write_text(blocks('fuzz.md', 'rust')[0]); ok.append(sx('build', cwd=p)); ok.append(sx('test', '--fuzz', '--no-fail-fast', cwd=p))
q = project('p2pk'); (q / 'tests/p2pk_test.rs').write_text(next(b for b in RUST if 'fund_and_spend' in b)); shutil.rmtree(q / 'tests/common'); ok.append(sx('build', cwd=q)); ok.append(sx('test', cwd=q))
print('all samples run' if all(ok) else 'SOME FAILED'); sys.exit(not all(ok))
