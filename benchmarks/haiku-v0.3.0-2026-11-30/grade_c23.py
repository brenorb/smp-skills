"""C23: seven predicates compared with an independent Python model of the request (u64 wrap, full u128 products)."""
import random, re
W = 1 << 64
A0, A1, LP, XX = ('%02x' % k * 32 for k in (2, 3, 4, 9))
L = 2_000_000_000_000_000
N_, D_, F_ = 3, 1000, 997
KINDS = [('swap_a', r'swap.*_?a$|a_?swap|swap_add_a|reserve_a_swap'), ('swap_b', r'swap.*_?b$|b_?swap|swap_add_b|reserve_b_swap'), ('remove_a', r'(remov\w*|rm)_?(pool_?|reserve_?)?a$|a_?remov'), ('remove_b', r'(remov\w*|rm)_?(pool_?|reserve_?)?b$|b_?remov'), ('lp_add', r'(lp|share).*add|add.*(lp|share)'), ('lp_remove', r'(lp|share).*rem|rem.*(lp|share)'), ('create', r'creat|contract|pool_init|mint')]
def files(project):
    flat = project / 'src/artifacts/simf'
    fs = sorted(flat.rglob('*.simf')) if flat.exists() else sorted((project / 'simf').rglob('*.simf'))
    out = {}
    for kind, pat in KINDS:
        hit = [f for f in fs if re.search(pat, f.stem, re.I) and f not in out.values()]
        if hit: out[kind] = hit[0]
    return out
RULES = [(r'LP_?ASSET|SHARE_?ASSET|ASSET_?LP|LP_?ID|LP_TOKEN', '0x' + LP), (r'ASSET_?(0|A)\b|ASSET_?(0|A)(_|$)', '0x' + A0), (r'ASSET_?(1|B)\b|ASSET_?(1|B)(_|$)', '0x' + A1),
         (r'PREMINT|SUPPLY|LP_TOTAL|^L$', str(L)), (r'FEE_?NUM|^N$|FEE_?N$|NUMER', str(N_)), (r'FEE_?DIFF|^F$|FEE_?F$|DIFF|COMPLEMENT', str(F_)), (r'DENOM|FEE_?DEN|^D$|FEE_?D$', str(D_)),
         (r'USER.*LP|LP.*USER|IN_?USER|USER', '3'), (r'OUT\w*(LP)|LP\w*OUT', '2'), (r'IN\w*LP|LP\w*(IN|RESERVE)', '2'), (r'(OUT|IN)\w*_?(A|0)$|^(A|POOL_?A|RESERVE_?A)_?(IN|OUT)\w*|(A|0)_?(IN|OUT)\w*', '0'), (r'(OUT|IN)\w*_?(B|1)$|^(B|POOL_?B|RESERVE_?B)_?(IN|OUT)\w*|(B|1)_?(IN|OUT)\w*', '1'), (r'ISSU', '0')]
SELF = '51'
def inp(asset, amount, script='53', **k): return dict(asset=asset, amount=amount % W, script=script, **k)
def out(asset, amount, script='54'): return dict(asset=asset, amount=amount % W, script=script)

