#!/usr/bin/env python3
"""Validate, provision prompts, initialize expert reviews, and report frozen rubrics."""
import argparse
from collections import Counter
import hashlib
import json
from pathlib import Path
import re
import sys

HERE = Path(__file__).resolve().parent
STATUSES = {'complete', 'incomplete', 'excluded'}
CATEGORY = re.compile(r'[a-z][a-z0-9]*(?:_[a-z0-9]+)*\Z')


def require(condition, message):
    if not condition:
        raise ValueError(message)


def nonempty(value):
    return isinstance(value, str) and bool(value.strip())


def local_path(name):
    require(nonempty(name), 'Expected a non-empty relative path')
    path = (HERE / name).resolve()
    require(HERE in path.parents, f'Path escapes suite: {name}')
    return path


def read_json(path):
    return json.loads(path.read_text())


def check_hash(record):
    path = local_path(record['path'])
    require(hashlib.sha256(path.read_bytes()).hexdigest() == record['sha256'], f'Hash mismatch: {record["path"]}')
    return path


def load_manifest():
    data = read_json(HERE / 'manifest.json')
    require(data.get('schema_version') == 2, 'Expected manifest schema_version 2')
    cases = data.get('cases')
    require(isinstance(cases, list) and bool(cases), 'Manifest needs a non-empty case list')
    require(data['suite']['expected_task_count'] == len(cases), 'Task count disagrees with manifest cases')
    ids = [case['id'] for case in cases]
    require(all(nonempty(x) for x in ids) and len(set(ids)) == len(ids), 'Case IDs must be non-empty and unique')
    private = read_json(check_hash(data['oracle']))
    require(set(private['cases']) == set(ids), 'Private oracle IDs must match the manifest')
    for source in data['provenance']['sources']:
        check_hash(source)
    for case in cases:
        case_id = case['id']
        check_hash({'path': case['prompt'], 'sha256': case['prompt_sha256']})
        require(isinstance(case['compile_expected'], bool), f'{case_id}: compile_expected must be boolean')
        require(nonempty(case.get('family')), f'{case_id}: family is required')
        checks = private['cases'][case_id]['checks']
        require(isinstance(checks, list) and bool(checks), f'{case_id}: oracle needs checks')
        check_ids = [check['id'] for check in checks]
        require(all(nonempty(x) for x in check_ids) and len(set(check_ids)) == len(check_ids), f'{case_id}: invalid oracle IDs')
        for check in checks:
            require(check.get('method') == 'expert' and check.get('kind') == 'policy', f'{case_id}: unsupported check method/kind')
            require(isinstance(check.get('expected'), bool), f'{case_id}: expected must be boolean')
            require(all(nonempty(check.get(k)) for k in ['criterion', 'source_excerpt', 'evidence', 'review_rule']), f'{case_id}: incomplete rubric')
        case['oracle'] = private['cases'][case_id]
    require(data['suite']['source_family_count'] == len({c['family'] for c in cases}), 'Source-family count disagrees with cases')
    excluded = [row['id'] for row in data.get('excluded_cases', [])]
    require(not (set(excluded) & {c['family'] for c in cases}), 'Excluded source family also scored')
    return data


def read_results(path):
    rows = []
    for number, line in enumerate(path.read_text().splitlines(), 1):
        if line.strip():
            row = json.loads(line)
            require(isinstance(row, dict), f'Line {number}: result must be an object')
            rows.append(row)
    return rows


def validate_results(rows, cases):
    expected = {case['id']: case for case in cases}
    seen = set()
    for row in rows:
        case_id = row.get('case_id')
        require(isinstance(case_id, str) and case_id in expected, f'Unknown case_id: {case_id!r}')
        require(case_id not in seen, f'{case_id}: duplicate result')
        seen.add(case_id)
        status = row.get('status')
        require(status in STATUSES, f'{case_id}: invalid status')
        categories = row.get('failure_categories')
        require(isinstance(categories, list) and all(isinstance(x, str) for x in categories), f'{case_id}: failure_categories must be a list of strings')
        require(all(CATEGORY.fullmatch(x) for x in categories), f'{case_id}: invalid failure category ID')
        require(len(set(categories)) == len(categories), f'{case_id}: duplicate failure category')
        compiled = row.get('compiled')
        require(compiled is None or isinstance(compiled, bool), f'{case_id}: compiled must be boolean or null')
        if compiled is not None:
            require(nonempty(row.get('compile_evidence')), f'{case_id}: compilation observation needs a log/evidence pointer')
        checks = row.get('checks')
        require(isinstance(checks, list) and all(isinstance(x, dict) for x in checks), f'{case_id}: checks must be a list of objects')
        oracle_ids = {check['id'] for check in expected[case_id]['oracle']['checks']}
        actual_ids = [check.get('id') for check in checks]
        require(all(isinstance(x, str) and x in oracle_ids for x in actual_ids), f'{case_id}: unknown check ID')
        require(len(set(actual_ids)) == len(actual_ids), f'{case_id}: duplicate check ID')
        for check in checks:
            require('expected' not in check, f'{case_id}: results must not override oracle expectations')
            observed = check.get('observed')
            require(observed is None or isinstance(observed, bool), f'{case_id}: observed must be boolean or null')
            if observed is not None:
                require(nonempty(check.get('evidence')), f'{case_id}: an observation needs implementation lines or counterexample evidence')
        if status == 'complete':
            require(set(actual_ids) == oracle_ids, f'{case_id}: complete review must cover all checks')
            require(all(isinstance(check.get('observed'), bool) for check in checks), f'{case_id}: complete review contains unknown checks')
            require(nonempty(row.get('reviewer')), f'{case_id}: complete expert review needs reviewer identity')
        else:
            require(nonempty(row.get('notes')), f'{case_id}: incomplete/excluded result needs a reason')
    return {row['case_id']: row for row in rows}


