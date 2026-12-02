#!/usr/bin/env python3
"""Calibration of the fuzz scorer: references must reach every bug, controls must score 0. controls.py BENCH"""
import shutil, sys, tempfile
from pathlib import Path
import grade_fuzz as g
B = Path(sys.argv[1]).resolve(); R = Path(__file__).resolve().parent / 'reference'; ok = True
for t in g.TASKS:
    r = g.score(t, R / t, B); good = r['score'] == 1; ok &= good; print('ok  ' if good else 'FAIL', 'reference', t, f"{r['killed']}/{r['bugs']}")
for name, body in [('no fuzz test', '#[test] fn t() {}'), ('always fails', '#[simplex::fuzz]\nfn t(_c: simplex::TestContext<simplex::FuzzMode>) { panic!("x") }'), ('always passes', '#[simplex::fuzz]\nfn t(_c: simplex::TestContext<simplex::FuzzMode>) {}'),
                   ('ordinary assertion in a fuzz attribute', '#[simplex::fuzz]\nfn t(_c: simplex::TestContext<simplex::FuzzMode>) { assert!(include_str!("../simf/contract.simf").contains("current_index")) }'), ('does not compile', '#[simplex::fuzz]\nfn t() { nope }')]:
    with tempfile.TemporaryDirectory(dir=B) as d:
        p = Path(d) / 'c'; shutil.copytree(R / 'F2', p, ignore=shutil.ignore_patterns('artifacts')); (p / 'tests/fuzz.rs').write_text(body + '\n'); s = g.score('F2', p, B)['score']; ok &= s == 0; print('ok  ' if s == 0 else 'FAIL', 'control:', name, s)
print('calibrated' if ok else 'NOT CALIBRATED'); sys.exit(not ok)
