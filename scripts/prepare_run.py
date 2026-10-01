#!/usr/bin/env python3
"""Freeze the sole human prompt and skill inputs of a fresh Luna attempt."""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess

p = argparse.ArgumentParser()
p.add_argument('case')
p.add_argument('run')
a = p.parse_args()
root = Path(__file__).resolve().parents[1]
out = root / 'benchmarks/runs' / a.run
out.mkdir(parents=True, exist_ok=False)
skill = root / 'skills/simplicityhl-simplex'
chunks = []
hashes = {}
for file in [skill / 'SKILL.md', *sorted((skill / 'references').glob('*.md'))]:
    relative = file.relative_to(skill)
    content = file.read_text()
    chunks.append(f'\n--- SKILL FILE: {relative} ---\n{content}')
    target = out / 'skill' / relative
    target.parent.mkdir(parents=True, exist_ok=True)
    target.write_text(content)
    hashes[str(relative)] = hashlib.sha256(content.encode()).hexdigest()
request = (root / 'benchmarks/prompts' / f'{a.case}.md').read_text()
prompt = '''Build the requested contract as a self-contained SimplicityHL project using the supplied local Simplex skill.

This is a closed-book coding task. Do not call any tools, read any files, browse the web, consult other chats, delegate, or access any external resource. All permitted information is below. Produce the complete project files in your answer; the evaluator will materialize and compile them with Simplex 0.0.12. Do not claim you ran builds or tests. Do not install anything.

Return a single JSON object with:
{"files": {"relative/path": "complete file content"}, "limitations": ["any requirement that cannot be faithfully implemented"], "validation_plan": ["concrete acceptance/rejection cases"]}

Include Simplex.toml and simf/contract.simf, plus a concise README.md explaining parameters, witnesses, and spending paths. Rust SDK scaffolding is optional. Do not include generated artifacts. Preserve the requested semantics; explicitly report any expressibility limitation and identify any approximation. No extra prose outside the JSON object.

CONTRACT REQUEST:
'''+request+'\nSUPPLIED SKILL:\n'+''.join(chunks)
(out / 'prompt.md').write_text(prompt)
metadata = {'case': a.case, 'run': a.run, 'model': 'gpt-6-luna', 'reasoning_effort': 'high',
            'skill_commit': subprocess.check_output(['git', 'rev-parse', 'HEAD'], cwd=root, text=True).strip(),
            'skill_hashes': hashes, 'prompt_sha256': hashlib.sha256(prompt.encode()).hexdigest(),
            'time_limit_seconds': 300, 'max_attempts_per_case': 3,
            'access_policy': 'No tool calls; only contract request and embedded skill; audited from thread history.'}
(out / 'metadata.json').write_text(json.dumps(metadata, indent=2)+'\n')
print(out)
