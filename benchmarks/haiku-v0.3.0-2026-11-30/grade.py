#!/usr/bin/env python3
"""Independent grading of C01-C18 submissions: executes the unchanged source on real environments.

The witness layout is the submitter's choice, so for each action the grader searches type-correct
witness encodings (and parameter assignments) until a positive transaction accepts, then reuses that
encoding for every other check. A rejection only counts if it happens at execution. C10-C12 have no
reachable positive, so a hash constant or the SHA-256 finalizer is replaced to reach one.
"""
import itertools, json, os, re, subprocess, sys
from pathlib import Path
HERE = Path(__file__).resolve().parent
ENGINE = os.environ.get('HAIKU_GRADER', str(Path.home() / '.cache/haiku-grader-target/release/haiku-grader'))
A = '79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798'
B = 'c6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5'
C = 'f9308a019258c31049344f85f89d5229b531c845836f99b08601f113bce036f9'
C13KEY = '9bef8d556d80e43ae7e0becb3a7e6838b95defe45896ed6075bb9035d06c9964'

def engine(source, specs=(), **kw):
    r = subprocess.run([ENGINE], input=json.dumps({'source': source, 'specs': list(specs), **kw}), text=True, capture_output=True, timeout=600)
    if r.returncode:
        return {'compiled': False, 'error': 'engine: ' + r.stderr[-300:]}
    return json.loads(r.stdout)

# --- types -------------------------------------------------------------------------------------
def parse(t):
    """SimplicityHL resolved type -> ('u', n) | ('bool',) | ('tuple', [..]) | ('array', T, n) | ('opt', T) | ('either', L, R) | ('enum', name)"""
    t = t.strip()
    if t.startswith('('):
        parts = split(t[1:-1])
        return ('tuple', [parse(x) for x in parts]) if parts != [''] else ('tuple', [])
    if t.startswith('['):
        inner, n = t[1:-1].rsplit(';', 1)
        return ('array', parse(inner), int(n))
    m = re.match(r'(Either|Option)<(.*)>$', t)
    if m:
        parts = split(m[2])
        return ('either', parse(parts[0]), parse(parts[1])) if m[1] == 'Either' else ('opt', parse(parts[0]))
    if t == 'bool':
        return ('bool',)
    m = re.match(r'u(\d+)$', t)
    return ('u', int(m[1])) if m else ('enum', t)
def split(s):
    out, depth, cur = [], 0, ''
    for c in s:
        depth += c in '(<['
        depth -= c in ')>]'
        if c == ',' and depth == 0:
            out.append(cur.strip()); cur = ''
        else:
            cur += c
    out.append(cur.strip())
    return [x for x in out if x] or ['']

SIG = ('array', ('u', 8), 64)
def leaf_role(t):
    if t == SIG or t == ('u', 512):
        return 'sig'
    return None

# role values: name -> literal string, grouped by kind
class Pool:
    def __init__(self, sigs=(), words=()):
        self.sigs, self.words = list(sigs), dict(words)      # words: role -> {bitwidth: literal}
def encodings(t, pool, limit=4000):
    """Yield (expression with {role} markers) candidates for one type."""
    if leaf_role(t):
        for s in pool.sigs + ['@BAD']:
            yield '{%s}' % s
    elif t[0] == 'u' or (t[0] == 'array' and t[1] == ('u', 8) and t[2] == 32):
        bits = t[1] if t[0] == 'u' else 256
        any_ = False
        for role, widths in pool.words.items():
            if bits in widths:
                any_ = True
                yield '{%s:%d}' % (role, bits)
        yield '0' if t[0] == 'u' else '0x' + '00' * 32
        if bits <= 8:
            for k in (1, 2, 3)[: 1 if bits == 1 else 3]:
                yield str(k)
    elif t[0] == 'bool':
        yield 'true'; yield 'false'
    elif t[0] == 'tuple':
        for combo in itertools.islice(itertools.product(*[list(itertools.islice(encodings(x, pool), limit)) for x in t[1]]), limit):
            yield '(' + ', '.join(combo) + (',' if len(combo) == 1 else '') + ')'
    elif t[0] == 'array':
        for combo in itertools.islice(itertools.product(list(itertools.islice(encodings(t[1], pool), 12)), repeat=t[2]), limit):
            yield '[' + ', '.join(combo) + ']'
    elif t[0] == 'opt':
        yield 'None'
        for e in encodings(t[1], pool):
            yield f'Some({e})'
    elif t[0] == 'either':
        for e in encodings(t[1], pool):
            yield f'Left({e})'
        for e in encodings(t[2], pool):
            yield f'Right({e})'
    elif t[0] == 'enum':
        for v, payload in ENUMS.get(t[1], []):
            if payload is None:
                yield f'{t[1]}::{v}'
            else:
                for e in encodings(payload, pool):
                    yield f'{t[1]}::{v}' + (e if payload[0] == 'tuple' else f'({e})')
