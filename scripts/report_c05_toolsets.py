#!/usr/bin/env python3
"""Measured C05 outcomes: wire usage, actual CLI evidence, and unchanged-source grading."""
import csv
import argparse
import json
from pathlib import Path

p=argparse.ArgumentParser();p.add_argument('--record-dir',default='benchmarks/c05-toolsets');a=p.parse_args()
root=Path(__file__).resolve().parents[1];out=root/a.record_dir
protocol=json.loads((out/'protocol.json').read_text());rows=[]
conditions=list(protocol['conditions'])
if (out/'retry-plan.json').exists():conditions.extend(json.loads((out/'retry-plan.json').read_text())['conditions'])
for condition in conditions:
    record=out/condition['run']
    if not (record/'metrics.json').exists():continue
    metrics=json.loads((record/'metrics.json').read_text());meta=json.loads((record/'metadata.json').read_text())
    evidence=json.loads((record/'workflow-evidence.json').read_text()) if (record/'workflow-evidence.json').exists() else {}
    review=json.loads((record/'review.json').read_text()) if (record/'review.json').exists() else {}
    grade=json.loads((record/'execution.json').read_text()) if (record/'execution.json').exists() else {}
    audit=json.loads((record/'access-audit.json').read_text())
    limited=metrics['timed_out'] or 'Deadline exceeded' in (record/'stdout.jsonl').read_text()
    correctness=bool(grade.get('compiled')) and bool(grade.get('cases')) and bool(grade.get('passed'))
    own_tests=bool(review.get('meaningful_execution_tests_passed'))
    if condition['toolset']=='simplex':
        core=all(evidence.get(k) for k in ['init','build','source_coverage','test']) and own_tests
    else:
        core=bool(evidence.get('simc_compile_successes')) and own_tests
    complete=core and correctness and evidence.get('final_response_present',False) and metrics['exit_code']==0 and not limited and review.get('access_compliant') is True
    row={'run':condition['run'],'toolset':condition['toolset'],'skill':condition['skill'],
        'seconds':round(metrics['seconds'],3),**metrics['usage'],
        'missing_usage_requests':metrics['missing_usage_requests'],'verified_low':metrics['verified_low'],
        'deadline':limited,'compiled':bool(grade.get('compiled')),
        'policy_passed':sum(x['passed'] for x in grade.get('cases',[])),'policy_cases':len(grade.get('cases',[])),
        'correctness_passed':correctness,'own_execution_tests_passed':own_tests,
        'core_workflow_complete':core,'complete':complete,
        'access_compliant':review.get('access_compliant'),
        'skill_unchanged':audit['skill_unchanged'],'tools_unchanged':evidence.get('tools_unchanged'),
        'excluded_from_comparison':bool(review.get('excluded_from_comparison')),
        'status':review.get('status','Awaiting supervisor review')}
    rows.append(row)
def aggregate(items):
    return {'seconds':round(sum(x['seconds'] for x in items),3),
        'total_tokens':sum(x['total_tokens'] for x in items),
        'uncached_input_plus_output':sum(x['uncached_input_plus_output'] or 0 for x in items),
        'missing_usage_requests':sum(x['missing_usage_requests'] for x in items),
        'completed':sum(x['complete'] for x in items),'validated_contracts':sum(x['correctness_passed'] for x in items)}
totals=aggregate(rows)
comparison=[x for x in rows if not x['excluded_from_comparison']]
excluded=[x for x in rows if x['excluded_from_comparison']]
setup=[]
for name in ['preflight-cli','preflight-cli2']:
    if not (out/name/'metrics.json').exists():continue
    metrics=json.loads((out/name/'metrics.json').read_text());setup.append({'run':name,'seconds':round(metrics['seconds'],3),**metrics['usage'],'missing_usage_requests':metrics['missing_usage_requests']})
(out/'summary.json').write_text(json.dumps({'protocol':protocol,'results':rows,'comparison_results':comparison,'totals':totals,'comparison_totals':aggregate(comparison),'excluded_totals':aggregate(excluded),'setup':setup},indent=2)+'\n')
if rows:
    with (out/'results.csv').open('w') as f:
        writer=csv.DictWriter(f,fieldnames=list(rows[0]),lineterminator='\n');writer.writeheader();writer.writerows(rows)
print(json.dumps(totals))
