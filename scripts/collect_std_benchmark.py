#!/usr/bin/env python3
"""Archive finished sessions and actual native workflow evidence, without grading policy."""
import argparse
import hashlib
import json
import re
import shutil
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
p = argparse.ArgumentParser(); p.add_argument('run'); a = p.parse_args()
record = ROOT / 'benchmarks/std-vs-raw-2026-10-09' / a.run
metrics = json.loads((record / 'metrics.json').read_text())
meta = json.loads((record / 'metadata.json').read_text())
workspace = Path(meta['workspace'])
home = ROOT / '.cache/std-luna' / a.run
events = []
for path in (home / 'sessions').rglob('rollout-*.jsonl'):
    for line in path.read_text().splitlines():
        event = json.loads(line)
        # Authentication/account metadata and encrypted reasoning are not evaluation inputs.
        if event.get('type') == 'session_meta':
            event['payload'] = {k:v for k,v in event['payload'].items() if k in ['id','session_id','timestamp','cwd','model_provider','cli_version']}
        if event.get('type') == 'response_item' and event.get('payload',{}).get('type') == 'reasoning':
            event['payload'].pop('encrypted_content',None)
        events.append(event)
(record / 'trace.jsonl').write_text(''.join(json.dumps(x)+'\n' for x in events))
contexts = [e['payload'] for e in events if e.get('type') == 'turn_context']
metrics['verified_model_effort'] = bool(contexts) and all(x.get('model')=='gpt-6-luna' and x.get('effort')=='high' for x in contexts)
metrics['raw_tokens'] = sum(u['input_tokens']+u['output_tokens'] for u in metrics['completed_turn_usage'])
metrics['uncached_input_plus_output'] = sum(u['input_tokens']-u['cached_input_tokens']+u['output_tokens'] for u in metrics['completed_turn_usage'])
metrics['usage_is_lower_bound'] = bool(metrics['errors']) or not metrics['completed_turn_usage']
(record / 'metrics.json').write_text(json.dumps(metrics,indent=2)+'\n')
projects = [x.parent for x in workspace.rglob('Simplex.toml') if not any(y in x.relative_to(workspace).parts for y in ['skill','toolbox','target','.git'])]
if not (record / 'project').exists() and len(projects)==1:
    shutil.copytree(projects[0],record / 'project',ignore=shutil.ignore_patterns('target','.git'))
commands = [json.loads(x) for x in (record/'commands.jsonl').read_text().splitlines()] if (record/'commands.jsonl').exists() else []
tests=[]
for c in commands:
    if c.get('argv',[])[:2] != ['test','--no-simplex']: continue
    output=c.get('full_stdout','')+'\n'+c.get('full_stderr','')
    groups=re.findall(r'(\d+) tests? run: (\d+) passed',output)
    if groups:tests.append({'argv':c['argv'],'exit_code':c['result']['exit_code'],'run':int(groups[-1][0]),'passed':int(groups[-1][1])})
source_coverage=[]
for project in projects:
    m=project/'src/artifacts/metadata.json';built=json.loads(m.read_text()).get('sources',{}) if m.exists() else {}
    source_coverage.append({'project':str(project.relative_to(workspace)),'sources':list(built),
        'covered':bool(built) and all(f.name in built for f in (project/'simf').glob('*.simf'))})
calls=[e['payload'] for e in events if e.get('type')=='response_item' and e.get('payload',{}).get('type') in ['custom_tool_call','function_call']]
evidence={'projects':[str(x.relative_to(workspace)) for x in projects],
    'init':any(c.get('argv',[])[:1]==['init'] and c['result']['exit_code']==0 for c in commands),
    'build':any(c.get('argv',[])==['build'] and c['result']['exit_code']==0 for c in commands),
    'source_coverage':source_coverage,'test_runs':tests,'native_calls':len(commands),
    'other_tool_calls':[x for x in calls if x.get('name') not in ['exec','wait']],
    'tools_unchanged':metrics['audit']['tools_unchanged'],'skill_unchanged':metrics['audit']['skill_unchanged'],
    'snapshot_hashes':{str(f.relative_to(record/'project')):hashlib.sha256(f.read_bytes()).hexdigest() for f in sorted((record/'project').rglob('*')) if f.is_file()}}
(record/'workflow-evidence.json').write_text(json.dumps(evidence,indent=2)+'\n')
print(json.dumps({'run':a.run,'verified_model_effort':metrics['verified_model_effort'],'raw_tokens':metrics['raw_tokens'],
    'uncached_input_plus_output':metrics['uncached_input_plus_output'],'seconds':metrics['seconds'],'test_runs':tests,'other_tool_calls':len(evidence['other_tool_calls'])}))