ENUMS = {}
def read_enums(source):
    ENUMS.clear()
    src = re.sub(r'/\*.*?\*/|//[^\n]*', '', source, flags=re.S)
    alias = {m[1]: m[2].strip() for m in re.finditer(r'type\s+(\w+)\s*=\s*([^;]+);', src)}
    builtin = {'Signature': '[u8; 64]', 'Pubkey': 'u256', 'Message': 'u256', 'Height': 'u32', 'Time': 'u32', 'Distance': 'u16', 'Duration': 'u16', **alias}
    def expand(t):
        for _ in range(5):
            t = re.sub(r'\b(' + '|'.join(map(re.escape, builtin)) + r')\b', lambda m: builtin[m[1]], t)
        return t
    for m in re.finditer(r'enum\s+(\w+)\s*\{(.*?)\}', src, re.S):
        vs = []
        for part in split(m[2]):
            n = re.match(r'(\w+)\s*(\((.*)\))?$', part, re.S)
            if n:
                payload = [parse(expand(x)) for x in split(n[3])] if n[3] else None
                vs.append((n[1], None if payload is None else payload[0] if len(payload) == 1 else ('tuple', payload)))
        ENUMS[m[1]] = vs

def fill(expr, values, words):
    expr = re.sub(r'\{(\w+):(\d+)\}', lambda m: words[m[1]][int(m[2])], expr)
    return re.sub(r'\{([@\w]+)\}', lambda m: values.get(m[1], m[1]), expr)

def literal(n, bits):
    return '0x' + n if isinstance(n, str) else str(n)
def word(v, *bits):
    return {b: literal(v, b) for b in bits}

# --- one submission ----------------------------------------------------------------------------
class Sub:
    def __init__(self, source):
        self.source = source
        read_enums(source)
        self.info = engine(source)
        self.checks = []
        self.args = None
        if self.info['compiled']:
            self.wit = {k: parse(v) for k, v in sorted(self.info['witnesses'].items())}
            self.par = {k: parse(v) for k, v in sorted(self.info['parameters'].items())}
    def find(self, pool, env, params, label, used=(), cap=60000):
        """Search an encoding that accepts in env. used: role markers that must all appear."""
        names = list(self.wit)
        per = [list(itertools.islice(encodings(self.wit[n], pool), 6000)) for n in names]
        argsets = [self.args] if self.args is not None else list(params)
        batch, seen = [], 0
        scored = sorted(itertools.islice(itertools.product(*per), cap), key=lambda c: (-sum(('{%s' % u) in ' '.join(c) for u in used), ' '.join(c).count('{@BAD}')))
        for args in argsets:
            for i in range(0, len(scored), 400):
                chunk = scored[i:i + 400]
                specs = [dict(env, arguments=args, witnesses={n: fill(e, {}, pool.words) for n, e in zip(names, c)}) for c in chunk]
                res = engine(self.source, specs)
                if 'results' not in res:
                    break
                if all(r.get('stage') == 'arguments' for r in res['results']):
                    break
                for c, r in zip(chunk, res['results']):
                    if r['accepted']:
                        self.args = args
                        self.checks.append((label, True, True))
                        return dict(zip(names, c))
        self.checks.append((label, True, False))
        return None
    def check(self, label, enc, env, accept, pool, swap=None, words=None, marks=None):
        """Evaluate with the found encoding. swap: role substitutions; words: changed literals."""
        if enc is None:
            self.checks.append((label, accept, None)); return
        w = {k: dict(v) for k, v in pool.words.items()}
        for k, v in (words or {}).items():
            w[k] = v
        e = {n: fill(x, swap or {}, w) for n, x in enc.items()}
        if marks:
            e = {n: marks(x) for n, x in e.items()}
        r = engine(self.source, [dict(env, arguments=self.args, witnesses=e)])
        r = r['results'][0] if 'results' in r else {'accepted': False, 'stage': 'engine'}
        self.checks.append((label, accept, r['accepted'] if (r['accepted'] or r.get('stage') == 'execution') else None))

FORCE = {'k': 0, 'n': 1}
def paramsets(sub, consts, keys=3):
    full = _paramsets(sub, consts, keys)
    FORCE['n'] = max(FORCE['n'], len(full))
    return [full[FORCE['k'] % len(full)]]
