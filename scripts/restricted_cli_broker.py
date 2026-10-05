"""A CLI argv gate. No shell, auxiliary interpreter, network, or domain test helper."""
import base64
import datetime
import hashlib
import json
import os
from pathlib import Path
import re
import signal
import subprocess
import threading
import time

LOCK=threading.Lock()
ACTIVE=set()
ACTIVE_LOCK=threading.Lock()
def stop_active_commands():
    with ACTIVE_LOCK:
        for proc in ACTIVE:
            if proc.poll() is None: os.killpg(proc.pid,signal.SIGTERM)
    # Wait for the serialized command handler to archive its termination result.
    with LOCK: pass
def own_path(workspace,value,write=False):
    p=(workspace/value).resolve()
    if not p.is_relative_to(workspace): raise ValueError('Outside paths are prohibited.')
    if p.is_relative_to(workspace/'toolbox'): raise ValueError('Tool internals are private.')
    if write and p.is_relative_to(workspace/'skill'): raise ValueError('Skill resources are read-only.')
    return p

def argument(workspace,value):
    if isinstance(value,str): return value
    p=own_path(workspace,value['file'])
    result=p.read_text()
    pointer=value.get('pointer')
    if pointer is not None:
        result=json.loads(result)
        for key in pointer.lstrip('/').split('/') if pointer else []:
            key=key.replace('~1','/').replace('~0','~')
            result=result[int(key)] if isinstance(result,list) else result[key]
    encoding=value.get('encoding','text')
    if encoding=='base64-to-hex': result=base64.b64decode(result,validate=True).hex()
    elif encoding=='json': result=json.dumps(result,separators=(',',':'))
    elif isinstance(result,(dict,list)): raise ValueError('Use json encoding for structured arguments.')
    if result is None: raise ValueError('Argument resolved to null.')
    return value.get('prefix','')+str(result)+value.get('suffix','')

def execute_cli(workspace,meta,data,record):
    with LOCK: return _execute(workspace,meta,data,record)

def _execute(workspace,meta,data,record):
    start=time.monotonic();entry={'utc':datetime.datetime.now(datetime.timezone.utc).isoformat(),'input':data}
    result={'stdout':'','stderr':'','exit_code':126}
    try:
        name=data['program']
        if name not in meta['allowed_cli']: raise ValueError('CLI not allowed in this condition.')
        cwd=own_path(workspace,data.get('cwd','.'))
        argv=[argument(workspace,x) for x in data['argv']]
        for arg in argv:
            if any(x in arg.lower() for x in ['http://','https://','file://']): raise ValueError('Network and external resource arguments are prohibited.')
            for p in re.findall(r'/(?:Users|Volumes)/[^\s\"\';,\]\}]+',arg): own_path(workspace,p)
        if name=='simplex' and any(x in argv for x in ['install','regtest']): raise ValueError('This benchmark permits offline init/build/test/help only.')
        if name=='simplex' and 'test' in argv and '--help' not in argv and '--no-simplex' not in argv:
            raise ValueError('Use offline ordinary tests: simplex test --no-simplex. Network test orchestration is unavailable.')
        executable=workspace/'toolbox/bin'/name
        if hashlib.sha256(executable.read_bytes()).hexdigest()!=meta['tool_hashes'][name]: raise ValueError('Trusted tool hash mismatch.')
        env={k:v for k,v in os.environ.items() if not any(x in k.upper() for x in ['API_KEY','AUTH_TOKEN','ACCESS_TOKEN','PROXY'])}
        env.update(PATH=str(workspace/'toolbox/bin')+':/opt/homebrew/bin:/usr/bin:/bin:/usr/sbin:/sbin',
                   CARGO_HOME=meta['cargo_home'],CARGO_NET_OFFLINE='true',RUST_BACKTRACE='0',TMPDIR=str(workspace/'tmp'))
        (workspace/'tmp').mkdir(exist_ok=True)
        command=['/usr/bin/sandbox-exec','-f',str(workspace/'toolbox/offline.sb'),str(executable),*argv]
        timeout=data.get('timeout_seconds',120)
        if not isinstance(timeout,int) or not 1<=timeout<=180: raise ValueError('Timeout must be 1..180 seconds.')
        proc=subprocess.Popen(command,cwd=cwd,env=env,stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True,start_new_session=True)
        with ACTIVE_LOCK: ACTIVE.add(proc)
        try:
            stdout,stderr=proc.communicate(timeout=timeout)
        except subprocess.TimeoutExpired:
            os.killpg(proc.pid,signal.SIGKILL);proc.communicate();raise
        finally:
            with ACTIVE_LOCK: ACTIVE.discard(proc)
        completed=subprocess.CompletedProcess(command,proc.returncode,stdout,stderr)
        entry.update(program=name,argv=argv,cwd=str(cwd),exit_code=completed.returncode)
        result={'stdout':completed.stdout[:12000],'stderr':completed.stderr[-8000:],'exit_code':completed.returncode}
        dest=own_path(workspace,data.get('stdout_file',f'cli-output/{len(list((workspace/"cli-output").glob("*.txt")))+1:03d}.txt'),write=True)
        dest.parent.mkdir(parents=True,exist_ok=True);dest.write_text(completed.stdout)
        stderr_dest=Path(str(dest)+'.stderr.txt');stderr_dest.write_text(completed.stderr)
        result.update(stdout_file=str(dest.relative_to(workspace)),stdout_truncated=len(completed.stdout)>12000,
                      stderr_file=str(stderr_dest.relative_to(workspace)),stderr_truncated=len(completed.stderr)>8000)
        entry['full_stdout']=completed.stdout;entry['full_stderr']=completed.stderr
    except subprocess.TimeoutExpired as error:
        result={'stdout':'','stderr':'CLI timeout; no success result.','exit_code':124};entry['timeout']=True
    except Exception as error:
        result={'stdout':'','stderr':str(error),'exit_code':126};entry['blocked']=True
    entry.update(seconds=time.monotonic()-start,result=result)
    with (record/'commands.jsonl').open('a') as f:f.write(json.dumps(entry)+'\n')
    return result
