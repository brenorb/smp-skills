#!/usr/bin/env python3
"""Fresh OMP sessions, frozen skill, local Splash usage, and workspace tool gate."""
import argparse
import datetime
import hashlib
import http.client
import json
import os
from pathlib import Path
import signal
import shutil
import subprocess
import threading
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

ROOT = Path(__file__).resolve().parents[1]
MODEL = 'incoai/Qwen3.8-27B-Splash'
OMP = Path('/Users/brenorb/.nvm/versions/node/v24.21.0/bin/omp')
POLICY = r'''
import fs from 'node:fs';
import path from 'node:path';
export default function(pi) {
 const workspace=process.env.BENCHMARK_WORKSPACE;
 const log=process.env.BENCHMARK_POLICY_LOG;
 const inside=p=>p===workspace || p.startsWith(workspace+'/');
 function canonical(p) {
  const resolved=path.resolve(workspace,p);
  if(fs.existsSync(resolved)) return fs.realpathSync(resolved);
  return path.join(canonical(path.dirname(resolved)),path.basename(resolved));
 }
 const quote=s=>"'"+s.replaceAll("'","'\\''")+"'";
 pi.on('tool_call',async event=>{
  const args=event.input;
  let result;
  try {
   if(event.toolName==='bash') {
    const cwd=canonical(args.cwd || workspace);
    if(!inside(cwd)) throw Error('Shell cwd must stay in your workspace.');
    const prefix='/usr/bin/env BENCHMARK_OUTER_SANDBOX=1 /usr/bin/sandbox-exec -f '+quote(workspace+'/toolbox/offline.sb')+' /bin/sh -c ';
    let cmd=args.command;
    // OMP persists revised arguments in model-visible history. Normalize a copied
    // trusted wrapper so the gate remains idempotent across later tool calls.
    while(cmd.startsWith(prefix)) {
     const encoded=cmd.slice(prefix.length);
     if(!/^'(?:[^']|'\\'')*'$/.test(encoded)) break;
     cmd=encoded.slice(1,-1).replaceAll("'\\''","'");
    }
    for(const match of cmd.matchAll(/\/(?:Users|Volumes)\/[^\s'";|&<>)]*/g)) {
     if(!inside(canonical(match[0]))) throw Error('Outside files and dependency-cache inspection are prohibited. Use the provisioned CLI tools.');
    }
    const effective=prefix+quote(cmd);
    result={input:{...args,cwd,command:effective}};
   } else {
    const declared=args.paths || args.path;
    const paths=Array.isArray(declared) ? declared : String(declared || workspace).split(';');
    for(const raw of paths) {
     if(raw.includes('://')) throw Error('External resources are prohibited.');
     const target=canonical(raw.trim().replace(/:\d[^/]*$/,''));
     if(!inside(target)) throw Error('Only your workspace is permitted.');
     if(['write','edit'].includes(event.toolName) &&
        (target===workspace+'/skill'||target.startsWith(workspace+'/skill/')||
         target===workspace+'/toolbox'||target.startsWith(workspace+'/toolbox/')))
       throw Error('Skill and toolbox are read-only.');
    }
   }
  } catch(e) { result={block:true,reason:e.message}; }
  fs.appendFileSync(log,JSON.stringify({utc:new Date().toISOString(),tool:event.toolName,input:args,blocked:!!result?.block,effective:result?.input,reason:result?.reason})+'\n');
  return result;
 });
}
'''