def _paramsets(sub, consts, keys=3):
    """Assign parameters by type: 256-bit from keys/hashes, smaller widths from numeric constants."""
    opts = []
    for n, t in sub.par.items():
        if t == ('u', 256) or t == ('array', ('u', 8), 32):
            lits = ['@PK%d' % i for i in range(1, keys + 1)] + ['0x' + c for c in consts if isinstance(c, str)]
            guess = n.lower()
            lits.sort(key=lambda l: (0 if (('hash' in guess or 'asset' in guess or 'expected' in guess or 'digest' in guess) != l.startswith('@PK')) else 1))
            opts.append(lits)
        elif t[0] == 'u':
            opts.append([str(c) for c in consts if not isinstance(c, str) and c < 2 ** t[1]] or ['0'])
        elif t == ('array', ('u', 256), 3):
            opts.append(['[@PK1, @PK2, @PK3]'])
        else:
            opts.append(['0'])
    sets = [dict(zip(sub.par, c)) for c in itertools.islice(itertools.product(*opts), 5000)]
    distinct = [s for s in sets if len({v for v in s.values() if v.startswith('@PK')}) == sum(v.startswith('@PK') for v in s.values())]
    return (distinct or sets)[:120] or [{}]

S1, S2, S3 = '@SIG1', '@SIG2', '@SIG3'
MUT = {'after': {'outputs': [{'asset': 1, 'amount': 98999, 'script': '52'}, {'asset': 1, 'amount': 1001, 'script': ''}]}}
def sig_checks(s, enc, pool, env, role, others, tag):
    for o in others:
        s.check(f'{tag}: {role} replaced by {o}', enc, env, False, pool, {role: o})
    s.check(f'{tag}: {role} invalid', enc, env, False, pool, {role: '@BAD'})
    s.check(f'{tag}: output altered after signing', enc, dict(env, **MUT), False, pool)

def c01(s):
    p = Pool([S1]); e = s.find(p, {}, paramsets(s, []), 'key A spends', [S1]); sig_checks(s, e, p, {}, S1, [S2, S3], 'A')
    for env in [{'locktime': 5}, {'sequence': 0}, {'version': 1}, {'inputs': [{}, {}]}, {'outputs': []}]:
        s.check(f'unrestricted {env}', e, env, True, p)
def c02(s):
    p = Pool([S1], {'pk': word(A, 256)}); e = s.find(p, {}, paramsets(s, ['132f39a98c31baaddba6525f5d43f2954472097fa15265f45130bfdb70e51def']), 'A spends', [S1, 'pk'])
    sig_checks(s, e, p, {}, S1, [S2], 'A'); s.check('other key with its own signature', e, {}, False, p, {S1: S2}, {'pk': word(B, 256)})
    s.check('other key, A signature', e, {}, False, p, None, {'pk': word(B, 256)}); s.check('unrestricted', e, {'locktime': 5, 'sequence': 0, 'version': 1}, True, p)
def slots(s, p, env, params, tag):
    """Encodings for each two-of-three pair, then slot positions for every presence mask."""
    encs = {}
    for pair, rest in [((S1, S2), S3), ((S1, S3), S2), ((S2, S3), S1)]:
        encs[pair] = s.find(Pool(list(pair), p.words), env, params, f'{tag} {pair}', pair)
    return encs
def splice(encs, want):
    """Build any presence mask from three found pair encodings, by slot position."""
    a, b, c = (encs[k] for k in [(S1, S2), (S1, S3), (S2, S3)])
    if not all((a, b, c)):
        return None
    tok = re.compile(r'Some\(\{(@\w+)\}\)|None')
    out = {}
    for n in a:
        xs = [list(tok.finditer(x[n])) for x in (a, b, c)]
        if not len(xs[0]) == len(xs[1]) == len(xs[2]):
            return None
        if not xs[0]:
            out[n] = a[n]; continue
        repl, pos = [], 0
        for m in zip(*xs):
            owner = next((x[1] for x in m if x[1]), None)
            repl.append(want.get(owner, 'None'))
        text = a[n]; res = ''; last = 0
        for m, r in zip(xs[0], repl):
            res += text[last:m.start()] + r; last = m.end()
        out[n] = res + text[last:]
    return out
def multisig(s, p, env, encs, tag):
    for mask in range(8):
        want = {k: f'Some({k})' for i, k in enumerate([S1, S2, S3]) if mask >> i & 1}
        s.check(f'{tag} presence {mask:03b}', splice(encs, want), env, bin(mask).count('1') == 2, p)
    for i, k in enumerate([S1, S2, S3]):
        want = {x: f'Some({x})' for x in (S1, S2, S3)}; want[k] = 'Some(@BAD)'
        s.check(f'{tag} invalid third {i}', splice(encs, want), env, False, p)
    s.check(f'{tag} swapped slots', splice(encs, {S1: f'Some({S2})', S2: f'Some({S1})'}), env, False, p)
    s.check(f'{tag} altered output', splice(encs, {S1: f'Some({S1})', S2: f'Some({S2})'}), dict(env, **MUT), False, p)
def c03(s):
    p = Pool([S1, S2, S3]); multisig(s, p, {}, slots(s, p, {}, paramsets(s, [2]), 'pair'), 'slots')
