"""C19/C20 vectors. Selector layout and parameter names are fixed by the requests."""
import re
CO, PR, SE, OP, GR, OT, GT = ('%02x' % k * 32 for k in (2, 3, 4, 5, 6, 7, 8))
BURN = '6a'

def bind(sub, rules):
    """Map each declared parameter to a value by the request's names; None if one is unknown."""
    args = {}
    for n in sub.par:
        for pat, v in rules:
            if re.search(pat, n, re.I):
                args[n] = v; break
        else:
            return None
    return args
def wit(sub):
    sel = [n for n, t in sub.wit.items() if t[0] == 'either']
    sig = [n for n, t in sub.wit.items() if t == ('array', ('u', 8), 64)]
    return (sel[0] if len(sel) == 1 else None), (sig[0] if sig else None)
def inp(asset, amount, script='51', **k): return dict(asset=asset, amount=amount, script=script, **k)
def out(asset, amount, script='52'): return dict(asset=asset, amount=amount, script=script)

def c20(s, engine):
    args = bind(s, [(r'COLLATERAL_PER', '10'), (r'PREMIUM_PER', '3'), (r'EXPIRY', '1600000000'), (r'COLLATERAL', '0x' + CO), (r'PREMIUM', '0x' + PR), (r'SETTLEMENT', '0x' + SE), (r'USER|PUB|PK|KEY', '@PK1')])
    sel, sig = wit(s)
    if args is None or not sel or not sig:
        s.checks.append(('interface follows the request', True, False)); return
    s.args = args
    def go(label, w, env, ok, sg='@SIG1'):
        r = engine(s.source, [dict(env, arguments=args, witnesses={sel: w, sig: sg})])
        r = r['results'][0] if 'results' in r else {'accepted': False, 'stage': 'engine'}
        s.checks.append((label, ok, r['accepted'] if r['accepted'] or r.get('stage') == 'execution' else None))
    c, p = 20, 60
    ins = [inp(CO, 1000), inp(PR, 500)]
    def swap(c=20, change=True): return f'Left(({c}, {str(change).lower()}))'
    chg = [out(CO, 980, '51'), out(PR, 440, '51'), out(SE, 200, '51'), out(CO, 20), out(PR, 60)]
    def mod(base, i, **k): return [dict(o, **k) if j == i else o for j, o in enumerate(base)]
    E = dict(inputs=ins, outputs=chg)
    for i in (0, 1): go(f'swap with change at input {i}', swap(), dict(E, index=i), True)
    go('swap needs no signature', swap(), E, True, '@BAD'); go('swap after expiry', swap(), dict(E, locktime=1700000000), True)
    go('swap at input 2', swap(), dict(E, inputs=ins + [inp(CO, 5)], index=2), False); go('swap input scripts differ', swap(), dict(E, inputs=[ins[0], inp(PR, 500, '53')]), False)
    go('swap input asset not compared', swap(), dict(E, inputs=[inp(OT, 1000), inp(OT, 500)]), True)
    for i, (n, k) in enumerate([('collateral change', CO), ('premium change', PR), ('settlement', SE), ('collateral payout', CO), ('premium payout', PR)]):
        go(f'swap {n} amount', swap(), dict(E, outputs=mod(chg, i, amount=chg[i]['amount'] + 1)), False); go(f'swap {n} asset', swap(), dict(E, outputs=mod(chg, i, asset=OT)), False)
        go(f'swap {n} script', swap(), dict(E, outputs=mod(chg, i, script='54')), i > 2)
    go('swap missing payout', swap(), dict(E, outputs=chg[:4]), False); go('swap extra output', swap(), dict(E, outputs=chg + [out(OT, 4)]), True)
    go('swap settlement remainder', swap(), dict(E, outputs=mod(chg, 2, amount=205)), False); go('swap wrong amount', swap(21), E, False)
    go('swap borrow', swap(1001), dict(E, inputs=[inp(CO, 1000), inp(PR, 5000)], outputs=[out(CO, 2 ** 64 - 1, '51'), out(PR, 1997, '51'), out(SE, 10010, '51'), out(CO, 1001), out(PR, 3003)]), False)
    z = [out(CO, 0, '51'), out(PR, 440, '51'), out(SE, 200, '51'), out(CO, 20), out(PR, 60)]; go('swap zero collateral change', swap(), dict(inputs=[inp(CO, 20), inp(PR, 500)], outputs=z), True)
    nc = [out(SE, 200, '51'), out(CO, 20), out(PR, 60)]; N = dict(inputs=[inp(CO, 20), inp(PR, 60)], outputs=nc)
    go('swap without change', swap(20, False), N, True); go('swap without change, at input 1', swap(20, False), dict(N, index=1), True)
    go('swap without change, collateral left', swap(20, False), dict(N, inputs=[inp(CO, 21), inp(PR, 60)]), False); go('swap without change, premium left', swap(20, False), dict(N, inputs=[inp(CO, 20), inp(PR, 61)]), False)
    for i in range(3): go(f'swap without change output {i}', swap(20, False), dict(N, outputs=mod(nc, i, amount=1)), False)
    go('swap without change settlement script', swap(20, False), dict(N, outputs=mod(nc, 0, script='54')), False)
    big = 2 ** 63; go('premium product overflow', swap(big, False), dict(inputs=[inp(CO, big), inp(PR, (big * 3) % 2 ** 64)], outputs=[out(SE, 0, '51'), out(CO, big), out(PR, (big * 3) % 2 ** 64)]), False)
    w = 'Right(Left(()))'; W = dict(inputs=[inp(SE, 70)], outputs=[out(SE, 70, '54')])
    go('withdrawal', w, W, True)
    for k, env in [('asset in', dict(W, inputs=[inp(CO, 70)])), ('amount', dict(W, outputs=[out(SE, 69)])), ('asset out', dict(W, outputs=[out(CO, 70)])), ('no output', dict(W, outputs=[])), ('index 1', dict(W, inputs=[inp(SE, 70), inp(SE, 70)], index=1))]: go('withdrawal ' + k, w, env, False)
    for x in ('@SIG2', '@BAD'): go(f'withdrawal signature {x}', w, W, False, x)
    go('withdrawal no time check', w, dict(W, sequence=0xffffffff), True); go('withdrawal other utxos', w, dict(W, inputs=[inp(SE, 70), inp(SE, 5)]), True); go('withdrawal altered', w, dict(W, after={'outputs': [out(SE, 70, '55')]}), False)
    r = 'Right(Right(()))'; X = dict(inputs=[inp(CO, 70), inp(PR, 9)], outputs=[out(CO, 70, '54'), out(PR, 9, '55')], locktime=1600000000)
    for i in (0, 1): go(f'reclaim at input {i}', r, dict(X, index=i), True)
    for k, env in [('early', dict(X, locktime=1599999999)), ('final', dict(X, sequence=0xffffffff, inputs=[inp(CO, 70, sequence=0xffffffff), inp(PR, 9, sequence=0xffffffff)])), ('height', dict(X, locktime=1000)), ('collateral asset', dict(X, inputs=[inp(SE, 70), inp(PR, 9)])), ('premium asset', dict(X, inputs=[inp(CO, 70), inp(SE, 9)])), ('script', dict(X, inputs=[inp(CO, 70), inp(PR, 9, '53')])), ('output 0', dict(X, outputs=[out(CO, 69), out(PR, 9)])), ('output 1', dict(X, outputs=[out(CO, 70), out(PR, 8)])), ('output asset', dict(X, outputs=[out(PR, 70), out(PR, 9)])), ('index 2', dict(X, inputs=[inp(CO, 70), inp(PR, 9), inp(CO, 1)], index=2))]: go('reclaim ' + k, r, env, False)
    for x in ('@SIG2', '@BAD'): go(f'reclaim signature {x}', r, X, False, x)
    go('reclaim later', r, dict(X, locktime=1700000000), True)

