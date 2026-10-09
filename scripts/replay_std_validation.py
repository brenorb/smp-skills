#!/usr/bin/env python3
"""Replay archived unchanged sources; normalize only relocated repository paths."""
import argparse
import json
import subprocess
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
BASE = ROOT / 'benchmarks/std-vs-raw-2026-10-09'
p = argparse.ArgumentParser()
p.add_argument('--binary', type=Path, default=ROOT / '.cache/std-validation-target/debug/simplicity-audit-vectors')
a = p.parse_args()
binary = a.binary.resolve()
assert binary.is_file(), 'Build validation/engine with its pinned Cargo.lock first.'
records = []
for folder in sorted(BASE.glob('c[0-9][0-9]-*')):
    if (folder / 'vectors.json').exists():
        records.append((folder / 'vectors.json', folder / 'execution.json'))
    if (folder / 'vectors-declared-encoding.json').exists():
        records.append((folder / 'vectors-declared-encoding.json', folder / 'execution-declared-encoding.json'))
for case in ['C08', 'C09']:
    records.append((BASE / f'validation/{case}-reference-vectors.json', BASE / f'validation/{case}-reference-results.json'))
records.append((BASE / 'validation/C13-calibration-vectors.json', BASE / 'validation/C13-calibration-results.json'))
count = 0
with tempfile.TemporaryDirectory(prefix='std-policy-replay-') as temporary:
    for vectors, archived in records:
        specs = json.loads(vectors.read_text())
        for spec in specs:
            marker = 'benchmarks/std-vs-raw-2026-10-09/'
            assert spec['source'].count(marker) == 1
            source = (ROOT / marker / spec['source'].split(marker)[1]).resolve()
            assert source.is_relative_to(BASE) and source.is_file()
            spec['source'] = str(source)
        path = Path(temporary) / 'vectors.json'
        path.write_text(json.dumps(specs))
        result = subprocess.run([str(binary), str(path)], check=True, capture_output=True, text=True, timeout=180)
        actual = json.loads(result.stdout)
        assert actual == json.loads(archived.read_text()), f'Replay differs: {vectors}'
        count += len(actual)
        print(f'{vectors.relative_to(BASE)}: {sum(x["passed"] for x in actual)}/{len(actual)}, identical to archive')
print(f'{len(records)} vector sets / {count} checks replay identically; C24 remains static incomplete review.')