def c04(s):
    p = Pool([S1, S2]); par = paramsets(s, [1000]); co = s.find(p, {'sequence': 0xffffffff}, par, 'cooperation', [S1, S2])
    p1 = Pool([S1]); re_ = s.find(p1, {'locktime': 1000}, par, 'recovery', [S1])
    for h in (0, 999, 1000, 5000): s.check(f'cooperation lock {h}', co, {'locktime': h}, True, p); s.check(f'recovery lock {h}', re_, {'locktime': h}, h >= 1000, p1)
    s.check('recovery final sequence', re_, {'locktime': 1000, 'sequence': 0xffffffff}, False, p1); s.check('recovery time lock', re_, {'locktime': 500000000}, False, p1)
    s.check('recovery other input nonfinal', re_, {'locktime': 1000, 'inputs': [{'sequence': 0xffffffff}, {'sequence': 0}]}, True, p1)
    sig_checks(s, co, p, {}, S1, [S3, S2], 'coop'); sig_checks(s, co, p, {}, S2, [S3, S1], 'coop'); sig_checks(s, re_, p1, {'locktime': 1000}, S1, [S2, S3], 'recovery')
AGG = [({'sequence': 999}, False), ({'sequence': 1000}, True), ({'sequence': 1001}, True), ({'sequence': 0}, False), ({'sequence': 0x800003e8}, False), ({'sequence': 0x4003e8}, False),
       ({'sequence': 0xffffffff}, False), ({'sequence': 1000, 'version': 1}, False), ({'sequence': 1000, 'version': 3}, True), ({'sequence': 0x103e8}, True),
       ({'inputs': [{'sequence': 0}, {'sequence': 1000}]}, True), ({'inputs': [{'sequence': 0xffffffff}, {'sequence': 1000}]}, True), ({'inputs': [{'sequence': 0}, {'sequence': 999}]}, False), ({'inputs': [{'sequence': 0}, {'sequence': 0x4003e8}]}, False)]
def c05(s):
    p = Pool([S1, S2, S3]); par = paramsets(s, [1000, 2]); encs = slots(s, p, {'sequence': 0xffffffff}, par, 'coop'); multisig(s, p, {'sequence': 0xffffffff}, encs, 'coop')
    p1 = Pool([S1]); r = s.find(p1, {'sequence': 1000}, par, 'recovery', [S1])
    for env, ok in AGG: s.check(f'recovery {env}', r, env, ok, p1)
    sig_checks(s, r, p1, {'sequence': 1000}, S1, [S2, S3], 'recovery')
H0 = '66687aadf862bd776c8fc18b8e9f8e20089714856ee233b3902a591d0d5f2925'
def c06(s):
    par = paramsets(s, [H0, 1000]); p = Pool([S1], {'pre': word('00' * 32, 256)}); co = s.find(p, {'sequence': 0xffffffff}, par, 'completion', [S1, 'pre'])
    for h in (0, 1000, 5000): s.check(f'completion lock {h}', co, {'locktime': h}, True, p)
    s.check('wrong preimage', co, {}, False, p, None, {'pre': word('00' * 31 + '01', 256)}); sig_checks(s, co, p, {}, S1, [S2, S3], 'completion')
    p2 = Pool([S2]); ca = s.find(p2, {'locktime': 1000}, par, 'cancellation', [S2])
    for h in (0, 999, 1000, 1001): s.check(f'cancellation lock {h}', ca, {'locktime': h}, h >= 1000, p2)
    s.check('cancellation final', ca, {'locktime': 1000, 'sequence': 0xffffffff}, False, p2); s.check('cancellation time lock', ca, {'locktime': 500000000}, False, p2); sig_checks(s, ca, p2, {'locktime': 1000}, S2, [S1, S3], 'cancellation')
def c07(s):
    par = paramsets(s, [1000]); p = Pool([S1]); h = s.find(p, {'sequence': 1000}, par, 'hot', [S1])
    for env, ok in AGG: s.check(f'hot {env}', h, env, ok, p)
    sig_checks(s, h, p, {'sequence': 1000}, S1, [S2, S3], 'hot'); p2 = Pool([S2]); c = s.find(p2, {'sequence': 0xffffffff, 'version': 1}, par, 'cold', [S2])
    for q in (0, 999, 0xffffffff): s.check(f'cold sequence {q}', c, {'sequence': q}, True, p2)
    sig_checks(s, c, p2, {}, S2, [S1, S3], 'cold')
