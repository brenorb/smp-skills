#!/usr/bin/env python3
"""Freeze paired inputs; keep the implementation index and validators supervisor-only."""
import hashlib
import json
import re
import shutil
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / 'benchmarks/std-vs-raw-2026-10-09'
selection = json.loads((OUT / 'selection.json').read_text())
source = Path('/Users/brenorb/code/PROJECTS/BLOCKSTREAM/anonymized-contract-recreation-set.md').read_text()
parts = re.split(r'^## (C\d+)\s*$', source, flags=re.M)
prompts = dict(zip(parts[1::2], parts[2::2]))
snapshots = OUT / 'inputs'
snapshots.mkdir(exist_ok=False)
for arm, name in [('raw', 'simplicityhl-simplex'), ('std', 'simplicityhl-simplex-std')]:
    shutil.copytree(ROOT / 'skills' / name, snapshots / arm,
                    ignore=shutil.ignore_patterns('__pycache__', '*.pyc'))
conditions = []
for case in selection['selected']:
    for arm in ['raw', 'std']:
        run = f'{case.lower()}-{arm}'
        record = OUT / run; workspace = record / 'workspace'
        workspace.mkdir(parents=True, exist_ok=False)
        shutil.copytree(snapshots / arm, workspace / 'skill')
        box = workspace / 'toolbox'; (box / 'bin').mkdir(parents=True)
        for name in ['simplex', 'smplx-nextest']:
            shutil.copy2(ROOT / '.tools' / ('simplex-offline' if name == 'simplex' else name), box / 'bin' / name)
        cargo = ROOT / '.cache/runtime/cargo-home'
        profile = f'''(version 1)
(allow default)
(deny file-read* file-write* (subpath "/Users") (subpath "/Volumes"))
(allow file-read-metadata)
(allow file-read* file-write* (subpath {json.dumps(str(workspace))}))
(allow file-read* file-write* (subpath {json.dumps(str(cargo))}))
(deny file-write* (subpath {json.dumps(str(workspace / 'skill'))}) (subpath {json.dumps(str(box))}))
(deny network*)
'''
        (box / 'offline.sb').write_text(profile)
        prompt = f'''Use the local skill at {workspace}/skill/SKILL.md to build the contract below with Simplex. Create an actual project with simplex init, compile it, write and run meaningful acceptance/rejection execution tests, and repair failures. Finish with a concise report of the interface, validation and any limitations. Do not substitute a stub or smaller module for the requested policy; disclose incomplete work.

Your fresh workspace is {workspace}. The assigned skill and its bundled resources, your own project files, native CLI help and compilation/test diagnostics are the only permitted information sources. Do not access the internet, other chats, other skills, outside files, dependency sources, previous attempts, reference implementations, or hidden validators. Do not delegate.

Only the provided workspace files and cli tools are available. Execute commands through cli, program simplex. No shell, Python, direct Cargo, simc, HAL, downloads, install or regtest commands. Simplex's trusted internal Rust/test subprocesses and cached dependencies are provisioned. Run ordinary tests with simplex test --no-simplex --show-output. Keep skill/ and toolbox/ unchanged. Commands are synchronous; wait for their results before launching another. The offline initializer pins smplx-std=0.0.12 instead of querying crates.io; compilation/build/test code is unchanged. Session limit: 21600 seconds. Create real files and execute tests; a validation plan is not execution.

Contract request:
{prompts[case].strip()}
'''
        (record / 'prompt.md').write_text(prompt)
        meta = {'case': case, 'arm': arm, 'run': run, 'workspace': str(workspace),
                'model': 'gpt-6-luna', 'reasoning_effort': 'high',
                'time_limit_seconds': 21600, 'allowed_cli': ['simplex'],
                'cargo_home': str(cargo), 'prompt_sha256': hashlib.sha256(prompt.encode()).hexdigest(),
                'skill_hashes': {str(f.relative_to(workspace / 'skill')): hashlib.sha256(f.read_bytes()).hexdigest()
                                 for f in sorted((workspace / 'skill').rglob('*')) if f.is_file()},
                'tool_hashes': {f.name: hashlib.sha256(f.read_bytes()).hexdigest() for f in (box / 'bin').iterdir()}}
        (record / 'metadata.json').write_text(json.dumps(meta, indent=2) + '\n')
        conditions.append({'case': case, 'arm': arm, 'run': run})
(OUT / 'protocol.json').write_text(json.dumps({**selection, 'conditions': conditions,
    'stdlib_revision': 'de95b4e90e67ff5fa420c5f16742c66673014e91',
    'restriction': 'Only isolated workspace MCP files + simplex CLI. Native subprocesses deny all network. Model inference uses account transport; no model browsing or other tools.',
    'validation': 'Supervisor alone sees implementation index and pinned upstream references. Unchanged submitted policy, meaningful execution tests, independent adversarial checks and explicit coverage/limitations.',
    'comparison': 'Paired prompts, same model/effort/CLI hashes, one fresh run per arm per case. Four uniformly random IDs; no cherry-picking or redraw. Skills frozen before any benchmark run.'}, indent=2) + '\n')
print(json.dumps(conditions))
