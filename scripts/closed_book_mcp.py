#!/usr/bin/env python3
"""Stdio MCP exposing only owned files and the assigned native CLI broker."""
import argparse
import datetime
import json
import shutil
import sys
from pathlib import Path

from restricted_cli_broker import own_path, execute_cli

p = argparse.ArgumentParser()
p.add_argument('record')
a = p.parse_args()
record = Path(a.record).resolve()
meta = json.loads((record / 'metadata.json').read_text())
workspace = Path(meta['workspace']).resolve()

def tool(name, description, props, required):
    return {'name': name, 'description': description, 'inputSchema': {
        'type': 'object', 'properties': props, 'required': required,
        'additionalProperties': False}}

string = {'type': 'string'}
TOOLS = [
    tool('files', 'Read, write, edit, list, search, copy, create or remove owned workspace files. Skill files are read-only. No commands or outside files.', {
        'action': {'type': 'string', 'enum': ['read', 'write', 'edit', 'list', 'search', 'copy', 'mkdir', 'remove']},
        'path': string, 'text': string, 'old': string, 'source': string,
        'offset': {'type': 'integer', 'minimum': 0},
        'limit': {'type': 'integer', 'minimum': 1, 'maximum': 1000}}, ['action', 'path']),
    tool('cli', 'Run only the assigned native CLIs. No shell/interpreter/network/install/regtest. Simplex ordinary tests require --no-simplex. Complete stdout and stderr saved in workspace. Commands are synchronous: do not duplicate one while it runs.', {
        'program': {'type': 'string', 'enum': meta['allowed_cli']},
        'argv': {'type': 'array', 'items': {'type': 'string'}}, 'cwd': string,
        'stdout_file': string, 'timeout_seconds': {'type': 'integer', 'minimum': 1, 'maximum': 180}}, ['program', 'argv'])
]

def files(data):
    action = data['action']
    path = own_path(workspace, data['path'], write=action not in ['read', 'list', 'search'])
    if action == 'read':
        lines = path.read_text().splitlines()
        start, limit = data.get('offset', 0), data.get('limit', 250)
        return {'path': str(path.relative_to(workspace)), 'total_lines': len(lines),
                'offset': start, 'text': '\n'.join(lines[start:start+limit])}
    if action == 'write':
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(data['text'])
    elif action == 'edit':
        before = path.read_text()
        if not data['old'] or before.count(data['old']) != 1:
            raise ValueError('Edit old text must match exactly once; read and retry.')
        path.write_text(before.replace(data['old'], data['text'], 1))
    elif action == 'list':
        return {'paths': [str(f.relative_to(workspace)) + ('/' if f.is_dir() else '')
                          for f in sorted(path.iterdir()) if f.name not in ['toolbox', 'tmp']]}
    elif action == 'search':
        matches = []
        candidates = [path] if path.is_file() else sorted(path.rglob('*'))
        for item in candidates:
            if not item.is_file() or any(s in item.relative_to(workspace).parts for s in ['toolbox', 'tmp', 'target', '.git']):
                continue
            checked = own_path(workspace, str(item))
            try:
                for i, line in enumerate(checked.read_text().splitlines(), 1):
                    if data['text'] in line:
                        matches.append({'path': str(item.relative_to(workspace)), 'line': i, 'text': line})
                        if len(matches) >= data.get('limit', 100):
                            return {'matches': matches, 'truncated': True}
            except UnicodeError:
                continue
        return {'matches': matches, 'truncated': False}
    elif action == 'copy':
        source = own_path(workspace, data['source'])
        path.parent.mkdir(parents=True, exist_ok=True)
        if source.is_dir():
            if any(f.is_symlink() for f in source.rglob('*')):
                raise ValueError('Recursive copy of symlinks is unavailable.')
            shutil.copytree(source, path, ignore=shutil.ignore_patterns('target', '.git', '__pycache__'))
        else:
            shutil.copyfile(source, path)
    elif action == 'mkdir':
        path.mkdir(parents=True, exist_ok=True)
    elif action == 'remove':
        if path == workspace:
            raise ValueError('Cannot remove workspace root.')
        shutil.rmtree(path) if path.is_dir() else path.unlink()
    return {'action': action, 'path': str(path.relative_to(workspace))}

for line in sys.stdin:
    try:
        request = json.loads(line)
        if 'id' not in request:
            continue
        method = request['method']
        if method == 'initialize':
            result = {'protocolVersion': '2024-11-05', 'capabilities': {'tools': {}},
                      'serverInfo': {'name': 'closed-book', 'version': '1.0'}}
        elif method == 'tools/list':
            result = {'tools': TOOLS}
        elif method in ['resources/list', 'resources/templates/list', 'prompts/list']:
            result = {'resources': [], 'resourceTemplates': [], 'prompts': []}
        elif method == 'tools/call':
            params = request['params']; data = params['arguments']
            entry = {'utc': datetime.datetime.now(datetime.timezone.utc).isoformat(), 'name': params['name'], 'arguments': data}
            try:
                value = files(data) if params['name'] == 'files' else execute_cli(workspace, meta, data, record) if params['name'] == 'cli' else (_ for _ in ()).throw(ValueError('Unknown tool'))
                entry['blocked'] = False
                result = {'content': [{'type': 'text', 'text': json.dumps(value)}],
                          'isError': bool(value.get('exit_code', 0))}
            except Exception as error:
                entry.update(blocked=True, error=str(error))
                result = {'content': [{'type': 'text', 'text': str(error)}], 'isError': True}
            with (record / 'file-access.jsonl').open('a') as log:
                log.write(json.dumps(entry) + '\n')
        elif method == 'ping':
            result = {}
        else:
            raise ValueError('Unsupported method')
        print(json.dumps({'jsonrpc': '2.0', 'id': request['id'], 'result': result}), flush=True)
    except Exception as error:
        print(json.dumps({'jsonrpc': '2.0', 'id': request.get('id'),
                          'error': {'code': -32603, 'message': str(error)}}), flush=True)
