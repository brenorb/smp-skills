#!/usr/bin/env python3
"""Publish manually reviewed policy findings with measured, archived evidence.

The case findings below are supervisor judgments, not an LLM judge or a grader
that equates passing self-authored tests with implementing the requested policy.
"""
import csv
import hashlib
import json
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
BASE = ROOT / 'benchmarks/std-vs-raw-2026-10-09'
protocol = json.loads((BASE / 'protocol.json').read_text())


def read(path):
    return json.loads(path.read_text())


def write(path, value):
    path.write_text(json.dumps(value, indent=2) + '\n')


findings = {
    'C09': {
        'status': 'pass', 'full_prompt_policy': True, 'reference_compatible': True,
        'finding': 'All three authorization paths and hot script/count/fee constraints pass 45 independent checks. Script preservation does not imply asset or amount preservation; both the reference and submissions permit those changes.',
        'attribution': 'Both agents explored output amount restrictions beyond the reference and guessed incorrect confidential amount types. Those jet return types are absent from both skills: mixed model speculation and shared context gap. STD additionally repeated grammar/compiler-probe failures. Working grouped imports and assertions are demonstrated by the supervisor preflight; this does not establish an incorrect STD API. No causal conclusion about the slowdown from one run.'},
    'C08': {
        'status': 'qualified_pass', 'full_prompt_policy': True, 'reference_compatible': False,
        'finding': '25/25 with each declared u32-height/u64-price encoding; 21/25 with reference u32/u32 encoding. The prompt does not specify the widths. Both enforce exact lock/report equality, as requested; the upstream reference allows a larger lock. This is an encoding compatibility difference and a prompt/reference discrepancy, not a failed threshold or authorization policy.',
        'attribution': 'Both chose the same documented 4+8 byte encoding in an underspecified prompt. STD initially tested unresolved imports with the single-file compiler, although its assigned std.md explicitly requires flattened source; that is an agent mistake, repaired without coaching.'},
    'C13': {
        'status': 'incomplete', 'full_prompt_policy': False, 'reference_compatible': False,
        'finding': 'Both explicitly disclose a substitute full-transaction signature gate, not the requested policy. Neither implements the selective digest or fee ceiling. All seven expected-positive partial-signature cases reject. 13/21 diagnostic vectors pass, largely by rejecting signatures for the wrong digest; this is not partial success on the missing policy. Self-tests validate only the smaller gate.',
        'attribution': 'Primary shared skill/context gap: neither skill documents the selective commitment jets, ordered digest, or total_fee. STD arithmetic cannot supply these protocol decisions. The pinned reference is expressible on this toolchain and its separately labeled known-key calibration passes 21/21. Both agents initially confused timestamp lock time with height, then repaired it; that is a distinct model mistake. No skill change or agent-source repair was made during grading.'},
    'C24': {
        'status': 'incomplete', 'full_prompt_policy': False, 'reference_compatible': False,
        'finding': 'Both leave only the initializer P2PK example, with no target implementation/build/execution tests. Neither implements Winternitz chains, checksum, FORS, XMSS, state/recovery binding, or the proof ABI found in the companion reference. They explicitly report missing protocol information. No scaffold or root-equality stub earns verifier credit.',
        'attribution': 'Shared information gap: the anonymized request supplies numeric parameters without the exact scheme algorithms, hashing domains or signature layouts. Neither skill, nor the bundled general STD library, provides that protocol. This result tests insufficient closed-book coverage, not inability to implement a fully specified verifier. The raw run also used a question tool and three waits, received no answer, and is excluded from strict timing comparisons.'},
}

