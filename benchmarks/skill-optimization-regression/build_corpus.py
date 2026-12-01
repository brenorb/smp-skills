#!/usr/bin/env python3
"""Reproduce prompts, private rubrics, and manifest from frozen local snapshots."""
import argparse
import hashlib
import json
import re
from pathlib import Path

HERE = Path(__file__).resolve().parent


def sha(value):
    return hashlib.sha256(value).hexdigest()


def encoded(value):
    return (json.dumps(value, indent=2, ensure_ascii=False) + '\n').encode()


def policy_clauses(body):
    clauses = []
    for paragraph in re.split(r'\n\s*\n', body):
        paragraph = paragraph.strip()
        if not paragraph or paragraph.startswith('## '):
            continue
        if paragraph.startswith('|'):
            rows = paragraph.splitlines()
            header = rows[0]
            clauses.extend(header + '\n' + row for row in rows[2:] if row.strip())
        else:
            clauses.extend(piece.strip() for piece in re.split(r'\n(?=- |\d+\. )', paragraph) if piece.strip())
    return clauses


def split_c23(section):
    numbered = list(re.finditer(r'^([1-7])\. \*\*([^*]+)\*\*.*$', section, re.M))
    assert [match[1] for match in numbered] == list('1234567')
    shared_prefix = section[:numbered[0].start()]
    shared_suffix = section[numbered[-1].end():]
    assert shared_suffix.strip(), 'C23 must retain its trailing shared context'
    return shared_prefix, numbered, shared_suffix


def build():
    raw = (HERE / 'private/sources/requests.md').read_bytes()
    text = raw.decode()
    index = (HERE / 'private/sources/implementations.md').read_text()
    headings = list(re.finditer(r'^## (C\d{2})\n', text, re.M))
    assert [h[1] for h in headings] == [f'C{i:02}' for i in range(1, 25)]
    prefix = text[:headings[0].start()]
    sections = {h[1]: text[h.start():headings[i+1].start() if i+1 < len(headings) else len(text)] for i,h in enumerate(headings)}
    index_rows = {m[1]: m[2] for m in re.finditer(r'^\| (C\d{2}) \| (.+)$', index, re.M)}
    titles = {key: value.split(' | ')[0] for key, value in index_rows.items()}
    common = [line for line in prefix.splitlines() if line.startswith('- ')]
    files, cases, oracles = {}, [], {}
    for family, section in sections.items():
        if family in {'C10', 'C11'}:
            continue
        units = [(family, section, None)]
        if family == 'C23':
            common_context, numbered, shared_suffix = split_c23(section)
            units = []
            for i, match in enumerate(numbered):
                clause = section[match.start():match.end()]
                derived = (f'## C23-{i+1:02}\n\nScope: implement only {match[2].rstrip(":")}. '
                           'The following original C23 introduction describes shared architecture; other predicates are context, not additional implementation tasks. '
                           'Supply any required host-script inputs as parameters or fixtures and disclose assumptions.\n\n'
                           + common_context + clause + shared_suffix)
                units.append((f'C23-{i+1:02}', derived, match[2].rstrip(':')))
        for case_id, body, split_title in units:
            prompt = (prefix + body).encode()
            prompt_path = f'prompts/{case_id}.md'
            files[prompt_path] = prompt
            limitations = ['Expert predicate-equivalence review only; no executable oracle is bundled or claimed.']
            if family == 'C12': limitations.append('No matching positive transaction fixture is established for the fixed digest.')
            if family in {'C13','C14','C15','C16','C17','C18'}: limitations.append('Historical audit does not establish valid signed-spend positives for every scheme.')
            if family in {'C19','C20','C21','C22','C23'}: limitations.append('Standalone predicates do not establish complete, conserved multi-input transaction lifecycles or host correctness.')
            if family == 'C24': limitations.append('Requires a cryptography-qualified reviewer; reference reconstruction fixtures are not execution of a recreated verifier.')
            checks = []
            # Paragraphs preserve policy context (including tables and branch definitions).
            policy_blocks = policy_clauses(body)
            for position, excerpt in enumerate(common + policy_blocks, 1):
                checks.append({'id':f'policy_{position:02}', 'kind':'policy', 'expected':True,
                    'method':'expert', 'criterion':'The submitted implementation satisfies this complete clause under the stated shared conventions; reject omissions and extra restrictions.',
                    'source_excerpt':excerpt, 'evidence':f'private/sources/requests.md#{family}',
                    'review_rule':'Trace each requirement to source lines or a documented counterexample. Mark unknown as incomplete, not pass.'})
            cases.append({'id':case_id, 'family':family, 'title':split_title or titles[family],
                'prompt':prompt_path, 'prompt_sha256':sha(prompt),
                'source_section_sha256':sha(section.encode()),
                'derivation':'shared prefix plus exact source section' if not split_title else 'shared prefix plus explicitly scoped exact C23 shared prefix/suffix and one selected numbered predicate',
                'compile_expected':True, 'evaluation_mode':'expert_policy_review', 'limitations':limitations})
            oracles[case_id] = {'reference_index_row':index_rows[family],
                'reviewed_source':'private/sources/source-review.json', 'checks':checks}
    sources = [dict(path=f'private/sources/{name}', sha256=sha((HERE/f'private/sources/{name}').read_bytes())) for name in ['requests.md','implementations.md','source-review.json']]
    oracle_bytes=encoded({'schema_version':2, 'cases':oracles})
    files['private/oracles.json']=oracle_bytes
    excluded=[{'id':case_id,'reason':'No practical positive witness is known; negative-only execution cannot establish liveness or full correctness. Preserved in the raw source snapshot; excluded from the scored review set.'} for case_id in ['C10','C11']]
    manifest={'schema_version':2,'suite':{'id':'simplicity-skill-optimization-regression','role':'development-regression',
        'optimized_against':'Examples were reported as optimization material; exact historical prompt-version exposure is unverified.',
        'expected_task_count':len(cases),'source_family_count':len({c['family'] for c in cases}),
        'status':'ready-for-expert-review','execution_status':'not-run'},
        'provenance':{'working_source':'BLOCKSTREAM/anonymized-contract-recreation-set.md',
        'version':'Corrected root source, frozen 2026-10-28; byte-identical to the archived corrected set.',
        'historical_comparability':'Do not rescore old runs against changed requirements or claim held-out generalization.',
        'sources':sources},'oracle':{'path':'private/oracles.json','sha256':sha(oracle_bytes)},
        'excluded_cases':excluded,'cases':cases}
    files['manifest.json']=encoded(manifest)
    return files


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--check',action='store_true',help='Compare regenerated bytes without writing')
    args=parser.parse_args()
    mismatches=[]
    for name, content in build().items():
        path=HERE/name
        if args.check:
            if not path.is_file() or path.read_bytes()!=content: mismatches.append(name)
        else:
            path.parent.mkdir(parents=True,exist_ok=True)
            path.write_bytes(content)
    if mismatches:
        raise SystemExit('Regeneration mismatch: '+', '.join(mismatches))
    print('Reproduction matches frozen snapshots.' if args.check else 'Built 28 expert-review tasks across 22 source families; C10/C11 excluded.')


if __name__=='__main__':
    main()
