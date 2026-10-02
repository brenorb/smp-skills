#!/usr/bin/env python3
"""Read one authorized thread's exact final output, usage, time and tool audit."""
import argparse
import hashlib
import html
import json
from pathlib import Path
import sqlite3
import subprocess

p = argparse.ArgumentParser()
p.add_argument('run')
p.add_argument('thread_id')
p.add_argument('--audit-only', action='store_true')
a = p.parse_args()
root = Path(__file__).resolve().parents[1]
out = root / 'benchmarks/runs' / a.run
state = sqlite3.connect('file:/Users/brenorb/.codex/state_5.sqlite?mode=ro', uri=True)
state.row_factory = sqlite3.Row
row = state.execute('SELECT id,rollout_path,tokens_used,model,reasoning_effort FROM threads WHERE id=?', (a.thread_id,)).fetchone()
if row is None:
    raise SystemExit('Thread has not been persisted yet')
events = [json.loads(s) for s in Path(row['rollout_path']).read_text().splitlines()]
usage = None
completion = None
tool_calls = []
contexts = []
delivered = None
for event in events:
    payload = event.get('payload', {})
    if event.get('type') == 'turn_context':
        contexts.append({k: payload.get(k) for k in ['model','effort','reasoning_effort'] if k in payload})
    if event.get('type') == 'response_item' and payload.get('type') in ('function_call','custom_tool_call','web_search_call'):
        tool_calls.append(payload)
    if event.get('type') == 'response_item' and payload.get('type') == 'function_call_output' and payload.get('name') == 'create_thread':
        envelope = payload.get('output','')
        if '<input>' in envelope and '</input>' in envelope:
            delivered = html.unescape(envelope.split('<input>',1)[1].split('</input>',1)[0])
    if event.get('type') == 'event_msg':
        if payload.get('type') == 'token_count' and payload.get('info'):
            usage = payload['info']['total_token_usage']
        if payload.get('type') == 'task_complete':
            completion = payload
if completion is None:
    raise SystemExit('Thread still running or did not complete')
text = completion.get('last_agent_message') or ''
(out / 'response.txt').write_text(text+'\n')
metrics = {'thread_id': a.thread_id, 'model': row['model'], 'reasoning_effort': row['reasoning_effort'],
           'contexts': contexts, 'usage': usage, 'database_tokens_used': row['tokens_used'],
           'duration_ms': completion.get('duration_ms'), 'started_at': completion.get('started_at'),
           'completed_at': completion.get('completed_at'), 'time_to_first_token_ms': completion.get('time_to_first_token_ms'),
           'tool_calls': tool_calls, 'access_policy_passed': len(tool_calls) == 0}
metrics['delivered_prompt_matches_snapshot'] = delivered == (out/'prompt.md').read_text()
metrics['delivered_prompt_sha256'] = hashlib.sha256(delivered.encode()).hexdigest() if delivered is not None else None
(out / 'metrics.json').write_text(json.dumps(metrics, indent=2)+'\n')
if tool_calls:
    raise SystemExit('Access-policy violation: benchmark invalidated')
if not metrics['delivered_prompt_matches_snapshot']:
    raise SystemExit('Delivered prompt does not match the frozen snapshot')
if a.audit_only:
    print(json.dumps({'run':a.run,'tools':len(tool_calls),'delivered_prompt_matches_snapshot':True}))
    raise SystemExit(0)
clean = text.strip()
if clean.startswith('```'):
    clean = clean.split('\n', 1)[1].rsplit('```', 1)[0]
artifact = json.loads(clean)
(out / 'artifact.json').write_text(json.dumps(artifact, indent=2)+'\n')
project = out / 'project'
project.mkdir(exist_ok=True)
for name, content in artifact['files'].items():
    path = Path(name)
    if path.is_absolute() or '..' in path.parts or path.parts[0].startswith('.'):
        raise SystemExit(f'Unsafe artifact path: {name}')
    target = project / path
    target.parent.mkdir(parents=True, exist_ok=True)
    target.write_text(content)
result = subprocess.run([str(root / '.tools/simplex'), 'build'], cwd=project, text=True, capture_output=True)
(out / 'build.log').write_text(result.stdout+result.stderr)
metadata = project / 'src/artifacts/metadata.json'
sources = json.loads(metadata.read_text()).get('sources', {}) if metadata.exists() else {}
(out / 'build.json').write_text(json.dumps({'exit_code':result.returncode, 'command':'simplex build', 'parent_executed':True,
    'artifact_coverage_passed':'contract.simf' in sources, 'sources':list(sources)}, indent=2)+'\n')
print(json.dumps({'run':a.run, 'duration_ms': metrics['duration_ms'], 'usage':usage, 'build_exit': result.returncode, 'tools':len(tool_calls)}))
print(result.stdout+result.stderr)
