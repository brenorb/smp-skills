#!/usr/bin/env python3
"""Read-only cohort status, verifying live process identity rather than state files."""
import argparse
import json
from pathlib import Path
import subprocess


def read_json(path):
    return json.loads(path.read_text()) if path.exists() else {}


def process(pid_file, expected):
    if not pid_file.exists():
        return None
    pid = int(pid_file.read_text().strip())
    result = subprocess.run(
        ['ps', '-p', str(pid), '-o', 'etime=,stat=,args='],
        capture_output=True, text=True,
    )
    fields = result.stdout.strip().split(maxsplit=2)
    if result.returncode or len(fields) != 3:
        return {'pid': pid, 'identity_verified_live': False}
    elapsed, state, command = fields
    return {
        'pid': pid,
        'identity_verified_live': not state.startswith('Z') and all(x in command for x in expected),
        'elapsed': elapsed,
        'process_state': state,
    }


parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument('--record-dir', default='benchmarks/c05-toolsets-6h')
parser.add_argument('--active-only', action='store_true')
args = parser.parse_args()
root = Path(__file__).resolve().parents[1]
record_dir = root / args.record_dir
protocol = read_json(record_dir / 'protocol.json')
conditions = protocol.get('conditions', []) + read_json(record_dir / 'retry-plan.json').get('conditions', [])
output = {
    'primary': process(record_dir / 'queue-pid', ['run_c05_cohort.py', args.record_dir]),
    'replacement': process(record_dir / 'retry-queue-pid', ['run_c05_cohort.py', args.record_dir, '--after-pid']),
    'runs': [],
}
for condition in conditions:
    run = condition['run']
    record = record_dir / run
    metrics = read_json(record / 'metrics.json')
    metadata = read_json(record / 'metadata.json')
    live = process(record / 'pid', ['omp', metadata.get('workspace', '__missing_workspace__')])
    if args.active_only and not (live and live['identity_verified_live']):
        continue
    row = {'run': run, 'process': live, 'collected': bool(metrics)}
    if metrics:
        review = read_json(record / 'review.json')
        row.update(seconds=round(metrics['seconds'], 3),
                   total_tokens=metrics['usage']['total_tokens'],
                   missing_usage_requests=metrics['missing_usage_requests'],
                   review_status=review.get('status', 'Awaiting review'))
    elif live and live['identity_verified_live']:
        row['api_requests'] = len(list((record / 'api').glob('*request.json')))
        commands = record / 'commands.jsonl'
        if commands.exists():
            # The final append can be in flight; only inspect newline-terminated records.
            lines = commands.read_text().rpartition('\n')[0].splitlines()
            row['native_calls'] = len(lines)
            if lines:
                last = json.loads(lines[-1])
                row['last_native_call'] = {k: last.get(k) for k in ['utc', 'program', 'argv', 'exit_code']}
    output['runs'].append(row)
print(json.dumps(output))
