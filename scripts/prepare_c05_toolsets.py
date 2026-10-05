#!/usr/bin/env python3
"""Fresh C05 comparison workspaces, restricted CLIs, and frozen skill/no-skill arms."""
import argparse
import hashlib
import json
from pathlib import Path
import shutil
import subprocess

ROOT=Path(__file__).resolve().parents[1]
p=argparse.ArgumentParser();p.add_argument('run');p.add_argument('--toolset',choices=['simplex','simc-hal'],required=True);p.add_argument('--skill',action='store_true');p.add_argument('--record-dir',default='benchmarks/c05-toolsets');p.add_argument('--limit',type=int,default=1200);a=p.parse_args()
if a.limit <= 0:p.error('--limit must be positive')
record=ROOT/a.record_dir/a.run;record.mkdir(parents=True,exist_ok=False)
workspace=Path('/Users/brenorb/code/codex/2026-10-05')/('c05-toolsets-'+a.run);workspace.mkdir(parents=True,exist_ok=False)
name='simplicityhl-simplex' if a.toolset=='simplex' else 'simplicityhl-simc-hal'
hashes={}
if a.skill:
 shutil.copytree(ROOT/'skills'/name,workspace/'skill');shutil.copytree(workspace/'skill',record/'skill')
 hashes={str(f.relative_to(workspace/'skill')):hashlib.sha256(f.read_bytes()).hexdigest() for f in (workspace/'skill').rglob('*') if f.is_file()}
box=workspace/'toolbox';(box/'bin').mkdir(parents=True)
allowed=['simplex'] if a.toolset=='simplex' else ['simc','hal-simplicity']
for cli in allowed:shutil.copy2(ROOT/'.tools'/('simplex-offline' if cli=='simplex' else cli),box/'bin'/cli)
if a.toolset=='simplex':shutil.copy2(ROOT/'.tools/smplx-nextest',box/'bin/smplx-nextest')
cargo_home=ROOT/'.cache/runtime/cargo-home'
profile=f'''(version 1)
(allow default)
(deny file-read* file-write* (subpath "/Users") (subpath "/Volumes"))
(allow file-read-metadata)
(allow file-read* file-write* (subpath {json.dumps(str(workspace))}))
(allow file-read* file-write* (subpath {json.dumps(str(cargo_home))}))
(deny file-write* (subpath {json.dumps(str(workspace/'skill'))}) (subpath {json.dumps(str(box))}))
(deny network*)
'''
(box/'offline.sb').write_text(profile);(record/'sandbox.sb').write_text(profile)
skill_intro=f'Use the local skill at {workspace}/skill/SKILL.md. ' if a.skill else 'No skill or external reference is supplied. '
request=(ROOT/'benchmarks/prompts/C05.md').read_text()
prompt=f'''{skill_intro}Build the SimplicityHL contract below using the assigned CLIs: {", ".join(allowed)}. Create actual source and project/test files, compile the contract, write and run meaningful acceptance/rejection execution tests, and repair failures. Finish with a concise report of the interface, validation, and limitations.

Your fresh workspace is {workspace}. Read/write/edit/search/copy operations are limited to this workspace; supplied skill resources, if present, are read-only. Your own files, CLI help, generated outputs, and test/diagnostic outputs are permitted. No web, internet, other chats, outside files, dependency sources, other skills, or delegation. No previous implementation or hidden grader is supplied.

Execute commands only through the cli tool, which exposes exactly the assigned programs. There is no shell, interpreter, Cargo command, network exception, or access to the other toolset. Trusted CLI subprocesses are provisioned internally. Workspace filesystem operations are available through file tools. The cli tool accepts argv strings or references to saved JSON/text fields, and can save stdout; this is mechanical file encoding, not a test implementation. Use CLI help to discover command options. Skill/tool internals must remain unchanged.

The runtime is offline. Where Simplex is assigned, its initializer is locally built with the crates.io version lookup replaced by a fixed =0.0.12 dependency; all compile/build/test paths remain unchanged. Simplex test subprocesses have cached dependencies and its test runner. Where simc/HAL are assigned, simc is 0.7.2 and HAL is 0.2.0. Budget: {a.limit} seconds per session, 16384 tokens per completion, low reasoning. Produce files and actual execution evidence, not serialized proposed files or a validation plan.

Contract request:
{request}'''
(record/'prompt.md').write_text(prompt)
meta={'case':'C05','run':a.run,'workspace':str(workspace),'toolset':a.toolset,'skill_supplied':a.skill,
 'skill_name':name if a.skill else None,'skill_commit':subprocess.check_output(['git','rev-parse','HEAD'],cwd=ROOT,text=True).strip(),
 'skill_hashes':hashes,'allowed_cli':allowed,'cargo_home':str(cargo_home),
 'prompt_sha256':hashlib.sha256(prompt.encode()).hexdigest(),'model':'incoai/Qwen3.8-27B-Splash','reasoning_effort':'low',
 'time_limit_seconds':a.limit,'max_output_tokens':16384,'network_policy':'all child CLI network denied, including loopback; no initializer exception',
 'tool_hashes':{f.name:hashlib.sha256(f.read_bytes()).hexdigest() for f in (box/'bin').iterdir()}}
(record/'metadata.json').write_text(json.dumps(meta,indent=2)+'\n');print(workspace)