def c19(s, engine):
    args = bind(s, [(r'COLLATERAL_PER', '10'), (r'SETTLEMENT_PER', '4'), (r'START', '1500000000'), (r'EXPIRY', '1600000000'), (r'OPTION.*(REISS|_RT\b)|REISS.*OPTION|OPTION\w*TOKEN(_ID)?$', '0x' + OT), (r'GRANTOR.*(REISS|_RT\b)|REISS.*GRANTOR|GRANTOR\w*TOKEN(_ID)?$', '0x' + GT), (r'COLLATERAL', '0x' + CO), (r'SETTLEMENT', '0x' + SE), (r'OPTION', '0x' + OP), (r'GRANTOR', '0x' + GR)])
    sel, _ = wit(s)
    if args is None or not sel:
        s.checks.append(('interface follows the request', True, False)); return
    s.args = args
    def go(label, w, env, ok):
        r = engine(s.source, [dict(env, arguments=args, witnesses={sel: w})])
        r = r['results'][0] if 'results' in r else {'accepted': False, 'stage': 'engine'}
        s.checks.append((label, ok, r['accepted'] if r['accepted'] or r.get('stage') == 'execution' else None))
    def mod(base, i, **k): return [dict(o, **k) if j == i else o for j, o in enumerate(base)]
    z = ', '.join(['0'] * 8)
    fw = lambda st: f'Left(Left(({st}, {z})))'
    F = dict(inputs=[inp(OT, 1, issuance=5), inp(GT, 1, issuance=5), inp(CO, 99, '53')], outputs=[out(OT, 1, '51'), out(GT, 1, '51'), out(CO, 50, '51'), out(OP, 5), out(GR, 5)])
    for i in (0, 1): go(f'funding at {i}', fw(20), dict(F, index=i), True)
    go('funding at 2', fw(20), dict(F, index=2), False); go('funding settlement ratio', fw(21), F, False); go('funding settlement quantity', fw(24), F, False)
    for i, n in enumerate(['option token', 'grantor token', 'collateral', 'option', 'grantor']):
        go(f'funding {n} amount', fw(20), dict(F, outputs=mod(F['outputs'], i, amount=2)), False); go(f'funding {n} asset', fw(20), dict(F, outputs=mod(F['outputs'], i, asset=SE)), False); go(f'funding {n} script', fw(20), dict(F, outputs=mod(F['outputs'], i, script='54')), i > 2)
    for i, n in enumerate(['option token', 'grantor token']):
        go(f'funding input {n} asset', fw(20), dict(F, inputs=mod(F['inputs'], i, asset=SE)), False); go(f'funding input {n} amount', fw(20), dict(F, inputs=mod(F['inputs'], i, amount=2)), False); go(f'funding input {n} issuance', fw(20), dict(F, inputs=mod(F['inputs'], i, issuance=6)), False); go(f'funding input {n} script', fw(20), dict(F, inputs=mod(F['inputs'], i, script='54')), False)
    go('funding collateral ratio', fw(20), dict(F, outputs=mod(F['outputs'], 2, amount=51)), False); go('funding extra outputs', fw(20), dict(F, outputs=F['outputs'] + [out(CO, 1)]), True)
    def branch(name, path, lock, burns, extra, asset, per, four):
        def w(ch, n, x, st=None): return path % (f'({str(ch).lower()}, {n}, {x}' + (f', {st}' if four else '') + ')')
        n, x = 3, 3 * per; st = 12
        tail = [out(b, n, BURN) for b in burns] + [out(SE, st, '51') for _ in range(extra)]
        C = dict(inputs=[inp(asset, 100)], outputs=[out(asset, 100 - x, '51')] + tail, locktime=lock or 0); D = dict(inputs=[inp(asset, x)], outputs=tail + [out(OT, 1)], locktime=lock or 0)
        go(f'{name} with change', w(True, n, x, st), C, True); go(f'{name} without change', w(False, n, x, st), D, True)
        go(f'{name} input asset not compared', w(True, n, x, st), dict(C, inputs=[inp(OT, 100)]), True); go(f'{name} at input 1', w(True, n, x, st), dict(C, inputs=[inp(asset, 100), inp(asset, 100)], index=1), False)
        go(f'{name} change script', w(True, n, x, st), dict(C, outputs=mod(C['outputs'], 0, script='54')), False); go(f'{name} change amount', w(True, n, x, st), dict(C, outputs=mod(C['outputs'], 0, amount=1)), False); go(f'{name} change asset', w(True, n, x, st), dict(C, outputs=mod(C['outputs'], 0, asset=OT)), False)
        go(f'{name} without change, value left', w(False, n, x, st), dict(D, inputs=[inp(asset, x + 1)]), False); go(f'{name} ratio', w(True, n + 1, x, st), C, False); go(f'{name} remainder', w(True, n, x + 1, st), dict(C, outputs=mod(C['outputs'], 0, amount=99 - x)), False)
        go(f'{name} zero change', w(True, n, x, st), dict(C, inputs=[inp(asset, x)], outputs=mod(C['outputs'], 0, amount=0)), True); go(f'{name} borrow', w(True, n, x, st), dict(C, inputs=[inp(asset, x - 1)], outputs=mod(C['outputs'], 0, amount=2 ** 64 - 1)), False)
        for i in range(len(tail)):
            for base, off, ch in ((C, 1, True), (D, 0, False)):
                go(f'{name} output {i + off} amount {ch}', w(ch, n, x, st), dict(base, outputs=mod(base['outputs'], i + off, amount=1)), False); go(f'{name} output {i + off} asset {ch}', w(ch, n, x, st), dict(base, outputs=mod(base['outputs'], i + off, asset=OT)), False); go(f'{name} output {i + off} script {ch}', w(ch, n, x, st), dict(base, outputs=mod(base['outputs'], i + off, script='55')), False)
        if lock:
            go(f'{name} early', w(True, n, x, st), dict(C, locktime=lock - 1), False); go(f'{name} final sequence', w(True, n, x, st), dict(C, sequence=0xffffffff), False); go(f'{name} late', w(True, n, x, st), dict(C, locktime=1900000000), True)
        else: go(f'{name} no time check', w(True, n, x, st), dict(C, sequence=0xffffffff), True)
        go(f'{name} zero contracts', w(True, 0, 0, 0), dict(C, outputs=[out(asset, 100, '51')] + [dict(o, amount=0) for o in tail]), True)
    branch('exercise', 'Left(Right(Left(%s)))', 1500000000, [OP], 1, CO, 10, True)
    branch('settlement', 'Left(Right(Right(%s)))', 1500000000, [GR], 0, SE, 4, False)
    branch('expiry', 'Right(Left(%s))', 1600000000, [GR], 0, CO, 10, False)
    branch('cancellation', 'Right(Right(%s))', 0, [OP, GR], 0, CO, 10, False)
