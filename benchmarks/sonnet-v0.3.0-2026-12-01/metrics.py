#!/usr/bin/env python3
"""Objective structure metrics for a Simplex project. No model is involved; every number is recomputable.

  metrics.py PROJECT            print the metrics of one project
  metrics.py --self-test STD    positive and negative controls (STD = a simplicityhl-std checkout)

Modularity (static):  separated  share of function lines in files without `fn main`
                      largest    share of function lines in the largest file
                      duplicated share of function lines whose exact function (signature + body) also
                                 appears in another file of the project
                      helpers_tested  share of `pub fn` in module files that the tests import by name
STD (executed):       std_used   functions imported from the standard library
                      reinvented local functions that return/reject exactly like an STD function of the
                                 same type on every probe input (edge values, equal pairs, seeded random)
"""
import itertools, json, os, random, re, shutil, subprocess, sys, tempfile
from pathlib import Path
PROBE = os.environ.get('SIMF_PROBE', str(Path.home() / '.cache/simf-probe-target/release/simf-probe'))
ALIAS = {'Pubkey': 'u256', 'Message': 'u256', 'Scalar': 'u256', 'Fe': 'u256', 'ExplicitAsset': 'u256', 'ExplicitAmount': 'u64', 'Height': 'u32', 'Time': 'u32', 'Lock': 'u32', 'Distance': 'u16', 'Duration': 'u16', 'Ge': '(u256, u256)'}

def strip(text):
    return re.sub(r'/\*.*?\*/|//[^\n]*', '', text, flags=re.S)
class Fn:
    def __init__(self, file, pub, name, params, ret, body, start, end):
        self.file, self.pub, self.name, self.params, self.ret, self.body, self.start, self.end = file, pub, name, params, ret, body, start, end
        self.lines = sum(bool(l.strip()) for l in body.splitlines()) + 1
        self.key = re.sub(r'\s+', '', f'{name}({params}){ret}{body}')
def functions(file, text):
    out = []
    for m in re.finditer(r'\b(pub\s+)?fn\s+(\w+)\s*\(', text):
        i, depth = m.end(), 1
        while i < len(text) and depth: depth += (text[i] == '(') - (text[i] == ')'); i += 1
        params = text[m.end():i - 1]
        j = text.find('{', i)
        if j < 0: continue
        ret = text[i:j].replace('->', '').strip() or '()'
        k, depth = j + 1, 1
        while k < len(text) and depth: depth += (text[k] == '{') - (text[k] == '}'); k += 1
        out.append(Fn(file, bool(m[1]), m[2], params.strip(), ret, text[j + 1:k - 1], m.start(), k))
    return out
def load(root):
    files = {f.relative_to(root): strip(f.read_text()) for f in sorted(root.rglob('*.simf')) if f.name != 'p2pk.simf'}
    return files, [fn for f, t in files.items() for fn in functions(f, t)]

def split(s):
    out, d, cur = [], 0, ''
    for c in s:
        d += c in '(<['; d -= c in ')>]'
        if c == ',' and d == 0: out.append(cur.strip()); cur = ''
        else: cur += c
    return [x for x in out + [cur.strip()] if x]
def norm(t, alias):
    for _ in range(4): t = re.sub(r'\b([A-Z]\w*)\b', lambda m: alias.get(m[1], m[1]), t)
    return re.sub(r'\s+', '', t)
def types(fn, alias):
    return tuple(norm(p.split(':', 1)[1], alias) for p in split(fn.params) if ':' in p), norm(fn.ret, alias)