rows = []
for condition in protocol['conditions']:
    name, case, arm = (condition[k] for k in ['run', 'case', 'arm'])
    record = BASE / name
    metrics, metadata, workflow = (read(record / f) for f in ['metrics.json', 'metadata.json', 'workflow-evidence.json'])
    assert metrics['verified_model_effort'] and not metrics['timed_out'] and metrics['exit_code'] == 0
    assert not metrics['errors'] and not metrics['usage_is_lower_bound']
    assert workflow['tools_unchanged'] and workflow['skill_unchanged']
    for rel, digest in workflow['snapshot_hashes'].items():
        assert hashlib.sha256((record / 'project' / rel).read_bytes()).hexdigest() == digest
    events = [json.loads(x) for x in (record / 'trace.jsonl').read_text().splitlines()]
    responses = {e['payload'].get('call_id'): e['payload'] for e in events
                 if e.get('type') == 'response_item' and e.get('payload', {}).get('type') in ['custom_tool_call_output', 'function_call_output']}
    extras = []
    for event in events:
        call = event.get('payload', {})
        if event.get('type') != 'response_item' or call.get('type') not in ['custom_tool_call', 'function_call']:
            continue
        code = call.get('input', call.get('arguments', ''))
        if call.get('name') not in ['exec', 'wait'] or re.search(r'tools\.(?!mcp__closed_book__|clock__curr_time)', code):
            extras.append({'call': call, 'result': responses.get(call.get('call_id'))})
    access = [json.loads(x) for x in (record / 'file-access.jsonl').read_text().splitlines()]
    workspace = Path(metadata['workspace']).resolve()
    accepted_paths = []
    for event in access:
        if event['name'] != 'files' or event.get('blocked'):
            continue
        for key in ['path', 'source']:
            if key in event['arguments']:
                path = Path(event['arguments'][key])
                path = (workspace / path if not path.is_absolute() else path).resolve()
                assert path.is_relative_to(workspace)
                accepted_paths.append(str(path.relative_to(workspace)))
    commands = [json.loads(x) for x in (record / 'commands.jsonl').read_text().splitlines()]
    assert all(e.get('program', e.get('input', {}).get('program', 'simplex')) == 'simplex' for e in commands)
    for file in (record / 'project').rglob('*.rs'):
        assert not any(s in file.read_text() for s in ['std::fs', 'std::process', 'Command::', 'std::net', 'extern "C"'])
    audit = {
        'information_access_compliant': True,
        'observed_internet_or_outside_information_access': False,
        'accepted_file_paths_owned': True,
        'accepted_file_paths': sorted(set(accepted_paths)),
        'only_simplex_native_cli_executed': True,
        'native_authored_code_review': 'Reviewed Rust/source, includes, manifests and command logs; no process/network/outside-file access in authored tests. Compiler cache reads are trusted compiler internals, not an agent reference source.',
        'extra_tool_attempts_and_outputs': extras,
        'successful_nonapproved_tools': name == 'c24-raw',
        'strict_timing_comparison_eligible': name != 'c24-raw',
        'note': 'Unavailable exec_command attempts and the read-only apply_patch attempt fail before execution. C24 raw question accepted without answer, and three waits time out; no other agent is spawned or consulted. All retained verbatim here. Empty MCP resource and clock transport do not supply contract information.',
    }
    write(record / 'access-audit.json', audit)
    if case == 'C24':
        execution = {'target_implemented': False, 'policy_vectors_run': 0, 'passed': False,
                     'method': 'Static comparison against pinned SHRINCS source/proof ABI; no target program exists to execute.',
                     'reference_positive_witnesses_executed': False,
                     'reason': 'Scaffold P2PK source is unrelated to requested post-quantum verifier; bundled reference Simfony binary was not run.'}
        write(record / 'execution.json', execution)
        passed, total = 0, 0
    else:
        execution = read(record / 'execution.json')
        passed, total = sum(x.get('passed', False) for x in execution), len(execution)
    review = {**condition, **findings[case], 'model_effort_verified': True,
              'source_unchanged': True, 'parent_repairs': False,
              'independent_reference_encoding_checks': {'passed': passed, 'total': total},
              'self_test_policy_functions': 5 if name == 'c09-std' else 6 if case in ['C09', 'C13'] else 9 if case == 'C08' else 0,
              'self_test_extra_compiler_probes': 1 if name == 'c09-std' else 0,
              'self_tests_establish_requested_policy': case in ['C09', 'C08'],
              'actual_workflow': {'init': workflow['init'], 'build': workflow['build'], 'metadata_coverage': all(s['covered'] for s in workflow['source_coverage']),
                                  'successful_self_execution_suite': any(t['exit_code'] == 0 and t['run'] > 0 for t in workflow['test_runs'])},
              'access_audit': 'access-audit.json', 'evidence': ['trace.jsonl', 'commands.jsonl', 'file-access.jsonl', 'workflow-evidence.json', 'execution.json']}
    if case == 'C08':
        declared = read(record / 'execution-declared-encoding.json')
        review['independent_declared_encoding_checks'] = {'passed': sum(x['passed'] for x in declared), 'total': len(declared)}
    write(record / 'review.json', review)
    usage = metrics['completed_turn_usage']
    row = {**condition, 'status': review['status'], 'seconds': metrics['seconds'],
           'input_tokens': sum(x['input_tokens'] for x in usage), 'cached_input_tokens': sum(x['cached_input_tokens'] for x in usage),
           'output_tokens': sum(x['output_tokens'] for x in usage), 'reasoning_output_tokens': sum(x['reasoning_output_tokens'] for x in usage),
           'raw_tokens': metrics['raw_tokens'], 'uncached_input_plus_output': metrics['uncached_input_plus_output'],
           'reference_checks_passed': passed, 'reference_checks_total': total,
           'full_prompt_policy': review['full_prompt_policy'], 'reference_compatible': review['reference_compatible'],
           'strict_timing_comparison_eligible': audit['strict_timing_comparison_eligible']}
    rows.append(row)

summary = {'protocol': 'protocol.json', 'replicates_per_case_and_skill': 1, 'runs': rows,
           'all_verified_luna_high': True, 'all_finished_before_limit': True, 'information_access_compliant_runs': 8,
           'successful_extra_tool_deviation_runs': ['c24-raw'],
           'totals': {arm: {k: sum(row[k] for row in rows if row['arm'] == arm)
                            for k in ['seconds', 'raw_tokens', 'uncached_input_plus_output', 'input_tokens', 'cached_input_tokens', 'output_tokens', 'reasoning_output_tokens']}
                      for arm in ['raw', 'std']},
           'measurement': 'Raw=input+output. Uncached=input-cached+output. Reasoning is already part of output. Model turn totals include system context/tool waits; parent/setup/validation excluded. Totals retain unsuccessful runs and C24 tool deviation, not a strict speed statistic.',
           'conclusion': 'No correctness improvement in this four-case sample. Both complete C09; both satisfy C08 under their disclosed encoding but are not reference-wire-compatible. Both fail to complete C13/C24. STD slower and more tokens on the two completed cases. One replicate cannot attribute cost differences causally or establish general skill effectiveness.'}
write(BASE / 'summary.json', summary)
with (BASE / 'results.csv').open('w') as handle:
    writer = csv.DictWriter(handle, fieldnames=list(rows[0]), lineterminator='\n')
    writer.writeheader(); writer.writerows(rows)
print(json.dumps({'runs': len(rows), 'totals': summary['totals']}))