def metric(passed, total):
    return {'passed': passed, 'total': total, 'rate': round(passed / total, 4) if total else None}


def summarize(rows, manifest):
    cases = manifest['cases']
    by_id = validate_results(rows, cases)
    details, family_pass = [], {}
    compile_ok = compile_measured = build_verified = 0
    failures = Counter()
    for case in cases:
        case_id = case['id']
        row = by_id.get(case_id, {})
        oracle = {check['id']: check for check in case['oracle']['checks']}
        observed = {check['id']: check.get('observed') for check in row.get('checks', [])}
        known = {key: value for key, value in observed.items() if isinstance(value, bool)}
        passed = sum(value == oracle[key]['expected'] for key, value in known.items())
        review_pass = row.get('status') == 'complete' and len(known) == len(oracle) and passed == len(oracle)
        family_pass.setdefault(case['family'], []).append(review_pass)
        compiled = row.get('compiled')
        if isinstance(compiled, bool):
            compile_measured += 1
            compile_ok += compiled == case['compile_expected']
        build_verified += review_pass and compiled is True
        failures.update(row.get('failure_categories', []))
        details.append({'case_id':case_id, 'family':case['family'], 'status':row.get('status','missing'),
            'review_pass':review_pass, 'policy_checks':metric(passed,len(oracle)),
            'unreviewed_checks':len(oracle)-len(known), 'compiled':compiled,
            'limitations':case['limitations']})
    counts = Counter(row['status'] for row in details)
    return {'suite_id':manifest['suite']['id'], 'role':manifest['suite']['role'],
        'evaluation_mode':'expert_policy_review; behavioral execution not measured',
        'manifest_sha256':hashlib.sha256((HERE/'manifest.json').read_bytes()).hexdigest(),
        'expected_tasks':len(cases), 'source_families':len(family_pass), 'results_received':len(by_id),
        'status_counts':{status:counts[status] for status in sorted(STATUSES | {'missing'})},
        'source_family_review_pass_rate':metric(sum(all(x) for x in family_pass.values()),len(family_pass)),
        'task_review_pass_rate':metric(sum(row['review_pass'] for row in details),len(cases)),
        'build_verified_review_pass_rate':metric(build_verified,len(cases)),
        'compile_correctness':metric(compile_ok,compile_measured),
        'failure_categories':dict(sorted(failures.items())), 'excluded_source_cases':manifest['excluded_cases'],
        'tasks':details}


def write_new(path, content):
    with path.open('x') as file:
        file.write(content)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest='command', required=True)
    sub.add_parser('validate')
    init = sub.add_parser('init-results', help='Create an unscored reviewer template')
    init.add_argument('output', type=Path)
    report = sub.add_parser('report')
    report.add_argument('results', type=Path)
    report.add_argument('--output', type=Path)
    provision = sub.add_parser('provision', help='Copy only the selected prompt into a new worker directory')
    provision.add_argument('case_id')
    provision.add_argument('output', type=Path)
    args = parser.parse_args()
    try:
        manifest = load_manifest()
        if args.command == 'validate':
            print(f'Valid: {len(manifest["cases"])} expert-review tasks across {manifest["suite"]["source_family_count"]} source families; {len(manifest.get("excluded_cases", []))} source cases excluded.')
        elif args.command == 'init-results':
            rows = [{'case_id':case['id'],'status':'incomplete','reviewer':'','compiled':None,'compile_evidence':'',
                'checks':[{'id':check['id'],'observed':None,'evidence':''} for check in case['oracle']['checks']],
                'failure_categories':[],'notes':'Awaiting expert review; no model run or behavioral validation performed.'} for case in manifest['cases']]
            write_new(args.output, ''.join(json.dumps(row)+'\n' for row in rows))
            print(f'Created {len(rows)} unscored review records: {args.output}')
        elif args.command == 'provision':
            selected = next((case for case in manifest['cases'] if case['id']==args.case_id),None)
            require(selected is not None, f'Unknown case_id: {args.case_id}')
            args.output.mkdir(parents=True,exist_ok=False)
            (args.output/'prompt.md').write_bytes(local_path(selected['prompt']).read_bytes())
            print(f'Provisioned prompt only: {args.output}/prompt.md')
        else:
            output = json.dumps(summarize(read_results(args.results),manifest),indent=2)+'\n'
            if args.output:
                write_new(args.output,output)
                print(f'Report written: {args.output}')
            else:
                print(output,end='')
    except (OSError, ValueError, KeyError, TypeError) as exc:
        print(f'Validation error: {exc}',file=sys.stderr)
        return 1
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
