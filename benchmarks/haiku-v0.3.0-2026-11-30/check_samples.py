#!/usr/bin/env python3
"""Extract every code sample from the skill and run it in a project: usage check_samples.py SKILL PROJECT."""
import re, sys, shutil
from pathlib import Path
skill, proj = Path(sys.argv[1]), Path(sys.argv[2])
blocks = lambda f, lang: re.findall(r'```' + lang + r'\n(.*?)```', (skill / 'references' / f).read_text(), re.S)
(proj / 'tests/common').mkdir(parents=True, exist_ok=True)
for old in (proj / 'tests').glob('*.rs'): old.unlink()
shutil.copy(skill / 'assets/contract_test_fixture.rs', proj / 'tests/common/mod.rs')
# SimplicityHL samples
out = ['mod common;\n']
n = 0
for f in ('language.md', 'timelocks.md'):
    for b in blocks(f, 'simplicityhl'):
        src = b if 'fn main' in b else b + '\nfn main() {}\n'
        if f == 'language.md' and 'optional_count' in b: src = next(x for x in blocks(f, 'simplicityhl') if 'verify_transaction(pk: Pubkey' in x) + src
        n += 1
        out.append(f'#[test] fn {f[:-3]}_{n}() {{ common::Spend::new(r##"{src}"##).accepts(); }}\n')
(proj / 'tests/simf_samples.rs').write_text(''.join(out))
# testing.md: main sample, then the custom digest sample on a matching contract
t = [b for b in blocks('testing.md', 'rust') if 'fund_and_spend' not in b]
edit = [b for b in t if 'fn confidential_output' in b]; t = [b for b in t if b not in edit]
(proj / 'simf/contract.simf').write_text('fn main() { jet::bip_0340_verify((param::OWNER, jet::sig_all_hash()), witness::AUTH) }\n')
(proj / 'tests/testing_main.rs').write_text(t[0] + ''.join(edit))
custom = ('fn main() { let c: Ctx8 = jet::sha_256_ctx_8_init(); let c: Ctx8 = jet::sha_256_ctx_8_add_32(c, jet::inputs_hash()); let c: Ctx8 = jet::sha_256_ctx_8_add_4(c, jet::current_index()); '
          'let c: Ctx8 = jet::annex_hash(c, jet::current_annex_hash()); let c: Ctx8 = jet::sha_256_ctx_8_add_32(c, unwrap(jet::output_hash(0))); '
          'jet::bip_0340_verify((0x79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798, jet::sha_256_ctx_8_finalize(c)), witness::SIG) }')
(proj / 'tests/testing_custom.rs').write_text('mod common;\nuse common::Spend;\nconst SOURCE: &str = r##"' + custom + '"##;\n' + t[1])
(proj / 'tests/diagnose.rs').write_text(next(b for b in blocks('simplex.md', 'rust') if 'source_compiles' in b))
print(n, 'simf samples,', len(t), 'fixture samples')
