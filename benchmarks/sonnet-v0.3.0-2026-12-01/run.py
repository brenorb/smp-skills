#!/usr/bin/env python3
"""Run fresh, closed-book, offline Sonnet sessions: contract requests (C..) and fuzz-test tasks (F..).

Each session gets: one request plus the shared conventions, one frozen skill copy, an empty
workspace, and two MCP tools (owned files, simplex CLI under a no-network sandbox). No built-in
tools, settings, memory, plugins or skills. Grading happens later, outside the session.
"""
import threading, argparse, hashlib, json, os, re, shutil, subprocess, sys, time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
sys.path.insert(0, str(HERE))
from fuzz_tasks import TASKS
PROMPTS = ROOT / 'benchmarks/spec-corrections-2026-10-09/corrected/anonymized-contract-recreation-set.md'

p = argparse.ArgumentParser()
p.add_argument('arm')
p.add_argument('skill', type=Path, help='frozen skill directory')
p.add_argument('--bench', type=Path, required=True, help='toolbox/, cargo-home/ and warm-target/ live here')
p.add_argument('--cases', nargs='+', required=True)
p.add_argument('--reps', type=int, default=1)
p.add_argument('--first-rep', type=int, default=1)
p.add_argument('--jobs', type=int, default=6)
p.add_argument('--model', default='claude-sonnet-5-5')
p.add_argument('--time-limit', type=int, default=2400)
p.add_argument('--budget', default='4')
p.add_argument('--max-utilization', type=float, default=0.85, help='start no more sessions once a usage window reaches this')
a = p.parse_args()
bench = a.bench.resolve()

parts = re.split(r'^## (.+?)\s*$', PROMPTS.read_text(), flags=re.M)
sections = {k.strip(): v.strip() for k, v in zip(parts[1::2], parts[2::2])}
conventions = sections['Shared conventions']
REFERENCES = {'C16': ['C15']}  # C16 takes its prefix and annex encoding from C15

def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()

STOP = threading.Event()