def model(kind, e, m=0):
    I, O, ix = e['inputs'], e['outputs'], e['index']
    amt = lambda l, i: l[i]['amount']
    asset = lambda l, i, a: l[i]['asset'] == a
    own = lambda i: O[i]['script'] == I[ix]['script']
    try:
        if kind == 'create':
            if I[0].get('issuance') is None: return False
            d0, d1 = amt(O, 0), amt(O, 1)
            return asset(O, 0, A0) and asset(O, 1, A1) and I[0]['issuance'] == L and amt(O, 2) == (L - m) % W and m * m <= d0 * d1 < ((m + 1) % W) ** 2
        if kind in ('swap_a', 'swap_b'):
            a = kind == 'swap_a'
            rin = amt(I, ix); ro = amt(I, 1 if a else 0); n0, n1 = amt(O, 0), amt(O, 1)
            nin, no = (n0, n1) if a else (n1, n0)
            t1, t2, t3 = rin * F_, nin * N_, rin * D_
            return asset(O, 0, A0) and asset(O, 1, A1) and own(0 if a else 1) and max(t1, t2, t3) < W and t1 + t2 < W and (t1 + t2) * no >= t3 * ro
        if kind in ('remove_a', 'remove_b'):
            a = kind == 'remove_a'; r = amt(I, ix); sib = amt(I, 1 if a else 0); n = amt(O, 0 if a else 1); sib2 = amt(O, 1 if a else 0)
            l, l2 = amt(I, 2), amt(O, 2); s, b = (L - l) % W, (l2 - l) % W; p = (r - n) % W
            return asset(O, 0, A0) and asset(O, 1, A1) and own(0 if a else 1) and n < r and asset(I, 3, LP) and p * s <= b * r <= ((p + 1) % W) * s
        if kind == 'lp_add':
            l, l2 = amt(I, ix), amt(O, 2); mm, s = l - l2, (L - l) % W
            r0, r1 = amt(I, 0), amt(I, 1); d0, d1 = (amt(O, 0) - r0) % W, (amt(O, 1) - r1) % W
            return asset(O, 2, LP) and own(2) and l2 < l and d1 * r0 <= d0 * r1 < ((d1 + 1) % W) * r0 and mm * r0 <= d0 * s <= ((mm + 1) % W) * r0
        l, l2 = amt(I, ix), amt(O, 2)
        return asset(O, 2, LP) and own(2) and l < l2 and asset(I, 3, LP) and l2 - l <= amt(I, 3)
    except IndexError:
        return False

