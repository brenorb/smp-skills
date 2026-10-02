#!/usr/bin/env python3
"""Preserve one completed tool-enabled attempt without modifying its project."""
import argparse
import hashlib
import html
import json
import re
from pathlib import Path
import shutil
import sqlite3

p=argparse.ArgumentParser()
p.add_argument('run')
p.add_argument('--partial',action='store_true')
a=p.parse_args()
root=Path(__file__).resolve().parents[1]
record=root/'benchmarks/workflow'/a.run
meta=json.loads((record/'metadata.json').read_text())
workspace=Path(meta['workspace'])
state=sqlite3.connect('file:/Users/brenorb/.codex/state_5.sqlite?mode=ro',uri=True)
state.row_factory=sqlite3.Row
row=state.execute('SELECT * FROM threads WHERE id=?',(meta['thread_id'],)).fetchone()
events=[json.loads(s) for s in Path(row['rollout_path']).read_text().splitlines()]
usage=complete=None
contexts=[]
calls=[]
trace=[]
delivered=None
for event in events:
    payload=event.get('payload',{})
    if event['type']=='turn_context':
        contexts.append({k:payload.get(k) for k in ['model','effort']})
    if event['type']=='response_item':
        kind=payload.get('type')
        if kind in ['function_call','custom_tool_call','web_search_call']:
            calls.append(payload)
            trace.append({'timestamp':event.get('timestamp'),'payload':payload})
        elif kind=='function_call_output' and payload.get('name')=='create_thread':
            envelope=payload.get('output','')
            if '<input>' in envelope:
                delivered=html.unescape(envelope.split('<input>',1)[1].split('</input>',1)[0])
        elif kind in ['function_call_output','custom_tool_call_output'] or (kind=='message' and payload.get('role')=='assistant'):
            trace.append({'timestamp':event.get('timestamp'),'payload':payload})
    if event['type']=='event_msg':
        if payload.get('type')=='token_count' and payload.get('info'):
            usage=payload['info']['total_token_usage']
        elif payload.get('type')=='task_complete':
            complete=payload
metrics={'thread_id':meta['thread_id'],'model':row['model'],'reasoning_effort':row['reasoning_effort'],
    'contexts':contexts,'usage':usage,'tool_call_count':len(calls),'database_tokens_used':row['tokens_used'],
    'delivered_prompt_matches_snapshot':delivered==(record/'prompt.md').read_text(),
    'duration_ms':complete.get('duration_ms') if complete else None,
    'started_at':complete.get('started_at') if complete else row['created_at'],
    'completed_at':complete.get('completed_at') if complete else None}
(record/'metrics.json').write_text(json.dumps(metrics,indent=2)+'\n')
(record/'transcript.jsonl').write_text(''.join(json.dumps(t)+'\n' for t in trace))
log=workspace/'toolbox/commands.jsonl'
if log.exists():shutil.copy2(log,record/'commands.jsonl')
skill_hashes={str(f.relative_to(workspace/'skill')):hashlib.sha256(f.read_bytes()).hexdigest() for f in (workspace/'skill').rglob('*') if f.is_file()}
tool_hashes={f.name:hashlib.sha256(f.read_bytes()).hexdigest() for f in (workspace/'toolbox/bin').iterdir()}
nested_methods=sorted({method for c in calls for method in re.findall(r'tools\.([A-Za-z0-9_]+)\s*\(', c.get('arguments') or c.get('input') or '')})
audit={'nested_tool_methods':nested_methods, 'unexpected_nested_tools':[name for name in nested_methods if name not in ['exec_command','write_stdin','apply_patch']], 'skill_unchanged':skill_hashes==meta['skill_hashes'],'tool_binaries_unchanged':tool_hashes==meta['tool_hashes'],
    'external_tool_calls':[c for c in calls if 'web' in str(c.get('name','')).lower() or c.get('type')=='web_search_call'],
    'review_status':'pending manual trace review'}
(record/'access-audit.json').write_text(json.dumps(audit,indent=2)+'\n')
if not complete:
    print(json.dumps({'run':a.run,'status':'running','usage_so_far':usage,'tools':len(calls)}))
    if a.partial:raise SystemExit(0)
    raise SystemExit('Attempt is still running')
(record/'response.md').write_text((complete.get('last_agent_message') or '')+'\n')
projects=list(workspace.glob('*/Cargo.toml'))
if len(projects)!=1:raise SystemExit(f'Expected one project, found {projects}')
project=projects[0].parent
destination=record/'project'
if destination.exists():shutil.rmtree(destination)
shutil.copytree(project,destination,ignore=shutil.ignore_patterns('target','.git','.DS_Store'))
meta['project_path']=str(project)
meta['project_name']=project.name
(record/'metadata.json').write_text(json.dumps(meta,indent=2)+'\n')
print(json.dumps({'run':a.run,'status':'complete','seconds':metrics['duration_ms']/1000,'usage':usage,'tools':len(calls),'project':str(project)}))