def run(case, rep):
    if STOP.is_set():
        return
    name = f'{case.lower()}-r{rep}'
    record = HERE / 'runs' / a.arm / name
    if (record / 'metrics.json').exists():
        return  # already done
    record.mkdir(parents=True, exist_ok=False)
    ws = bench / 'runs' / a.arm / name
    shutil.rmtree(ws, ignore_errors=True)
    ws.mkdir(parents=True)
    shutil.copytree(a.skill, ws / 'skill', ignore=shutil.ignore_patterns('__pycache__', '*.pyc'))
    box = ws / 'toolbox'
    shutil.copytree(bench / 'toolbox', box)
    (ws / 'tmp').mkdir()
    subprocess.run(['cp', '-cR', bench / 'mirror', box / 'mirror'], check=True)
    (box / 'gitconfig').write_text(f'[url "{box}/mirror/"]\n\tinsteadOf = https://github.com/BlockstreamResearch/\n[safe]\n\tdirectory = *\n[protocol "file"]\n\tallow = always\n')
    subprocess.run(['cp', '-cR', bench / 'warm-target', ws / 'tmp/target'], check=True)
    cargo = bench / 'cargo-home'
    q = lambda x: json.dumps(str(x))
    (box / 'offline.sb').write_text(f'''(version 1)
(allow default)
(deny file-read* file-write* (subpath "/Users") (subpath "/Volumes") (subpath {q(bench.parent)}))
(allow file-read-metadata)
(allow file-read* file-write* (subpath {q(ws)}))
(allow file-read* (subpath {q(cargo)}))
(allow file-write* (subpath {q(cargo)}))
(deny file-write* (subpath {q(ws / 'skill')}) (subpath {q(box)}))
(deny network*)
''')
    rules = f'''Your fresh workspace is {ws}. The skill and its bundled resources, your own project files (including installed dependencies), CLI help and diagnostics are the only permitted information sources.

Only the `files` and `cli` tools are available. Execute commands through cli, program simplex. No shell, Python, direct Cargo or downloads. The session is offline; Cargo dependencies are provisioned and `simplex install` works for packages of github.com/BlockstreamResearch. Run tests with `simplex test --no-simplex --show-output` or `simplex test --fuzz --show-output`; regtest is unavailable. Keep skill/ and toolbox/ unchanged. Commands are synchronous; wait for each result. Session limit: {a.time_limit} seconds. Create real files and execute tests; a validation plan is not execution.
'''
    if case in TASKS:
        prompt = f'''Use the local skill at {ws}/skill/SKILL.md. Create a project with `simplex init contract`, save the contract below unchanged as `contract/simf/contract.simf` (remove the sample contract and test), and write fuzz tests for it in `contract/tests/`. The tests must pass on this contract and fail on any contract that accepts a spend the specification rejects or rejects one it accepts. Run them. Finish with a short report.

{rules}
# Specification

{TASKS[case]['spec']}

# Contract

```
{TASKS[case]['src']}```
'''
    else:
        prompt = f'''Use the local skill at {ws}/skill/SKILL.md to build the contract below with Simplex. Read it first, then the references it points to as needed. Create a project with `simplex init contract`; the entry point of the spending program is `contract/simf/contract.simf`. Compile it, write and run meaningful tests, and repair failures. Finish with a concise report of the interface, validation and any limitations. Do not substitute a stub or smaller module for the requested policy; disclose incomplete work.

{rules}
# Shared conventions

{conventions}

# Contract request

{sections[case]}
'''
    for other in REFERENCES.get(case, []):
        prompt += f'\n# Referenced definitions ({other})\n\nOnly for the definitions the request above refers to; do not implement this contract.\n\n{sections[other]}\n'
    (record / 'prompt.md').write_text(prompt)
    meta = dict(case=case, rep=rep, arm=a.arm, run=name, workspace=str(ws), model=a.model,
                allowed_cli=['simplex'], cargo_home=str(cargo), time_limit_seconds=a.time_limit,
                prompt_sha256=hashlib.sha256(prompt.encode()).hexdigest(),
                skill_hashes={str(f.relative_to(ws / 'skill')): sha(f) for f in sorted((ws / 'skill').rglob('*')) if f.is_file()},
                tool_hashes={f.name: sha(f) for f in (box / 'bin').iterdir()})
    (record / 'metadata.json').write_text(json.dumps(meta, indent=1) + '\n')
    mcp = {'mcpServers': {'bench': {'command': sys.executable, 'args': [str(HERE / 'mcp_server.py'), str(record)],
                                    'env': {'CARGO_TARGET_DIR': str(ws / 'tmp/target'), 'GIT_CONFIG_GLOBAL': str(box / 'gitconfig'), 'GIT_CONFIG_NOSYSTEM': '1'}}}}
    (ws / 'tmp/mcp.json').write_text(json.dumps(mcp))
    env = {k: v for k, v in os.environ.items() if not k.startswith(('CLAUDECODE', 'CLAUDE_CODE_', 'CARGO_'))}
    for k in ('CLAUDE_CODE_OAUTH_TOKEN', 'CLAUDE_CODE_OAUTH_TOKEN_FILE_DESCRIPTOR'):
        if k in os.environ:
            env[k] = os.environ[k]
    env.update(MCP_TOOL_TIMEOUT='240000', CLAUDE_CODE_DISABLE_AUTO_MEMORY='1', PYTHONDONTWRITEBYTECODE='1')
    cmd = ['claude', '-p', prompt, '--model', a.model, '--tools', '', '--strict-mcp-config', '--mcp-config', str(ws / 'tmp/mcp.json'),
           '--setting-sources', '', '--disable-slash-commands', '--no-session-persistence', '--max-budget-usd', a.budget,
           '--allowedTools', 'mcp__bench__files', 'mcp__bench__cli', '--output-format', 'stream-json', '--verbose']
    start = time.time()
    timed_out = False
    with (record / 'stream.jsonl').open('w') as out, (record / 'stderr.txt').open('w') as err:
        try:
            code = subprocess.run(cmd, cwd=ws, env=env, stdout=out, stderr=err, stdin=subprocess.DEVNULL, timeout=a.time_limit).returncode
        except subprocess.TimeoutExpired:
            code, timed_out = None, True
    result = {}
    tools = set()
    for line in (record / 'stream.jsonl').read_text().splitlines():
        try:
            e = json.loads(line)
        except ValueError:
            continue
        if e.get('type') == 'system' and e.get('subtype') == 'init':
            tools = {'tools': e.get('tools'), 'model': e.get('model'), 'skills': e.get('skills'), 'mcp': e.get('mcp_servers')}
        if e.get('type') == 'rate_limit_event':
            for w, u in (e.get('rate_limit_info', {}).get('unifiedWindows') or {}).items():
                if u.get('utilization', 0) >= a.max_utilization:
                    print('usage window', w, 'at', u['utilization'], '- starting no more sessions', flush=True)
                    STOP.set()
        if e.get('type') == 'result':
            result = {k: e.get(k) for k in ('subtype', 'is_error', 'num_turns', 'duration_ms', 'total_cost_usd', 'usage')}
            (record / 'response.md').write_text(str(e.get('result', '')))
    project = ws / 'contract'
    if not (project / 'Cargo.toml').exists():
        found = [f.parent for f in ws.glob('*/Cargo.toml') if f.parent.name not in ('toolbox', 'tmp', 'skill')]
        project = found[0] if found else None
    if project:
        shutil.copytree(project, record / 'project', ignore=shutil.ignore_patterns('target', '.git', 'deps', 'fuzz-failures'))
    unchanged = all(sha(ws / 'skill' / f) == h for f, h in meta['skill_hashes'].items())
    metrics = dict(run=name, arm=a.arm, case=case, rep=rep, exit=code, timed_out=timed_out, seconds=round(time.time() - start, 1),
                   skill_unchanged=unchanged, session=tools, project=bool(project), **result)
    (record / 'metrics.json').write_text(json.dumps(metrics, indent=1) + '\n')
    shutil.rmtree(ws / 'tmp/target', ignore_errors=True)
    if result.get('is_error') or code != 0:
        # usage limit, API error or timeout kill: keep it, but never as a graded run
        if not timed_out:
            reply = (record / 'response.md').read_text() if (record / 'response.md').exists() else ''
            if 'limit' in reply:
                STOP.set()
            dest = HERE / 'runs-excluded/aborted' / a.arm / f'{name}-{int(time.time())}'
            dest.parent.mkdir(parents=True, exist_ok=True)
            shutil.move(record, dest)
            shutil.rmtree(ws, ignore_errors=True)
            print(a.arm, name, 'ABORTED', reply[:80], flush=True)
            return
    print(a.arm, name, metrics.get('subtype'), metrics['seconds'], 's', metrics.get('num_turns'), 'turns $', metrics.get('total_cost_usd'), flush=True)

jobs = [(c, r) for r in range(a.first_rep, a.first_rep + a.reps) for c in a.cases]
with ThreadPoolExecutor(a.jobs) as pool:
    futures = [pool.submit(run, *j) for j in jobs]
for j, f in zip(jobs, futures):
    if f.exception():
        print('FAILED', j, repr(f.exception()), flush=True)
if STOP.is_set():
    sys.exit(3)   # usage limit: tell the caller to stop starting runs
