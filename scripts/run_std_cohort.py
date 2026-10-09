#!/usr/bin/env python3
"""Two fresh workers at a time; durable paired cohort and parent-only status."""
from concurrent.futures import ThreadPoolExecutor
import datetime
import json
import os
from pathlib import Path
import subprocess
import threading

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / 'benchmarks/std-vs-raw-2026-10-09'
protocol = json.loads((OUT / 'protocol.json').read_text())
status = {'started_at': datetime.datetime.now(datetime.timezone.utc).isoformat(),
          'supervisor_pid': os.getpid(), 'state': 'running', 'runs': {}}
lock = threading.Lock()
def save():
    temp = OUT / 'queue-status.tmp'; temp.write_text(json.dumps(status, indent=2) + '\n')
    temp.replace(OUT / 'queue-status.json')
def run(condition):
    record = OUT / condition['run']
    with lock:
        status['runs'][condition['run']] = {'state': 'running', 'started_at': datetime.datetime.now(datetime.timezone.utc).isoformat()}; save()
    with (record / 'supervisor.log').open('w') as log:
        result = subprocess.run(['python3', str(ROOT / 'scripts/run_luna_closed_book.py'), str(record), '--limit', '21600'], cwd=ROOT, stdout=log, stderr=log)
    with lock:
        status['runs'][condition['run']].update(state='awaiting_review' if (record / 'metrics.json').exists() else 'harness_attention',
            runner_exit=result.returncode, ended_at=datetime.datetime.now(datetime.timezone.utc).isoformat()); save()
save()
with ThreadPoolExecutor(max_workers=2) as workers:
    list(workers.map(run, protocol['conditions']))
status.update(state='awaiting_review', ended_at=datetime.datetime.now(datetime.timezone.utc).isoformat()); save()
