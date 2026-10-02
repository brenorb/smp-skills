#!/usr/bin/env python3
"""Prepare isolated, tool-enabled Luna workspaces; no solution or hidden grader supplied."""
import argparse
import hashlib
import json
from pathlib import Path
import shutil
import subprocess

p=argparse.ArgumentParser()
p.add_argument('case')
p.add_argument('run')
p.add_argument('--record-dir',default='benchmarks/workflow')
p.add_argument('--workspace-prefix',default='luna-simplex')
p.add_argument('--model',default='gpt-6-luna')
p.add_argument('--reasoning',default='high')
p.add_argument('--skill-dir',default='skills/simplicityhl-simplex')
p.add_argument('--skill-commit')
a=p.parse_args()
root=Path(__file__).resolve().parents[1]
record=root/a.record_dir/a.run
record.mkdir(parents=True,exist_ok=False)
workspace=Path('/Users/brenorb/code/codex/2026-10-01')/(a.workspace_prefix+'-'+a.run)
workspace.mkdir(parents=True,exist_ok=True)
shutil.copytree(root/a.skill_dir,workspace/'skill')
shutil.copytree(workspace/'skill',record/'skill')
toolbox=workspace/'toolbox'
(toolbox/'bin').mkdir(parents=True)
for name in ['simplex','smplx-nextest','elementsd','electrs']:
    shutil.copy2(root/'.tools'/name,toolbox/'bin'/name)
rg=Path('/Applications/ChatGPT.app/Contents/Resources/codex-cli/codex-path/rg')
if rg.exists(): shutil.copy2(rg, toolbox/'bin/rg')
cargo_home=root/'.cache/runtime/cargo-home'
profile=f'''(version 1)
(allow default)
(deny file-read* file-write* (subpath "/Users") (subpath "/Volumes"))
(allow file-read-metadata)
(allow file-read* file-write* (subpath {json.dumps(str(workspace))}))
(allow file-read* file-write* (subpath {json.dumps(str(cargo_home))}))
(deny file-write* (subpath {json.dumps(str(workspace/'skill'))}) (subpath {json.dumps(str(toolbox))}))
(deny network*)
(allow network-inbound network-outbound (local ip "localhost:*") (remote ip "localhost:*"))
'''
(toolbox/'offline.sb').write_text(profile)
(toolbox/'init.sb').write_text(profile.replace('(deny network*)','(allow network*)'))
launcher='''#!/usr/bin/python3
import datetime,json,os,pathlib,re,subprocess,sys,time
box=pathlib.Path(__file__).resolve().parent
args=sys.argv[1:]
if not args: raise SystemExit("Usage: toolbox/run COMMAND [ARGUMENT...]")
init=args[:2]==["simplex","init"] and len(args)<=3 and (len(args)==2 or re.fullmatch(r"[a-zA-Z0-9_][a-zA-Z0-9_-]*",args[2]))
profile=box/("init.sb" if init else "offline.sb")
if args[0] in ["simplex","smplx-nextest","elementsd","electrs"]:
 args[0]=str(box/"bin"/args[0])
env=os.environ.copy()
env["PATH"]=str(box/"bin")+":/opt/homebrew/bin:/usr/bin:/bin:/usr/sbin:/sbin"
env["CARGO_HOME"]=__CARGO_HOME__
env["CARGO_NET_OFFLINE"]="true"
env["RUST_BACKTRACE"]="0"
started=time.monotonic()
result=subprocess.run(["/usr/bin/sandbox-exec","-f",str(profile),*args],env=env)
entry={"utc":datetime.datetime.utcnow().isoformat()+"Z","cwd":os.getcwd(),"argv":sys.argv[1:],"init_metadata_network_exception":bool(init),"seconds":time.monotonic()-started,"exit_code":result.returncode}
with (box/"commands.jsonl").open("a") as file: file.write(json.dumps(entry)+"\\n")
raise SystemExit(result.returncode)
'''.replace('__CARGO_HOME__',repr(str(cargo_home)))
(toolbox/'run').write_text(launcher)
(toolbox/'run').chmod(0o755)
request=(root/'benchmarks/prompts'/f'{a.case}.md').read_text()
prompt=f'''Use the local skill at {workspace}/skill/SKILL.md to build the contract below with Simplex. Create the actual project, compile it, write and run meaningful acceptance/rejection tests, and fix problems you encounter. Explain the resulting interface, validation, and any language/consensus limitation.

Your workspace is {workspace}. Work inside it. The skill and its bundled references/assets are your only permitted information sources. You may inspect your own source, generated artifacts, test output, and CLI help. Do not browse, search the web, consult other chats, load other skills, or inspect outside files, repositories, documentation, or dependency source. Do not delegate.

Run all shell commands through ./toolbox/run (or its absolute path after changing directories). It supplies Simplex 0.0.12, its test runner, the Rust tools and pre-provisioned package cache, and a sandbox restricting filesystem access and network use. Example: ./toolbox/run simplex init contract. From inside a project, use ../toolbox/run. The initializer's automatic crates.io version-metadata request is the sole remote-network exception; it is not permission to research. Cargo runs offline; local tests are allowed. Keep skill/ and toolbox/ unchanged. Use normal file-editing tools only for your own project inside this workspace. Produce real files and actual CLI/test results, not serialized proposed files. Finish with a concise report.

Contract request:
{request}'''
(record/'prompt.md').write_text(prompt)
hashes={str(f.relative_to(workspace/'skill')):hashlib.sha256(f.read_bytes()).hexdigest() for f in (workspace/'skill').rglob('*') if f.is_file()}
meta={'case':a.case,'run':a.run,'workspace':str(workspace),'model':a.model,'reasoning_effort':a.reasoning,
      'skill_commit':a.skill_commit or subprocess.check_output(['git','rev-parse','HEAD'],cwd=root,text=True).strip(),
      'skill_hashes':hashes,'prompt_sha256':hashlib.sha256(prompt.encode()).hexdigest(),
      'time_limit_seconds':600,'max_attempts_per_case':3,'network_policy':'sandbox denies external network except trusted simplex init package-version request; loopback allowed',
      'tool_hashes':{f.name:hashlib.sha256(f.read_bytes()).hexdigest() for f in (toolbox/'bin').iterdir()}}
(record/'metadata.json').write_text(json.dumps(meta,indent=2)+'\n')
shutil.copy2(toolbox/'run',record/'launcher.py')
(record/'sandbox.sb').write_text(profile)
print(workspace)