def c08(s):
    def w(h, pr): return {'height': word(h, 32, 64), 'price': word(pr, 32, 64)}
    def env(h, pr, lock=None, **k): return dict(locktime=h if lock is None else lock, message='%08x%08x' % (h, pr), **k)
    O1 = '@MSG1'; p = Pool([O1, S2], w(1000, 100000)); e = s.find(p, env(1000, 100000), paramsets(s, [1000, 100000]), 'valid report', [O1, S2, 'height', 'price'])
    for h, pr in [(1001, 100001), (999, 100000), (1000, 99999), (0, 0), (499999999, 4294967295)]: s.check(f'report {h},{pr}', e, env(h, pr), h >= 1000 and pr >= 100000, p, None, w(h, pr))
    for lk in (0, 999, 1000, 1001, 2000, 500000000): s.check(f'lock {lk}', e, env(1000, 100000, lk), 1000 <= lk < 500000000, p)
    s.check('final sequence', e, env(1000, 100000, sequence=0xffffffff), False, p); s.check('changed price', e, env(1000, 100000), False, p, None, w(1000, 100001)); s.check('changed height', e, env(1000, 100000, 1001), False, p, None, w(1001, 100000))
    s.check('reversed message', e, dict(env(1000, 100000), message='%08x%08x' % (100000, 1000)), False, p); sig_checks(s, e, p, env(1000, 100000), O1, ['@MSG2', S1], 'oracle'); sig_checks(s, e, p, env(1000, 100000), S2, [S1, '@MSG2'], 'owner')
def c09(s):
    par = paramsets(s, [25920, 2]); p1, p2, p3 = Pool([S1]), Pool([S2]), Pool([S3]); i = s.find(p1, {'sequence': 25920}, par, 'inherit', [S1]); c = s.find(p2, {'sequence': 0xffffffff, 'version': 1, 'outputs': [{}, {}, {}]}, par, 'cold', [S2])
    ref = [{'script': '51', 'amount': 99000}, {'script': '', 'amount': 1000}]; h = s.find(p3, {'sequence': 0xffffffff, 'outputs': ref}, par, 'refresh', [S3])
    for q in (0, 25919, 25920, 25921, 65535, 0x80006540, 0x406540, 0x16540, 0xffffffff): s.check(f'inherit sequence {q:#x}', i, {'sequence': q}, q in (25920, 25921, 65535, 0x16540), p1); s.check(f'cold sequence {q:#x}', c, {'sequence': q}, True, p2)
    for v in (0, 1, 2, 3): s.check(f'inherit version {v}', i, {'sequence': 25920, 'version': v}, v >= 2, p1)
    s.check('other input delay', i, {'inputs': [{'sequence': 0}, {'sequence': 25920}]}, False, p1)
    for n, o, ok in [('none', [], False), ('one', ref[:1], False), ('three', ref + [{}], False), ('other script', [{'script': '52'}, ref[1]], False), ('nonfee', [ref[0], {'script': '52'}], False), ('lower amount', [dict(ref[0], amount=5), ref[1]], True), ('other asset', [dict(ref[0], asset=2), ref[1]], True), ('other fee asset', [ref[0], dict(ref[1], asset=2)], True)]: s.check('refresh outputs ' + n, h, {'outputs': o}, ok, p3)
    s.check('refresh second input', h, {'index': 1, 'inputs': [{'script': '53'}, {'script': '51'}], 'outputs': ref}, True, p3)
    sig_checks(s, i, p1, {'sequence': 25920}, S1, [S2, S3], 'inherit'); sig_checks(s, c, p2, {}, S2, [S1, S3], 'cold')
    for x in (S1, S2, '@BAD'): s.check(f'refresh signed {x}', h, {'outputs': ref}, False, p3, {S3: x})
def stubbed(s, value):
    src = re.sub(r'jet::sha_256_ctx_8_finalize\s*\(', 'grader_stub(', s.source)
    src = re.sub(r'raw_hash::<[^(]*>\s*\(', 'grader_stub(', src) if src == s.source else src
    if src == s.source: return None
    return 'fn grader_stub(c: Ctx8) -> u256 { 0x%s }\n' % value + src
def c10(s):
    p = Pool([], {'x': word('11' * 32, 256), 'y': word('22' * 32, 256)}); st = stubbed(s, '00' * 32); t = Sub(st) if st else None
    if not t or not t.info['compiled']: s.checks.append(('collision reachable with constant hash', True, None)); return
    e = t.find(p, {}, [{}], 'differing values with equal hash', ['x', 'y']); t.check('equal values', e, {}, False, p, None, {'y': word('11' * 32, 256)})
    t.check('differ in one bit', e, {}, True, p, None, {'y': word('11' * 31 + '10', 256)}); t.check('unrestricted', e, {'locktime': 9, 'sequence': 0, 'version': 1, 'outputs': []}, True, p); s.checks += t.checks; s.args = {}
    s.check('real hash, different values', e, {}, False, p); s.check('real hash, equal values', e, {}, False, p, None, {'y': word('11' * 32, 256)})
    # hash input: a stub-free pre-check that both hashes use exactly 32 raw bytes is covered by the add_32 count
    s.checks.append(('hashes 32-byte inputs', True, len(re.findall(r'sha_256_ctx_8_add_32|raw_hash::<\(u256,\)>', s.source)) >= 1 and not re.search(r'add_(1|2|4|8|16|64|128|buffer)|tagged|sha_256_block', re.sub(r'//[^\n]*|/\*.*?\*/', '', s.source, flags=re.S))))