def main():
    parser=argparse.ArgumentParser()
    parser.add_argument('run')
    parser.add_argument('--limit',type=int,default=600)
    parser.add_argument('--max-output-tokens',type=int,default=8192)
    parser.add_argument('--record-dir',default='benchmarks/headless')
    parser.add_argument('--restricted-cli',action='store_true')
    a=parser.parse_args()
    record=ROOT/a.record_dir/a.run
    meta=json.loads((record/'metadata.json').read_text())
    meta.update(time_limit_seconds=a.limit,max_output_tokens=a.max_output_tokens)
    (record/'metadata.json').write_text(json.dumps(meta,indent=2)+'\n')
    workspace=Path(meta['workspace'])
    control=ROOT/'.cache/headless'/a.run
    control.mkdir(parents=True,exist_ok=False)
    state=control/'state'
    state.mkdir()
    config=state/'config.yml'
    config.write_text('async:\n  enabled: false\nbash:\n  autoBackground:\n    enabled: false\n')
    shutil.copy2(config,record/'omp-config.yml')
    policy=control/'policy.ts'
    policy_source=(ROOT/'scripts/restricted_cli.ts').read_text() if a.restricted_cli else POLICY
    policy.write_text(policy_source)
    (record/'policy.ts').write_text(policy_source)
    audit=record/'tool-policy.jsonl'
    audit.touch()
    if not a.restricted_cli: prepare_shell(workspace,record)
    api=record/'api'
    api.mkdir()
    requests=[]
    lock=threading.Lock()
    class Proxy(BaseHTTPRequestHandler):
        protocol_version='HTTP/1.1'
        def log_message(self,*args): pass
        def do_GET(self): self.forward(False)
        def do_POST(self):
            if self.path=='/execute' and a.restricted_cli:
                from restricted_cli_broker import execute_cli
                data=json.loads(self.rfile.read(int(self.headers.get('Content-Length','0'))))
                result=execute_cli(workspace,meta,data,record)
                body=json.dumps(result).encode()
                self.send_response(200)
                self.send_header('Content-Type','application/json')
                self.send_header('Content-Length',str(len(body)))
                self.end_headers();self.wfile.write(body);return
            if self.path=='/initialize':
                if a.restricted_cli:
                    self.send_error(403);return
                data=json.loads(self.rfile.read(int(self.headers.get('Content-Length','0'))))
                result=broker_init(workspace,data)
                with (record/'init-broker.jsonl').open('a') as log: log.write(json.dumps(result)+'\n')
                body=json.dumps(result).encode()
                self.send_response(200)
                self.send_header('Content-Type','application/json')
                self.send_header('Content-Length',str(len(body)))
                self.end_headers();self.wfile.write(body);return
            self.forward(True)
        def forward(self,post):
            if self.path not in ['/v1/models','/v1/chat/completions']:
                self.send_error(403); return
            body=self.rfile.read(int(self.headers.get('Content-Length','0'))) if post else None
            info=None
            if post:
                data=json.loads(body)
                restored=restore_tool_history(data,audit)
                body=json.dumps(data).encode()
                with lock:
                    n=len(requests)+1
                    info={'request':n,'model':data.get('model'),'reasoning_effort':data.get('reasoning_effort'),
                          'tools':[x['function']['name'] for x in data.get('tools',[])],
                          'message_count':len(data.get('messages',[])),'restored_tool_history':restored,'usage':None,'complete':False}
                    requests.append(info)
                (api/f'{n:03d}-request.json').write_bytes(body)
            begun=time.monotonic()
            conn=http.client.HTTPConnection('127.0.0.1',8000,timeout=660)
            try:
                conn.request('POST' if post else 'GET',self.path,body,{'Content-Type':'application/json'})
                response=conn.getresponse()
                self.send_response(response.status)
                self.send_header('Content-Type',response.getheader('Content-Type','application/json'))
                self.send_header('Connection','close')
                self.end_headers()
                stream=(api/f'{info["request"]:03d}-response.sse').open('wb') if info else None
                try:
                    while True:
                        line=response.readline()
                        if not line: break
                        if stream: stream.write(line); stream.flush()
                        if info and line.startswith(b'data: '):
                            payload=line[6:].strip()
                            if payload==b'[DONE]': info['complete']=True
                            else:
                                try:
                                    chunk=json.loads(payload)
                                    if chunk.get('usage'): info['usage']=chunk['usage']
                                except json.JSONDecodeError: pass
                        self.wfile.write(line); self.wfile.flush()
                finally:
                    if stream: stream.close()
            except Exception as error:
                if info: info['error']=str(error)
            finally:
                conn.close()
                if info:
                    info['seconds']=time.monotonic()-begun
                    (api/f'{info["request"]:03d}-metrics.json').write_text(json.dumps(info,indent=2)+'\n')
                self.close_connection=True
    server=ThreadingHTTPServer(('127.0.0.1',0),Proxy)
    threading.Thread(target=server.serve_forever,daemon=True).start()
    (state/'models.yml').write_text(f'''providers:
  splash:
    baseUrl: http://127.0.0.1:{server.server_port}/v1
    auth: none
    api: openai-completions
    models:
      - id: {MODEL}
        name: Qwen3.8 27B (Splash)
        contextWindow: 262144
        maxTokens: {a.max_output_tokens}
        reasoning: true
        input: [text]
        compat:
          supportsReasoningEffort: true
          qwenTemplateReasoningEffort: true
''')
    env={k:v for k,v in os.environ.items() if not any(x in k.upper() for x in ['API_KEY','AUTH_TOKEN','ACCESS_TOKEN'])}
    env.update(PI_CODING_AGENT_DIR=str(state),BENCHMARK_WORKSPACE=str(workspace),BENCHMARK_POLICY_LOG=str(audit),
               BENCHMARK_INIT_URL=f'http://127.0.0.1:{server.server_port}/initialize',
               PATH=str(OMP.parent)+':/opt/homebrew/bin:/usr/bin:/bin:/usr/sbin:/sbin')
    env.update(BENCHMARK_EXEC_URL=f'http://127.0.0.1:{server.server_port}/execute',
               BENCHMARK_ALLOWED_CLI=json.dumps(meta.get('allowed_cli',[])))
    command=[str(OMP),'-p','--mode','json','--model',f'splash/{MODEL}','--thinking','low',
             '--cwd',str(workspace),'--session-dir',str(control/'sessions'),'--no-extensions',
             '--config',str(config),
             '-e',str(policy),'--no-skills','--no-rules','--no-lsp','--no-pty','--no-title','--no-prewalk',
             '--tools','read,edit,write,grep,glob,cli,files' if a.restricted_cli else 'read,bash,edit,write,grep,glob','--auto-approve','--max-time',str(a.limit),
             (record/'prompt.md').read_text()]
    (record/'invocation.json').write_text(json.dumps(command,indent=2)+'\n')
    start=time.monotonic()
    utc=datetime.datetime.now(datetime.timezone.utc).isoformat()
    with (record/'stdout.jsonl').open('w') as output,(record/'stderr.txt').open('w') as errors:
        proc=subprocess.Popen(command,cwd=workspace,env=env,stdout=output,stderr=errors,start_new_session=True)
        (record/'pid').write_text(str(proc.pid)+'\n')
        timed_out=False
        try: proc.wait(timeout=a.limit+30)
        except subprocess.TimeoutExpired:
            timed_out=True
            os.killpg(proc.pid,signal.SIGTERM)
            try: proc.wait(timeout=5)
            except subprocess.TimeoutExpired: os.killpg(proc.pid,signal.SIGKILL); proc.wait()
    duration=time.monotonic()-start
    if a.restricted_cli:
        from restricted_cli_broker import stop_active_commands
        stop_active_commands()
    server.shutdown()
    usage=[x['usage'] for x in requests if x['usage']]
    runner_version=subprocess.check_output([str(OMP),'--version'],text=True).strip()
    metrics={'model':MODEL,'reasoning_effort':'low','runner':runner_version,
             'started_at':utc,'seconds':duration,'exit_code':proc.returncode,'timed_out':timed_out,
             'api_requests':requests,'usage':{'prompt_tokens':sum(x.get('prompt_tokens',0) for x in usage),
             'completion_tokens':sum(x.get('completion_tokens',0) for x in usage),
             'total_tokens':sum(x.get('total_tokens',0) for x in usage)},
             'missing_usage_requests':len(requests)-len(usage),
             'verified_low':bool(requests) and all(x['model']==MODEL and x['reasoning_effort']=='low' for x in requests)}
    cached=[x.get('prompt_tokens_details',{}).get('cached_tokens') for x in usage]
    reasoning=[x.get('completion_tokens_details',{}).get('reasoning_tokens') for x in usage]
    metrics['usage']['cached_input_tokens']=sum(cached) if all(x is not None for x in cached) else None
    metrics['usage']['reasoning_tokens']=sum(reasoning) if all(x is not None for x in reasoning) else None
    metrics['usage']['uncached_input_plus_output']=metrics['usage']['total_tokens']-sum(cached) if all(x is not None for x in cached) else None
    (record/'metrics.json').write_text(json.dumps(metrics,indent=2)+'\n')
    if (control/'sessions').exists(): shutil.copytree(control/'sessions',record/'sessions')
    if (workspace/'toolbox/commands.jsonl').exists(): shutil.copy2(workspace/'toolbox/commands.jsonl',record/'commands.jsonl')
    hashes={str(f.relative_to(workspace/'skill')):hashlib.sha256(f.read_bytes()).hexdigest() for f in (workspace/'skill').rglob('*') if f.is_file()}
    (record/'access-audit.json').write_text(json.dumps({'skill_unchanged':hashes==meta['skill_hashes'],
        'policy_calls':sum(1 for _ in audit.open()),'skill_hashes':hashes},indent=2)+'\n')
    print(json.dumps({k:v for k,v in metrics.items() if k!='api_requests'}),flush=True)

