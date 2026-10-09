#!/usr/bin/env python3
"""Run a fresh Luna High Codex session with just the closed-book MCP toolset."""
import argparse
import datetime
import hashlib
import json
import os
import signal
import subprocess
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
p = argparse.ArgumentParser(); p.add_argument('record'); p.add_argument('--limit', type=int, default=21600)
a = p.parse_args(); record = Path(a.record).resolve()
meta = json.loads((record / 'metadata.json').read_text())
home = ROOT / '.cache/std-luna' / record.name
home.mkdir(parents=True, exist_ok=False)
(home / 'auth.json').symlink_to(Path.home() / '.codex/auth.json')
config = f'''model = "gpt-6-luna"
model_reasoning_effort = "high"
approval_policy = "never"
web_search = "disabled"
project_doc_max_bytes = 0
[features]
shell_tool = false
unified_exec = false
multi_agent = false
apps = false
plugins = false
hooks = false
browser_use = false
browser_use_external = false
computer_use = false
image_generation = false
in_app_browser = false
view_image = false
goals = false
memories = false
skill_search = false
skip_host_skill_discovery = true
code_mode_host = true
sleep_tool = false
[mcp_servers.closed_book]
command = "/opt/homebrew/bin/python3"
args = [{json.dumps(str(ROOT / 'scripts/closed_book_mcp.py'))}, {json.dumps(str(record))}]
required = true
enabled_tools = ["files", "cli"]
startup_timeout_sec = 20
tool_timeout_sec = 200
[mcp_servers.closed_book.tools.cli]
approval_mode = "approve"
[mcp_servers.closed_book.tools.files]
approval_mode = "approve"
'''
    # Isolated state/auth is transport only; it is outside the model's file tool.
disabled = sorted({str(p.parent) for base in [Path.home()/'.agents/skills', Path.home()/'.codex/skills'] for p in base.glob('*/SKILL.md')})
disabled += [str(home/'skills/.system'/p.name) for p in (ROOT/'.cache/std-luna/runner-preflight-4/skills/.system').iterdir() if p.is_dir()]
config += '\n[skills]\nmax_context_tokens = 1\nconfig = [' + ','.join('{path=' + json.dumps(str(Path(x)/'SKILL.md')) + ',enabled=false}' for x in disabled) + ']\n'
(home / 'config.toml').write_text(config)
(record / 'codex-config.toml').write_text(config)
cmd = ['codex', 'exec', '--json', '--ignore-rules', '--skip-git-repo-check',
       '--color', 'never', '-s', 'read-only', '-m', 'gpt-6-luna', '-c', 'model_reasoning_effort="high"',
       '-C', meta['workspace'], '-o', str(record / 'response.md'), '-']
env = os.environ.copy(); env.update(CODEX_HOME=str(home))
start = time.monotonic(); started = datetime.datetime.now(datetime.timezone.utc).isoformat()
with (record / 'stdout.jsonl').open('w') as stdout, (record / 'stderr.txt').open('w') as stderr:
    proc = subprocess.Popen(cmd, env=env, stdin=subprocess.PIPE, stdout=stdout, stderr=stderr, start_new_session=True)
    (record / 'pid').write_text(str(proc.pid) + '\n')
    timed_out = False
    try:
        proc.communicate((record / 'prompt.md').read_bytes(), timeout=a.limit)
    except subprocess.TimeoutExpired:
        timed_out = True; os.killpg(proc.pid, signal.SIGTERM)
        try: proc.communicate(timeout=15)
        except subprocess.TimeoutExpired: os.killpg(proc.pid, signal.SIGKILL); proc.communicate()
seconds = time.monotonic() - start
events = []
for line in (record / 'stdout.jsonl').read_text().splitlines():
    try: events.append(json.loads(line))
    except ValueError: pass
usage = [e.get('usage') for e in events if e.get('type') == 'turn.completed']
audit = {'skill_unchanged': all(hashlib.sha256((Path(meta['workspace']) / 'skill' / k).read_bytes()).hexdigest() == v for k, v in meta['skill_hashes'].items()),
         'tools_unchanged': all(hashlib.sha256((Path(meta['workspace']) / 'toolbox/bin' / k).read_bytes()).hexdigest() == v for k, v in meta['tool_hashes'].items())}
metrics = {'started_at': started, 'ended_at': datetime.datetime.now(datetime.timezone.utc).isoformat(),
           'seconds': seconds, 'exit_code': proc.returncode, 'timed_out': timed_out,
           'model': 'gpt-6-luna', 'reasoning_effort': 'high', 'completed_turn_usage': usage,
           'errors': [e for e in events if e.get('type') in ['error', 'turn.failed']], 'audit': audit}
(record / 'metrics.json').write_text(json.dumps(metrics, indent=2) + '\n')
print(json.dumps(metrics))
