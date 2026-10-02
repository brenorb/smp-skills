#!/usr/bin/env python3
"""Preserve unchanged agent project, final response, and workflow evidence."""
import argparse
import hashlib
import json
import re
from pathlib import Path
import shutil

p=argparse.ArgumentParser()
p.add_argument('run')
a=p.parse_args()
root=Path(__file__).resolve().parents[1]
record=root/'benchmarks/headless'/a.run
meta=json.loads((record/'metadata.json').read_text())
workspace=Path(meta['workspace'])
events=[]
for line in (record/'stdout.jsonl').read_text().splitlines():
    try: events.append(json.loads(line))
    except json.JSONDecodeError: pass
messages=[x['message'] for x in events if x.get('type')=='message_end' and x['message'].get('role')=='assistant']
final=messages[-1] if messages else {}
response='\n'.join(x.get('text','') for x in final.get('content',[]) if x.get('type')=='text')
(record/'response.md').write_text(response+'\n')
projects=[x.parent for x in workspace.rglob('Simplex.toml') if 'target' not in x.parts]
if len(projects)==1 and not (record/'project').exists():
    shutil.copytree(projects[0],record/'project',ignore=shutil.ignore_patterns('target','.git'))
commands=[json.loads(x) for x in (record/'commands.jsonl').read_text().splitlines()] if (record/'commands.jsonl').exists() else []
real_commands=[x for x in commands if not any(flag in x['argv'] for flag in ['--help','-h'])]
test_summaries=[]
for event in events:
    if event.get('type')=='tool_execution_end':
        text='\n'.join(x.get('text','') for x in event.get('result',{}).get('content',[]))
        test_summaries.extend(re.findall(r'(\d+) tests run: (\d+) passed',text))
test_groups=int(test_summaries[-1][0]) if test_summaries else 0
summary={'projects':[str(x) for x in projects],
         'init':any(x['argv'][:2]==['simplex','init'] and x['exit_code']==0 for x in real_commands),
         'build':any(x['argv'][:2]==['simplex','build'] and x['exit_code']==0 for x in real_commands),
         'test':test_groups>0 and any(x['argv'][:2]==['simplex','test'] and x['exit_code']==0 for x in real_commands),
         'own_test_groups':test_groups,
         'cargo_check':any(x['argv'][:2]==['cargo','check'] and x['exit_code']==0 for x in real_commands),
         'command_count':len(commands),'final_response_present':bool(response),
         'blocked_tools':[x for x in (json.loads(l) for l in (record/'tool-policy.jsonl').read_text().splitlines()) if x['blocked']]}
if len(projects)==1:
    project=projects[0]
    metadata=project/'src/artifacts/metadata.json'
    built=json.loads(metadata.read_text()) if metadata.exists() else {}
    summary['sources']=list(built.get('sources',{}))
    summary['source_coverage']=all(f.name in built.get('sources',{}) for f in (project/'simf').glob('*.simf')) and bool(built.get('sources'))
    fixture=project/'tests/common/mod.rs'
    summary['fixture_unchanged']=fixture.exists() and fixture.read_bytes()==(workspace/'skill/assets/contract_test_fixture.rs').read_bytes()
summary['tools_unchanged']=all(hashlib.sha256((workspace/'toolbox/bin'/name).read_bytes()).hexdigest()==value for name,value in meta['tool_hashes'].items())
(record/'workflow-evidence.json').write_text(json.dumps(summary,indent=2)+'\n')
print(json.dumps(summary))