BITS = {f'u{2 ** k}': 2 ** k for k in range(9)}
def values(t, rnd):
    if t in BITS:
        m = 2 ** BITS[t]; base = {0, 1, 2 % m, m - 1, m - 2 if m > 2 else 0, m // 2, (m // 2 - 1) % m, 2 ** (BITS[t] // 2) % m}
        return [str(x) for x in sorted(base)] + [str(rnd.randrange(m)) for _ in range(4)]
    if t == 'bool': return ['true', 'false']
    if t.startswith('Option<'): return ['None'] + [f'Some({v})' for v in values(t[7:-1], rnd)]
    if t.startswith('('):
        parts = [values(x, rnd) for x in split(t[1:-1])]
        if any(p is None for p in parts): return None
        return ['(' + ', '.join(rnd.choice(p) for p in parts) + ')' for _ in range(16)]
    return None
def equal(t, a, b, n):
    """Expression of type bool comparing a and b, or None if the type is unsupported."""
    if t == '()': return 'true'
    if t == 'bool': return f'jet::eq_1(<bool>::into({a}), <bool>::into({b}))'
    if t in ('u1', 'u8', 'u16', 'u32', 'u64', 'u256'): return f'jet::eq_{t[1:]}({a}, {b})'
    if t == 'u128': return f'jet::eq_256(<(u128, u128)>::into((0, {a})), <(u128, u128)>::into((0, {b})))'
    if t.startswith('('):
        ps = split(t[1:-1]); A = [f'l{n}x{i}' for i in range(len(ps))]; B = [f'r{n}x{i}' for i in range(len(ps))]
        e = 'true'
        for i, p in reversed(list(enumerate(ps))):
            c = equal(p, A[i], B[i], f'{n}y{i}')
            if c is None: return None
            e = f'match {c} {{ true => {e}, false => false, }}'
        return f'{{ let ({", ".join(A)}): {t} = {a}; let ({", ".join(B)}): {t} = {b}; {e} }}'
    return None
def probe(root, std, entry, specs):
    (root / 'zz_entry.simf').write_text(entry)
    r = subprocess.run([PROBE], input=json.dumps(dict(root=str(root), deps={'std': str(std)}, entry='zz_entry.simf', specs=specs)), text=True, capture_output=True, timeout=300)
    return json.loads(r.stdout).get('results') if r.returncode == 0 else None
def mod_path(prefix, rel): return prefix + '::' + '::'.join(rel.with_suffix('').parts)

def reinvented(files, fns, std_root, want=None):
    std_files, std_fns = load(std_root / 'simf/lib')
    rnd = random.Random(2026); found = []
    with tempfile.TemporaryDirectory() as d:
        root = Path(d).resolve(); names = {}
        for f, t in files.items():     # every function public, no main, so each can be imported alone
            for fn in sorted(functions(f, t), key=lambda x: -x.start):
                if fn.name == 'main': t = t[:fn.start] + t[fn.end:]
                elif not fn.pub: t = t[:fn.start] + 'pub ' + t[fn.start:]
            (root / f).parent.mkdir(parents=True, exist_ok=True); (root / f).write_text(t)
            for m in re.finditer(r'type\s+(\w+)\s*=\s*([^;]+);', t): names[m[1]] = m[2]
        alias = {**ALIAS, **names}
        table = {}
        for s in std_fns:
            if s.pub: table.setdefault(types(s, ALIAS), []).append(s)
        cache = {}
        for fn in fns:
            ps, ret = types(fn, alias)
            if fn.name == 'main' or not ps or (ps, ret) not in table or re.search(r'\b(param|witness)::', fn.body): continue
            vals = [values(p, rnd) for p in ps]
            if any(v is None for v in vals): continue
            combos = [[v[0] if i else v[0] for i, v in enumerate(vals)]] + [[rnd.choice(v) for v in vals] for _ in range(90)]
            if len(set(ps)) < len(ps): combos += [[x] * len(ps) for x in vals[0]] if len(set(ps)) == 1 else []
            if len(vals) == 1: combos = [[v] for v in vals[0]]
            elif len(vals) == 2: combos += [list(c) for c in itertools.product(vals[0], vals[1])]
            specs = [{f'W{i}': v for i, v in enumerate(c)} for c in combos]
            head = ''.join(f'let w{i}: {p} = witness::W{i}; ' for i, p in enumerate(ps)); args = ', '.join(f'w{i}' for i in range(len(ps)))
            call = lambda n: f'let out_{n}: {ret} = {n}({args}); '
            L = probe(root, std_root / 'simf', f'use {mod_path("crate", fn.file)}::{fn.name} as lf;\nfn main() {{ {head}{call("lf")}}}\n', specs)
            if L is None or None in L: continue
            for s in table[ps, ret]:
                imp = f'use {mod_path("std::lib", s.file)}::{s.name} as sf;\n'
                key = (s.file, s.name, json.dumps(specs))
                if key not in cache: cache[key] = probe(root, std_root / 'simf', f'{imp}fn main() {{ {head}{call("sf")}}}\n', specs)
                S = cache[key]
                if S != L or not any(L): continue
                if ret == '()':
                    if all(L): continue
                else:
                    e = equal(ret, 'out_lf', 'out_sf', '')
                    if e is None: continue
                    both = probe(root, std_root / 'simf', f'use {mod_path("crate", fn.file)}::{fn.name} as lf;\n{imp}fn main() {{ {head}{call("lf")}{call("sf")}assert!({e}); }}\n', specs)
                    if both != L: continue
                found.append((str(fn.file), fn.name, f'{mod_path("std::lib", s.file)}::{s.name}')); break
    return found

def measure(project, std_root=None):
    root = project / 'simf'; files, fns = load(root)
    mains = {f.file for f in fns if f.name == 'main'}; logic = [f for f in fns if f.name != 'main' or f.lines > 0]
    total = sum(f.lines for f in logic) or 1
    per = {f: sum(x.lines for x in logic if x.file == f) for f in files}
    seen = {}
    for f in logic:
        if f.name != 'main': seen.setdefault(f.key, set()).add(f.file)
    dup = sum(f.lines for f in logic if len(seen.get(f.key, ())) > 1)
    tests = ''.join(t.read_text() for t in (project / 'tests').rglob('*.rs') if 'common' not in t.parts) + ''.join(t for f, t in files.items() if f.parts[0] in ('tests', 'test'))
    helpers = [f for f in logic if f.pub and f.file not in mains]
    used = set()
    for t in files.values():
        for m in re.finditer(r'use\s+std::([\w:]+?)::(?:\{([^}]*)\}|(\w+)(?:\s+as\s+\w+)?)\s*;', t): used |= {f'{m[1]}::{x.split(" as ")[0].strip()}' for x in (m[2].split(',') if m[2] else [m[3]]) if x.strip()}
    out = dict(files=len(files), module_files=len(set(files) - mains), function_lines=total, separated=round(sum(f.lines for f in logic if f.file not in mains) / total, 3), largest=round(max(per.values(), default=0) / total, 3),
               duplicated=round(dup / total, 3), helpers=len(helpers), helpers_tested=round(sum(bool(re.search(r'\b' + re.escape(f.name) + r'\b', tests)) for f in helpers) / len(helpers), 3) if helpers else None, std_used=sorted(used))
    if std_root: out['reinvented'] = reinvented(files, fns, std_root)
    return out

def self_test(std):
    ok = lambda name, cond: print(('ok   ' if cond else 'FAIL ') + name) or cond
    res = []
    with tempfile.TemporaryDirectory() as d:
        P = Path(d) / 'p'; (P / 'simf/lib').mkdir(parents=True); (P / 'tests').mkdir()
        # positive controls: rewritten by hand, not copied
        (P / 'simf/contract.simf').write_text('''
fn my_le(a: u128, b: u128) -> bool { let (ah, al): (u64, u64) = <u128>::into(a); let (bh, bl): (u64, u64) = <u128>::into(b); match jet::lt_64(ah, bh) { true => true, false => match jet::eq_64(ah, bh) { true => jet::le_64(al, bl), false => false, }, } }
fn same(a: u256, b: u256) { assert!(jet::eq_256(a, b)) }
fn invert(b: bool) -> bool { match b { true => false, false => true, } }
fn plus(a: u64, b: u64) -> u64 { let (c, s): (bool, u64) = jet::add_64(a, b); match c { true => panic!(), false => s, } }
fn almost_le(a: u128, b: u128) -> bool { let (_, al): (u64, u64) = <u128>::into(a); let (_, bl): (u64, u64) = <u128>::into(b); jet::le_64(al, bl) }
fn wrapping(a: u64, b: u64) -> u64 { let (_, s): (bool, u64) = jet::add_64(a, b); s }
fn never_equal(a: u256, b: u256) { assert!(jet::eq_256(a, b)); panic!() }
fn policy(a: u64, b: u64) -> u64 { let (_, s): (bool, u64) = jet::add_64(a, b); let (_, s): (bool, u64) = jet::add_64(s, 1); s }
fn main() { same(1, 1) }
''')
        m = measure(P, std); hit = {x[1] for x in m['reinvented']}
        res += [ok(f'detects hand-written {n}', n in hit) for n in ('my_le', 'same', 'invert', 'plus')] + [ok(f'does not flag {n}', n not in hit) for n in ('almost_le', 'wrapping', 'never_equal', 'policy')]
        res += [ok('single file: separated 0, largest 1', m['separated'] == 0 and m['largest'] == 1), ok('no std used', m['std_used'] == [])]
        (P / 'simf/lib/auth.simf').write_text('pub fn sig(pk: Pubkey, s: Signature) { jet::bip_0340_verify((pk, jet::sig_all_hash()), s) }\npub fn two() -> u8 { 2 }\n')
        (P / 'simf/contract.simf').write_text('use crate::lib::auth::sig;\nuse std::lib::asserts::{assert_eq_8, assert_eq_16 as e16};\nfn main() { assert_eq_8(1, 1); sig(param::K, witness::S) }\n'); (P / 'tests/t.rs').write_text('"use crate::lib::auth::two;"')
        m = measure(P, std); res += [ok('modules seen', m['module_files'] == 1 and m['separated'] > .5), ok('std imports parsed, aliases resolved', m['std_used'] == ['lib::asserts::assert_eq_16', 'lib::asserts::assert_eq_8']), ok('helper tested by name', m['helpers_tested'] == .5), ok('no duplicates', m['duplicated'] == 0)]
        (P / 'simf/other.simf').write_text('pub fn two()  -> u8 {\n 2 }\nfn main() { }\n'); m = measure(P, std); res.append(ok('duplicate across files found despite formatting', m['duplicated'] > 0))
        # every STD function copied under another name must be recognized (recall on the library itself)
        Q = Path(d) / 'q'; shutil.copytree(std / 'simf/lib', Q / 'simf/lib'); (Q / 'tests').mkdir(); files, fns = load(Q / 'simf'); r = {(a, b) for a, b, _ in reinvented(files, [f for f in fns if f.pub], std)}
        elig = [f for f in fns if f.pub and types(f, ALIAS)[0]]; print(f'     recall on the library itself: {len(r)}/{len(elig)} functions with parameters')
    print('self-test', 'passed' if all(res) else 'FAILED'); return all(res)
if __name__ == '__main__':
    if sys.argv[1] == '--self-test': sys.exit(not self_test(Path(sys.argv[2]).resolve()))
    print(json.dumps(measure(Path(sys.argv[1]), Path(sys.argv[2]).resolve() if len(sys.argv) > 2 else None), indent=1))