def prepare_shell(workspace,record):
    # Avoid nested macOS sandbox-exec; the tool gate always installs the outer one.
    profile=workspace/'toolbox/offline.sb'
    profile.write_text(profile.read_text()+'\n(allow file-write* (literal '+json.dumps(str(workspace/'toolbox/commands.jsonl'))+'))\n')
    (record/'sandbox.sb').write_text(profile.read_text())
    launcher=workspace/'toolbox/run'
    launcher.write_text(launcher.read_text().replace(
        'result=subprocess.run(["/usr/bin/sandbox-exec","-f",str(profile),*args],env=env)',
        '''if init and env.get("BENCHMARK_OUTER_SANDBOX")=="1" and env.get("BENCHMARK_INIT_URL"):
 import urllib.request,types
 body=json.dumps({"cwd":os.getcwd(),"name":sys.argv[3] if len(sys.argv)>3 else None}).encode()
 request=urllib.request.Request(env["BENCHMARK_INIT_URL"],body,{"Content-Type":"application/json"})
 with urllib.request.urlopen(request,timeout=90) as response: payload=json.load(response)
 print(payload["stdout"],end="")
 print(payload["stderr"],end="",file=sys.stderr)
 result=types.SimpleNamespace(returncode=payload["exit_code"])
else:
 command=args if env.get("BENCHMARK_OUTER_SANDBOX")=="1" else ["/usr/bin/sandbox-exec","-f",str(profile),*args]
 result=subprocess.run(command,env=env)'''))
    shutil.copy2(launcher,record/'launcher.py')

