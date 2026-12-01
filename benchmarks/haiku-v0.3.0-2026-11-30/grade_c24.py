"""C24: published proofs plus freshly signed stateful proofs; every expectation comes from the independent hashlib model."""
import ast, copy, hashlib, importlib.util, json, os, random, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location('c24model', HERE.parent / 'spec-corrections-2026-10-09/evidence/c24-reference-vectors.py')
M = importlib.util.module_from_spec(spec); spec.loader.exec_module(M)
REPO = Path('/Users/brenorb/code/PROJECTS/BLOCKSTREAM/shrincs-simplicity-verifier')
CACHE = HERE / 'c24-vectors.json'

def published(mode):
    raw = subprocess.run(['git', '-C', str(REPO), 'show', f'{M.PIN}:examples/shrincs/shrincs_main_{mode}.wit'], capture_output=True, check=True).stdout
    v = json.loads(raw)['PROOF']['value']
    return ast.literal_eval(v.replace('Left(', '(').replace('Right(', '(').replace('list!', ''))
def lit(x, is_list=False):
    if isinstance(x, tuple): return '(' + ', '.join(map(lit, x)) + ')'
    if isinstance(x, list): return ('list!' if is_list else '') + '[' + ', '.join(map(lit, x)) + ']'
    return str(x)
def text(mode, p):
    msg, pk, sig, other = p
    s = f'Left(({lit(sig[0])}, {lit(sig[1], True)}, {sig[2]}))' if mode == 'stateful' else f'Right({lit(sig)})'
    return f'({msg}, {lit(pk)}, {s}, {other})'

def signed(q, length, rnd):
    """A fresh stateful signature: real chains, a random authentication path, a ground counter."""
    e, hh, addr = M.encode, M.half_hash, M.address
    seed, other, msg = rnd.getrandbits(128), rnd.getrandbits(128), rnd.getrandbits(256)
    prefix = e(seed, 16) + bytes(48)
    chains = []
    for j in range(64):
        c = [rnd.getrandbits(128)]
        for step in range(3): c.append(hh(prefix + addr(0, 0, 0, 0, q, j, step) + e(c[-1], 16)))
        chains.append(c)
    value = hh(prefix + addr(0, 0, 0, 1, q, 0, 0) + b''.join(e(c[3], 16) for c in chains))
    path = [rnd.getrandbits(128) for _ in range(length)]
    height, right = (1 if q == 207 else (207 - q) % (1 << 32)), q == 207
    for s in path:
        l, r = (s, value) if right else (value, s)
        value = hh(prefix + addr(0, 0, 0, 2, 0, height, 0) + e(l, 16) + e(r, 16)); height = (height + 1) % (1 << 32); right = True
    root = hh(prefix + addr(0, 0, 0, 16, 0, 0, 0) + e(value, 16) + e(other, 16))
    R = rnd.getrandbits(256)
    digest = hh(addr(0, 0, 0, 4, 0, 0, 0) + e(R, 32) + e(seed, 16) + e(root, 16) + e(msg, 32))
    base = hashlib.sha256(addr(0, 0, 0, 3, q, 0, 0) + e(seed, 16) + e(digest, 16))
    for counter in range(1 << 32):
        h = base.copy(); h.update(counter.to_bytes(4, 'big')); d = int.from_bytes(h.digest()[:16], 'big')
        if (d & (0x5555 * 0x0001000100010001_0001000100010001)).bit_count() + 2 * (d >> 1 & (0x5555 * 0x0001000100010001_0001000100010001)).bit_count() == 140: break
    digits = [(d >> (126 - 2 * j)) & 3 for j in range(64)]
    p = (msg, (seed, root), ((R, counter, [c[k] for c, k in zip(chains, digits)]), path, q), other)
    assert M.reconstruct('stateful', p)['accepted']
    return p

def vectors():
    if CACHE.exists(): return json.loads(CACHE.read_text())
    out = []
    def add(label, mode, p): out.append([label, text(mode, p), M.rejected(mode, p)['accepted']])
    for mode in ('stateful', 'stateless'):
        p = published(mode); add(f'published {mode}', mode, p)
        add(f'{mode} message', mode, (p[0] ^ 1, *p[1:])); add(f'{mode} seed', mode, (p[0], (p[1][0] ^ 1, p[1][1]), *p[2:])); add(f'{mode} root', mode, (p[0], (p[1][0], p[1][1] ^ 1), *p[2:])); add(f'{mode} unselected root', mode, (*p[:3], p[3] ^ 1))
        if mode == 'stateful':
            (R, c, el), path, q = p[2]
            for l, s in [('R', ((R ^ 1, c, el), path, q)), ('counter', ((R, c + 1, el), path, q)), ('first element', ((R, c, [el[0] ^ 1] + el[1:]), path, q)), ('last element', ((R, c, el[:-1] + [el[-1] ^ 1]), path, q)), ('q', ((R, c, el), path, q ^ 1)), ('path shorter', ((R, c, el), path[:-1], q)), ('path longer', ((R, c, el), path + [1], q))] + ([('path element', ((R, c, el), [path[0] ^ 1] + path[1:], q))] if path else []): add('stateful ' + l, mode, (*p[:2], s, p[3]))
        else:
            for l in ('R', 'forest secret', 'forest path', 'fifth secret', 'counter0', 'element0', 'layer path', 'counter1', 'element1', 'unused randomness'):
                (R, (first, fifth)), layers = copy.deepcopy(p[2])
                if l == 'R': R ^= 1
                elif l == 'forest secret': first[1] = (first[1][0] ^ 1, first[1][1])
                elif l == 'forest path': first[2][1][21] ^= 1
                elif l == 'fifth secret': fifth[0] = (fifth[0][0] ^ 1, fifth[0][1])
                elif l == 'unused randomness': layers = [((s[0] ^ 1, s[1], s[2]), pa) for s, pa in layers]
                elif l == 'layer path': layers[0][1][11] ^= 1
                else:
                    k = int(l[-1]); (s, pa) = layers[k]; e = list(s[2])
                    if l.startswith('element'): e[5] ^= 1
                    layers[k] = ((s[0], s[1] + (1 if l.startswith('counter') else 0), e), pa)
                add('stateless ' + l, mode, (*p[:2], ((R, (first, fifth)), layers), p[3]))
    rnd = random.Random(24)
    for q, n in [(207, 1), (206, 1), (0, 207), (207, 0), (208, 2), (5, 0), (100, 511)]:
        p = signed(q, n, rnd); add(f'fresh q={q} path={n}', 'stateful', p)
        add(f'fresh q={q} path={n}, wrong other', 'stateful', (*p[:3], p[3] ^ 1))
    CACHE.write_text(json.dumps(out)); return out

def c24(s, engine):
    if len(s.wit) != 1 or s.par: s.checks.append(('single PROOF witness, no parameters', True, False)); return
    n = next(iter(s.wit))
    for label, value, ok in vectors():
        r = engine(s.source, [dict(arguments={}, witnesses={n: value})])
        r = r['results'][0] if 'results' in r else {'accepted': False, 'stage': 'engine'}
        s.checks.append((label, ok, r['accepted'] if r['accepted'] or r.get('stage') == 'execution' else None))
