#!/usr/bin/python3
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
env["CARGO_HOME"]='/Users/brenorb/code/PROJECTS/BLOCKSTREAM/smp-skills/.cache/runtime/cargo-home'
env["CARGO_NET_OFFLINE"]="true"
env["RUST_BACKTRACE"]="0"
started=time.monotonic()
if init and env.get("BENCHMARK_OUTER_SANDBOX")=="1" and env.get("BENCHMARK_INIT_URL"):
 import urllib.request,types
 body=json.dumps({"cwd":os.getcwd(),"name":sys.argv[3] if len(sys.argv)>3 else None}).encode()
 request=urllib.request.Request(env["BENCHMARK_INIT_URL"],body,{"Content-Type":"application/json"})
 with urllib.request.urlopen(request,timeout=90) as response: payload=json.load(response)
 print(payload["stdout"],end="")
 print(payload["stderr"],end="",file=sys.stderr)
 result=types.SimpleNamespace(returncode=payload["exit_code"])
else:
 command=args if env.get("BENCHMARK_OUTER_SANDBOX")=="1" else ["/usr/bin/sandbox-exec","-f",str(profile),*args]
 result=subprocess.run(command,env=env)
entry={"utc":datetime.datetime.utcnow().isoformat()+"Z","cwd":os.getcwd(),"argv":sys.argv[1:],"init_metadata_network_exception":bool(init),"seconds":time.monotonic()-started,"exit_code":result.returncode}
with (box/"commands.jsonl").open("a") as file: file.write(json.dumps(entry)+"\n")
raise SystemExit(result.returncode)