def bases():
    """Accepting transactions at and around the exact boundaries of every predicate."""
    B = {}
    def ins(a, b, lp, u, own): return [inp(A0, a, SELF if own == 0 else '53'), inp(A1, b, SELF if own == 1 else '53'), inp(LP, lp, SELF if own == 2 else '53'), inp(LP, u)]
    B['create'] = [(dict(index=0, inputs=[inp(XX, 5, '53', issuance=L), inp(A0, 9)], outputs=[out(A0, d0), out(A1, d1), out(LP, L - m), out(LP, m)]), m) for d0, d1, m in [(100, 400, 200), (101, 399, 200), (1, 1, 1), (0, 5, 0), (W - 1, W - 1, W - 1), (W - 1, W - 2, W - 2), (3, 3, 2), (100, 400, 201), (2 ** 33, 2 ** 33, 2 ** 33)]]
    sw = []
    for r0, r1, n0, n1 in [(10 ** 6, 10 ** 6, 10 ** 6 + 1000, 999_998), (10 ** 6, 10 ** 6, 10 ** 6 + 1000, 999_997), (10 ** 6, 10 ** 6, 10 ** 6, 10 ** 6), (10 ** 6, 10 ** 6, 2 * 10 ** 6, 2 * 10 ** 6), (10 ** 6, 5 * 10 ** 6, 10 ** 6 + 10 ** 6, 4985044), (10 ** 6, 5 * 10 ** 6, 10 ** 6 + 10 ** 6, 4985045), (0, 7, 0, 0), (W // D_, 5, W // D_, 5), (W // D_ + 1, 5, W // D_ + 1, 5), (10 ** 6, 10 ** 6, W // N_, 1), (10 ** 6, 10 ** 6, W // N_ + 1, 1), (10 ** 16, 10 ** 18, 10 ** 16, 10 ** 18), (10 ** 16, 10 ** 18, 10 ** 16, 10 ** 18 - 1), (18 * 10 ** 15, 5, W // N_ , 5)]: sw.append((r0, r1, n0, n1))
    B['swap_a'] = [(dict(index=0, inputs=ins(r0, r1, 9, 9, 0), outputs=[out(A0, n0, SELF), out(A1, n1), out(LP, 1)]), 0) for r0, r1, n0, n1 in sw]
    B['swap_b'] = [(dict(index=1, inputs=ins(r1, r0, 9, 9, 1), outputs=[out(A0, n1), out(A1, n0, SELF), out(LP, 1)]), 0) for r0, r1, n0, n1 in sw]
    rem = []
    for r, s, b in [(10 ** 6, 1000, 10), (999_983, 1000, 7), (10 ** 6, 10 ** 12, 333), (5, 1, 1), (10 ** 18, 10 ** 15, 10 ** 14)]:
        p = b * r // s
        for q in (p - 1, p, p + 1): rem.append((r, r - q, L - s, L - s + b))
    B['remove_a'] = [(dict(index=0, inputs=ins(r, 77, l, 5, 0), outputs=[out(A0, n, SELF), out(A1, 70), out(LP, l2)]), 0) for r, n, l, l2 in rem]
    B['remove_b'] = [(dict(index=1, inputs=ins(77, r, l, 5, 1), outputs=[out(A0, 70), out(A1, n, SELF), out(LP, l2)]), 0) for r, n, l, l2 in rem]
    add = []
    for r0, r1, s, d0 in [(1000, 4000, 2000, 10), (1000, 3999, 2001, 7), (10 ** 12, 7, 10 ** 12, 10 ** 11), (997, 10007, 5003, 331), (10 ** 18, 10 ** 18, 10 ** 15, 10 ** 17)]:
        d1, m = d0 * r1 // r0, d0 * s // r0
        for x in (-1, 0, 1):
            for y in (-1, 0, 1): add.append((r0, r1, r0 + d0, r1 + d1 + x, L - s, L - s - m - y))
    B['lp_add'] = [(dict(index=2, inputs=ins(r0, r1, l, 5, 2), outputs=[out(A0, n0), out(A1, n1), out(LP, l2, SELF)]), 0) for r0, r1, n0, n1, l, l2 in add] + [(dict(index=2, inputs=ins(0, 0, L, 5, 2), outputs=[out(A0, 5), out(A1, 5), out(LP, L - 5, SELF)]), 0)]
    B['lp_remove'] = [(dict(index=2, inputs=ins(5, 5, l, u, 2), outputs=[out(A0, 1), out(A1, 1), out(LP, l2, SELF)]), 0) for l, l2, u in [(100, 110, 10), (100, 110, 9), (100, 110, 11), (100, 100, 5), (100, 99, 5), (0, 5, 5), (100, 101, 1), (L, L + 3, 3), (100, W - 1, W - 1)]]
    return B

def variants(e):
    """One-field changes; the model decides which of them matter."""
    for side in ('inputs', 'outputs'):
        for i, x in enumerate(e[side]):
            for k, v in (('asset', XX), ('script', '5a'), ('amount', (x['amount'] + 1) % W), ('amount', (x['amount'] - 1) % W)):
                if side == 'inputs' and k == 'script' and i == e['index']: continue
                yield f'{side}{i} {k}', dict(e, **{side: [dict(y, **{k: v}) if j == i else y for j, y in enumerate(e[side])]})
        yield f'{side} extra', dict(e, **{side: e[side] + [dict(asset=XX, amount=5, script='5b')]})
        yield f'{side} last removed', dict(e, **{side: e[side][:-1]})
    for k, v in (('locktime', 12), ('version', 1)): yield k, dict(e, **{k: v})
    if 'issuance' in e['inputs'][0]:
        for v in (L + 1, L - 1): yield f'issuance {v - L}', dict(e, inputs=[dict(e['inputs'][0], issuance=v)] + e['inputs'][1:])
        yield 'no issuance', dict(e, inputs=[{k: v for k, v in e['inputs'][0].items() if k != 'issuance'}] + e['inputs'][1:])

def c23(project, Sub, engine):
    checks = []; found = files(project)
    for kind, _ in KINDS:
        if kind not in found: checks.append((f'{kind}: predicate present', True, False)); continue
        s = Sub(found[kind].read_text())
        if not s.info['compiled']: checks.append((f'{kind}: compiles', True, False)); continue
        args = {}
        for n in s.par:
            v = next((v for p, v in RULES if re.search(p, n, re.I)), None)
            args[n] = v if v is not None else '0'
            if v is None: checks.append((f'{kind}: unknown parameter {n}', True, None))
        w = list(s.wit); specs, meta = [], []
        for b, (e, m) in enumerate(bases()[kind]):
            for label, t in [('base', e), *variants(e)]:
                specs.append(dict(t, arguments=args, witnesses={n: str(m) for n in w})); meta.append((f'{kind} #{b} {label}', model(kind, t, m)))
        r = engine(s.source, specs)
        for (label, ok), x in zip(meta, r.get('results', [{'accepted': False, 'stage': 'engine'}] * len(meta))):
            checks.append((label, ok, x['accepted'] if x['accepted'] or x.get('stage') == 'execution' else None))
    return checks