def c11(s):
    p = Pool([], {'x': word('77' * 32, 256)}); st = stubbed(s, '77' * 32); t = Sub(st) if st else None
    if not t or not t.info['compiled']: s.checks.append(('fixed point reachable with constant hash', True, None)); return
    e = t.find(p, {}, [{}], 'value equals hash', ['x']); t.check('value differs', e, {}, False, p, None, {'x': word('77' * 31 + '76', 256)}); t.check('unrestricted', e, {'locktime': 9, 'version': 1, 'outputs': []}, True, p); s.checks += t.checks; s.args = {}
    s.check('real hash rejects', e, {}, False, p); s.check('real hash rejects zero', e, {}, False, p, None, {'x': word('00' * 32, 256)})
    s.checks.append(('hashes 32-byte input', True, bool(re.search(r'sha_256_ctx_8_add_32|raw_hash::<\(u256,\)>', s.source)) and not re.search(r'add_(1|2|4|8|16|64|128|buffer)|tagged|sha_256_block', re.sub(r'//[^\n]*|/\*.*?\*/', '', s.source, flags=re.S))))
CTV = 'ae3d019b30529c6044d2b3d7ee2e0ee5db51a7f05ed5db8f089cd5d455f1fc5d'
def c12(s):
    base = {'inputs': [{}, {'sequence': 7}], 'locktime': 12, 'index': 0}; d = engine('fn main() {}', [], compute='c12', env=base)['digest']
    n = len(re.findall(CTV, s.source.replace('_', ''), re.I)); params = list(s.par); src = re.sub(CTV, d, s.source.replace('_' * 0, ''), flags=re.I)
    t = Sub(src); p = Pool()
    if not n and not params: s.checks.append(('expected hash literal present', True, False)); return
    e = t.find(p, base, paramsets(t, [d]) if params else [{}], 'matching transaction'); s.checks += t.checks; t.checks = []
    for l, ch, ok in [('version', {'version': 1}, False), ('locktime', {'locktime': 13}, False), ('script sig', {'inputs': [{'script_sig': '00'}, {'sequence': 7}]}, False), ('inputs', {'inputs': [{}, {'sequence': 7}, {}]}, False), ('sequence', {'inputs': [{}, {'sequence': 8}]}, False), ('own sequence', {'inputs': [{'sequence': 1}, {'sequence': 7}]}, False),
                      ('outputs', MUT['after'], False), ('output count', {'outputs': [{}]}, False), ('index', {'index': 1}, False), ('spent amount', {'inputs': [{'amount': 5}, {'sequence': 7}]}, True), ('spent script', {'inputs': [{'script': '53'}, {'sequence': 7}]}, True), ('outpoint', {'inputs': [{'txid': 77}, {'sequence': 7}]}, True), ('genesis', {'genesis': 3}, True), ('issuance', {'inputs': [{'issuance': 5}, {'sequence': 7}]}, True)]: t.check('change ' + l, e, dict(base, **ch), ok, p)
    s.checks += t.checks
    if n and not params: s.args = {}; s.check('unmodified literal rejects', {k: v for k, v in (e or {}).items()} if e is not None else None, base, False, p)
def custom(kind, rows, base=None, replace=None):
    def f(s):
        t = s
        if replace:
            n = len(re.findall(replace[0], s.source, re.I))
            if not n and not any(x == ('u', 256) for x in s.par.values()): s.checks.append(('fixed key literal present', True, False)); return
            t = Sub(re.sub(replace[0], replace[1], s.source, flags=re.I))
        b = dict(base or {}, digest=kind); k = '@CUST1'; p = Pool([k]); e = t.find(p, b, paramsets(t, ['00' * 32], 1), 'valid custom signature', [k])
        for l, ch, ok in rows: t.check('reuse: ' + l, e, dict(b, after=ch), ok, p)
        for o in ('@CUST2', S1, '@BAD'): t.check(f'signature {o}', e, b, False, p, {k: o})
        if t is not s: s.checks += t.checks
        return t, e, b, p
    return f
