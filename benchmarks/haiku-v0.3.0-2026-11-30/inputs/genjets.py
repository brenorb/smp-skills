import re,collections
S='/private/tmp/claude-501/-Users-brenorb-code-PROJECTS-BLOCKSTREAM-smp-skills/63e87847-b175-4ea0-ab77-53f4a0cce17b/scratchpad/'
jets=[l[4:].strip() for l in open(S+'jets.txt') if l.startswith('JET ')]
fam=collections.OrderedDict(); rest=[]
for j in jets:
    n,sig=j.split('(',1); m=re.match(r'(.*?)_(1|2|4|8|16|32|64)$',n)
    two=re.match(r'(.*?)_(1|2|4|8|16|32|64)_(1|2|4|8|16|32|64)$',n)
    if n.startswith(('sha_256','div_mod_128','linear_','point_verify')) : rest.append(j); continue
    if two: fam.setdefault(('cast',two[1]),[]).append((two[2],two[3],j)); continue
    if m:
        w=int(m[2]); g=sig
        g=re.sub(r'\bu%d\b'%w,'uN',g); g=re.sub(r'\bu%d\b'%(2*w),'u2N',g)
        fam.setdefault(('w',m[1],'('+g),[]).append(w)
    else: rest.append(j)
groups=[('Transaction, inputs, outputs, issuances',r'^(check_lock|current_|input|output|num_|tx_|lock_time|version|genesis|lbtc|reissu|issu|new_iss|total_fee|parse_|calculate|transaction_id|internal_key|script_cmr|tap|build_|sig_all|broken)'),
 ('SHA-256 and hashing helpers',r'^(sha_256|annex_hash|asset_amount_hash|nonce_hash|outpoint_hash)'),
 ('Signatures and secp256k1',r'.*')]
used=set(); out=['# Jets','','Every jet in the compiler, with exact argument and result types, generated from the compiler. Call as `jet::NAME(...)`. A name that is not here does not exist: do not guess one, build it from these and the casts in [language.md](language.md). Search this file for the name or type you need.','','## Integer jets by width','','`N` is the width in the name, `u2N` is twice as wide. There is **no 128-bit or 256-bit arithmetic or comparison** except `eq_256` and `div_mod_128_64`; see "Wide integers" in language.md. `high_N()` and `low_N()` are constants (all ones, all zeros) without arguments: they do not split a value.','','```text']
for k,v in fam.items():
    if k[0]=='w': out.append(f"{k[1]}_N{k[2].replace('(', '(',1)}   N = {', '.join(map(str,sorted(v)))}")
out+=['```','','Pad, extend and truncate: `NAME_FROM_TO(uFROM) -> uTO`','','```text']
for k,v in fam.items():
    if k[0]!='cast': continue
    odd=[j for a,b,j in v if j.split('(',1)[1]!=f'u{a}) -> u{b}']
    good=[f'{a}_{b}' for a,b,j in v if j not in odd]
    if good: out.append(f"{k[1]}_  {' '.join(good)}")
    out+=odd
out+=['```','']
for title,pat in groups:
    sel=[j for j in rest if j not in used and re.match(pat,j)]; used|=set(sel)
    out+=[f'## {title}','','```text']+sorted(sel)+['```','']
open(S+'jets.md','w').write('\n'.join(out))
