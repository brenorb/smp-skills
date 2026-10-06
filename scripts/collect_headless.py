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
p.add_argument('--record-dir',default='benchmarks/headless')
a=p.parse_args()
root=Path(__file__).resolve().parents[1]
record=root/a.record_dir/a.run
meta=json.loads((record/'metadata.json').read_text())
workspace=Path(meta['workspace'])
events=[]
for line in (record/'stdout.jsonl').read_text().splitlines():
    try: events.append(json.loads(line))
    except json.JSONDecodeError: pass
messages=[x['message'] for x in events if x.get('type')=='message_end' and x['message'].get('role')=='assistant']
final=messages[-1] if messages else {}
response='\n'.join(x.get('text','') for x in final.get('content',[]) if x.get('type')=='text')
(record/'last-assistant-text.md').write_text(response+'\n')
if final.get('stopReason')!='stop' or any(x.get('type')=='toolCall' for x in final.get('content',[])):
    response=''
(record/'response.md').write_text(response+'\n')
projects=[] if meta.get('toolset')=='simc-hal' else [x.parent for x in workspace.rglob('Simplex.toml') if 'target' not in x.parts]
if len(projects)==1 and not (record/'project').exists():
    shutil.copytree(projects[0],record/'project',ignore=shutil.ignore_patterns('target','.git'))
commands=[json.loads(x) for x in (record/'commands.jsonl').read_text().splitlines()] if (record/'commands.jsonl').exists() else []
if meta.get('allowed_cli'):
    commands=[dict(x,argv=[x.get('program',''),*x.get('argv',[])],exit_code=x.get('result',{}).get('exit_code',126)) for x in commands]
real_commands=[x for x in commands if not any(flag in x['argv'] for flag in ['--help','-h'])]
test_summaries=[]
for event in events:
    if event.get('type')=='tool_execution_end':
        text='\n'.join(x.get('text','') for x in event.get('result',{}).get('content',[]))
        test_summaries.extend(re.findall(r'(\d+) tests run: (\d+) passed',text))
test_groups=int(test_summaries[-1][0]) if test_summaries else 0
test_passed=int(test_summaries[-1][1]) if test_summaries else 0
summary={'projects':[str(x) for x in projects],
         'init':any(x['argv'][:2]==['simplex','init'] and x['exit_code']==0 for x in real_commands),
         'build':any(x['argv'][:2]==['simplex','build'] and x['exit_code']==0 for x in real_commands),
         'test':test_groups>0 and test_passed==test_groups and any(x['argv'][:2]==['simplex','test'] and x['exit_code']==0 for x in real_commands),
         'own_test_groups':test_groups,'own_test_passed':test_passed,
         'cargo_check':any(x['argv'][:2]==['cargo','check'] and x['exit_code']==0 for x in real_commands),
         'command_count':len(commands),'final_response_present':bool(response),'final_stop_reason':final.get('stopReason'),
         'blocked_tools':[x for x in (json.loads(l) for l in (record/'tool-policy.jsonl').read_text().splitlines()) if x['blocked']]}
if len(projects)==1:
    project=projects[0]
    metadata=project/'src/artifacts/metadata.json'
    built=json.loads(metadata.read_text()) if metadata.exists() else {}
    summary['sources']=list(built.get('sources',{}))
    summary['source_coverage']=all(f.name in built.get('sources',{}) for f in (project/'simf').glob('*.simf')) and bool(built.get('sources'))
    fixture=project/'tests/common/mod.rs'
    bundled_fixture=workspace/'skill/assets/contract_test_fixture.rs'
    summary['fixture_unchanged']=fixture.exists() and bundled_fixture.exists() and fixture.read_bytes()==bundled_fixture.read_bytes()
summary['tools_unchanged']=all(hashlib.sha256((workspace/'toolbox/bin'/name).read_bytes()).hexdigest()==value for name,value in meta['tool_hashes'].items())
if meta.get('toolset')=='simc-hal':
    if not (record/'project').exists():
        shutil.copytree(workspace,record/'project',ignore=shutil.ignore_patterns('skill','toolbox','tmp','target','.git'))
    summary['simc_compile_successes']=sum(x['argv'][0]=='simc' and x['exit_code']==0 and '--help' not in x['argv'] for x in commands)
    executions=[]
    for x in commands:
        # HAL permits global verbosity flags before its subcommands.
        is_hal_run=x['argv'][0]=='hal-simplicity' and any(x['argv'][i:i+3]==['simplicity','pset','run'] for i in range(1,len(x['argv'])))
        if is_hal_run and '--help' not in x['argv'] and '-h' not in x['argv']:
            try: outcome=json.loads(x['full_stdout'])
            except (ValueError,KeyError): outcome={}
            executions.append({'argv':x['argv'],'exit_code':x['exit_code'],'success':outcome.get('success'),'error':outcome.get('error'),'jets':len(outcome.get('jets',[]))})
    summary['hal_executions']=executions
(record/'workflow-evidence.json').write_text(json.dumps(summary,indent=2)+'\n')
print(json.dumps(summary))
