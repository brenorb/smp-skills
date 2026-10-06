#!/usr/bin/env python3
"""Sequential, durable cohort queue; retain every agent outcome without retries."""
import argparse
import datetime
import json
import subprocess
import time
from pathlib import Path

p=argparse.ArgumentParser();p.add_argument('--record-dir',required=True);p.add_argument('--protocol-file',default='protocol.json');p.add_argument('--status-file',default='queue-status.json');p.add_argument('--after-pid',type=int);a=p.parse_args()
root=Path(__file__).resolve().parents[1];out=root/a.record_dir
protocol=json.loads((out/a.protocol_file).read_text())
status={'started_at':datetime.datetime.now(datetime.timezone.utc).isoformat(),'state':'running','conditions':[]}
def save():
    dest=out/a.status_file;tmp=dest.with_suffix('.tmp');tmp.write_text(json.dumps(status,indent=2)+'\n');tmp.replace(dest)
if a.after_pid:
    status.update(state='waiting_for_primary_queue',after_pid=a.after_pid);save()
    identity=subprocess.run(['ps','-p',str(a.after_pid),'-o','lstart='],capture_output=True,text=True).stdout.strip()
    if not identity:raise RuntimeError('Dependency process is already missing; inspect its outcome before scheduling.')
    while True:
        live=subprocess.run(['ps','-p',str(a.after_pid),'-o','lstart='],capture_output=True,text=True).stdout.strip()
        if live!=identity:break
        time.sleep(30)
    primary=json.loads((out/'queue-status.json').read_text())
    if primary['state']!='awaiting_review':raise RuntimeError('Primary queue stopped unexpectedly; supervisor inspection required.')
    status['state']='running'
save()
for condition in protocol['conditions']:
    run=condition['run'];record=out/run
    row={'run':run,'state':'running','started_at':datetime.datetime.now(datetime.timezone.utc).isoformat()};status['conditions'].append(row);save()
    cmd=['python3',str(root/'scripts/run_headless.py'),run,'--record-dir',a.record_dir,'--restricted-cli',
         '--limit',str(protocol['time_limit_seconds']),'--max-output-tokens',str(protocol['max_output_tokens'])]
    with (record/'supervisor.log').open('w') as log:
        result=subprocess.run(cmd,cwd=root,stdout=log,stderr=log)
        row['runner_exit']=result.returncode
        collect=subprocess.run(['python3',str(root/'scripts/collect_headless.py'),run,'--record-dir',a.record_dir],cwd=root,stdout=log,stderr=log)
        row['collector_exit']=collect.returncode
    row['state']='awaiting_review' if (record/'metrics.json').exists() and collect.returncode==0 else 'harness_attention'
    row['ended_at']=datetime.datetime.now(datetime.timezone.utc).isoformat();save()
status['state']='awaiting_review';status['ended_at']=datetime.datetime.now(datetime.timezone.utc).isoformat();save()