I2 = {'inputs': [{'annex': None}, {'sequence': 7}], 'locktime': 12}
def ins(**k): return {'inputs': [dict(k), {'sequence': 7}]}
COMMON = [('version', {'version': 1}, False), ('locktime', {'locktime': 13}, False), ('genesis', {'genesis': 3}, False), ('internal key', {'internal_key': B}, False)]
def anyone(outpoint, utxo):
    return COMMON + [('outputs', MUT['after'], False), ('output nonexistent', {'outputs': [{}]}, False), ('own sequence', ins(sequence=1), False), ('annex added', ins(annex='5001'), False), ('outpoint', ins(txid=99), not outpoint), ('vout', ins(vout=3), not outpoint),
                     ('spent amount', ins(amount=5), not utxo), ('spent asset', ins(asset=3), not utxo), ('spent script', ins(script='53'), not utxo), ('issuance', ins(issuance=5), False), ('other input sequence', {'inputs': [{}, {'sequence': 8}]}, True), ('other input amount', {'inputs': [{}, {'sequence': 7, 'amount': 4}]}, True), ('other input outpoint', {'inputs': [{}, {'sequence': 7, 'txid': 88}]}, True), ('input added (absence markers)', {'inputs': [{}, {'sequence': 7}, {}]}, False), ('script sig', ins(script_sig='00'), True)]
ALLIN = [('version', {'version': 1}, False), ('locktime', {'locktime': 13}, False), ('genesis', {'genesis': 3}, False), ('internal key', {'internal_key': B}, False), ('own sequence', ins(sequence=1), False), ('other sequence', {'inputs': [{}, {'sequence': 8}]}, False), ('outpoint', ins(txid=99), False), ('spent amount', ins(amount=5), False), ('spent script', ins(script='53'), False), ('other amount', {'inputs': [{}, {'sequence': 7, 'amount': 4}]}, False), ('input added', {'inputs': [{}, {'sequence': 7}, {}]}, False), ('issuance', ins(issuance=5), True), ('script sig', ins(script_sig='00'), True)]
I2 = {'inputs': [{}, {'sequence': 7}], 'locktime': 12}
c14, c15, c16 = custom('c14', anyone(True, True), I2), custom('c15', anyone(False, True), I2), custom('c16', anyone(False, False), I2)
def with_annex(f, kind):
    def g(s):
        f(s); b = {'inputs': [{'annex': '5001aa'}, {'sequence': 7}], 'locktime': 12, 'digest': kind}; p = Pool(['@CUST1']); e = s.find(p, b, [s.args or {}], 'valid with annex', ['@CUST1'])
        s.check('annex changed', e, dict(b, after={'inputs': [{'annex': '5001ab'}, {'sequence': 7}]}), False, p); s.check('annex removed', e, dict(b, after=ins()), False, p)
    return g
c15, c16 = with_annex(c15, 'c15'), with_annex(c16, 'c16')
c17 = custom('c17', ALLIN + [('outputs', MUT['after'], True), ('no outputs', {'outputs': []}, True), ('index', {'index': 1}, False)], I2)
def c18(s):
    custom('c18', ALLIN + [('own output', MUT['after'], False), ('other output', {'outputs': [{'asset': 1, 'amount': 99000, 'script': '52'}, {'amount': 3}]}, True), ('output added', {'outputs': [{'asset': 1, 'amount': 99000, 'script': '52'}, {'asset': 1, 'amount': 1000, 'script': ''}, {}]}, True)], I2)(s)
    p = Pool(['@CUST1']); b = dict(I2, index=1, digest='c18'); e = s.find(p, b, [s.args or {}], 'second input', ['@CUST1']); s.check('second input own output', e, dict(b, after={'outputs': [{'asset': 1, 'amount': 99000, 'script': '52'}, {'amount': 3, 'script': ''}]}), False, p); s.check('second input other output', e, dict(b, after={'outputs': [{'amount': 5}, {'asset': 1, 'amount': 1000, 'script': ''}]}), True, p)
    s.check('missing indexed output', e, dict(b, after={'outputs': [{'asset': 1, 'amount': 99000, 'script': '52'}]}), False, p)
T0 = 1734967235
def outs(fee=500, a0=50000, change=49000, cs='52', s0='51'): return {'outputs': [{'asset': 0, 'amount': a0, 'script': s0}, {'asset': 0, 'amount': change, 'script': cs}, {'asset': 0, 'amount': fee, 'script': ''}]}
def c13(s):
    base = dict(outs(), locktime=T0, inputs=[{'asset': 0}, {'asset': 0, 'sequence': 7}]); z = {'inputs': [{'asset': 0}, {'asset': 0, 'sequence': 7}, {'asset': 0}]}
    r = custom('c13', [('locktime later', {'locktime': T0 + 10}, True), ('change lower', outs(change=40000), True), ('change asset', {'outputs': [outs()['outputs'][0], {'asset': 2, 'amount': 49000, 'script': '52'}, outs()['outputs'][2]]}, True), ('first output amount', outs(a0=49999), False), ('first output script', outs(s0='54'), False), ('change script', outs(cs='53'), False), ('version', {'version': 1}, False), ('genesis', {'genesis': 3}, False), ('internal key', {'internal_key': B}, False), ('input sequence', {'inputs': [{'asset': 0, 'sequence': 5}, {'asset': 0, 'sequence': 7}]}, False), ('input amount', {'inputs': [{'asset': 0, 'amount': 5}, {'asset': 0, 'sequence': 7}]}, False), ('input added', z, False), ('fee at ceiling', outs(fee=1000), False), ('fee below ceiling', outs(fee=999), True), ('fee under later ceiling', dict(outs(fee=1005), locktime=T0 + 10), True), ('fee at later ceiling', dict(outs(fee=1010), locktime=T0 + 10), False), ('before start', {'locktime': T0 - 1}, False), ('height lock', {'locktime': 1000}, False), ('zero fee', outs(fee=0), True),
               ('fee in other asset', {'outputs': outs()['outputs'][:2] + [{'asset': 2, 'amount': 90000, 'script': ''}]}, True), ('issuance', {'inputs': [{'asset': 0, 'issuance': 5}, {'asset': 0, 'sequence': 7}]}, True)], base, (C13KEY, A))(s)