def restore_tool_history(data,audit):
    """Keep sandbox rewriting out of model-visible history; preserve original calls."""
    calls=[json.loads(line) for line in audit.read_text().splitlines()]
    restored=0
    for message in data.get('messages',[]):
        for tool in message.get('tool_calls',[]):
            function=tool.get('function',{})
            if function.get('name')!='bash': continue
            try: args=json.loads(function['arguments'])
            except (KeyError,json.JSONDecodeError): continue
            for call in reversed(calls):
                effective=call.get('effective',{})
                original=call.get('input',{})
                if (effective.get('command')==args.get('command') and
                    effective.get('cwd')==args.get('cwd') and
                    effective.get('command')!=original.get('command')):
                    args['command']=original['command']
                    if 'cwd' in original: args['cwd']=original['cwd']
                    else: args.pop('cwd',None)
                    function['arguments']=json.dumps(args)
                    restored+=1
                    break
    return restored

def broker_init(workspace,data):
    """Execute only the trusted initializer outside the shell's outer sandbox."""
    import re
    started=time.monotonic()
    try:
        cwd=Path(data['cwd']).resolve()
        if not cwd.is_relative_to(workspace): raise ValueError('Initializer cwd must stay in the workspace.')
        name=data.get('name')
        if name is not None and not re.fullmatch(r'[a-zA-Z0-9_][a-zA-Z0-9_-]*',name): raise ValueError('Invalid initializer name.')
        argv=[str(workspace/'toolbox/bin/simplex'),'init']+([name] if name is not None else [])
        env=dict(os.environ,PATH=str(workspace/'toolbox/bin')+':/opt/homebrew/bin:/usr/bin:/bin:/usr/sbin:/sbin',
                 CARGO_HOME=str(ROOT/'.cache/runtime/cargo-home'),CARGO_NET_OFFLINE='true')
        result=subprocess.run(['/usr/bin/sandbox-exec','-f',str(workspace/'toolbox/init.sb'),*argv],
                              cwd=cwd,env=env,capture_output=True,text=True,timeout=60)
        return {'cwd':str(cwd),'name':name,'stdout':result.stdout,'stderr':result.stderr,
                'exit_code':result.returncode,'seconds':time.monotonic()-started}
    except Exception as error:
        return {'stdout':'','stderr':str(error)+'\n','exit_code':126,'seconds':time.monotonic()-started}

if __name__=='__main__': main()