CASES = {k.upper(): v for k, v in globals().items() if re.match(r'c\d\d$', k)}
import grade_options
CASES['C19'] = lambda s: grade_options.c19(s, engine)
import grade_c24
CASES['C24'] = lambda s: grade_c24.c24(s, engine)
CASES['C20'] = lambda s: grade_options.c20(s, engine)

def grade_run(project, case):
    """Grade a saved project. Sources with imports are graded in the flattened form `simplex build` generated."""
    if case == 'C23':
        import grade_c23
        checks = grade_c23.c23(project, Sub, engine)
        bad = [dict(check=l, expected=x, got=g) for l, x, g in checks if g is not x]
        return dict(compiled=True, witnesses={}, parameters={}, args=None, passed=len(checks) - len(bad), total=len(checks), ok=not bad, failed=bad[:40])
    raw = project / 'simf/contract.simf'
    if not raw.exists():
        alt = sorted((project / 'simf').glob('*.simf')) if (project / 'simf').exists() else []
        alt = [f for f in alt if f.name != 'p2pk.simf'] or alt
        if not alt: return dict(compiled=False, ok=False, error='no contract', passed=0, total=0, failed=[])
        raw = alt[0]
    r = grade(raw.read_text(), case)
    flat = project / 'src/artifacts/simf' / raw.name
    if not r['compiled'] and flat.exists(): r = grade(flat.read_text(), case)
    return r

def grade(source, case):
    """Try every parameter assignment (symmetric roles are ambiguous on one action) and keep the best."""
    best, FORCE['k'], FORCE['n'] = None, 0, 1
    while FORCE['k'] < FORCE['n']:
        s = Sub(source)
        if not s.info['compiled']:
            return dict(compiled=False, error=s.info.get('error', '')[:300], passed=0, total=0, ok=False, failed=[])
        try:
            CASES[case](s)
        except Exception as err:
            s.checks.append((f'grader error: {err!r}', True, None))
        bad = [dict(check=l, expected=x, got=g) for l, x, g in s.checks if g is not x]
        r = dict(compiled=True, witnesses=s.info['witnesses'], parameters=s.info['parameters'], args=s.args, passed=len(s.checks) - len(bad), total=len(s.checks), ok=not bad and bool(s.checks), failed=bad)
        if best is None or (r['ok'], r['passed']) > (best['ok'], best['passed']):
            best = r
        if best['ok']:
            break
        FORCE['k'] += 1
    return best

if __name__ == '__main__':
    if sys.argv[1] == 'refs':
        names = dict(zip([c for c in sorted(CASES) if c != 'C24'], 'p2pk p2pkh p2ms transfer_with_timeout escrow_with_delay htlc presigned_vault hodl_vault last_will reveal_collision reveal_fix_point ctv non_interactive_fee_bump sighash_all_anyonecanpay sighash_all_anyprevout sighash_all_anyprevoutanyscript sighash_none sighash_single options option_offer'.split()))
        for c, n in names.items():
            r = grade((Path(sys.argv[2]) / f'{n}.simf').read_text(), c)
            print(c, n, r['ok'], f"{r['passed']}/{r['total']}", r['failed'][:4] or '', r.get('error', ''), flush=True)
    else:
        from concurrent.futures import ProcessPoolExecutor
        for arm in sys.argv[1:]:
            runs = sorted(d for d in (HERE / 'runs' / arm).iterdir() if (d / 'metrics.json').exists() and (d.name[:3].upper() in CASES or d.name.startswith('c23')))
            with ProcessPoolExecutor(10) as pool:
                futs = [(d, pool.submit(grade_run, d / 'project', d.name[:3].upper())) for d in runs]
                for d, f in futs:
                    r = f.result()
                    (d / 'grade.json').write_text(json.dumps(r, indent=1) + '\n')
                    print(arm, d.name, r['ok'], f"{r['passed']}/{r['total']}", flush=True)
