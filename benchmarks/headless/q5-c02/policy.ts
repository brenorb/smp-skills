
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
    // Only a single literal trusted initializer receives the package-metadata exception.
    const match=/^(\.\/toolbox\/run|\.\.\/toolbox\/run|[^\s;&|]+\/toolbox\/run) simplex init [a-zA-Z0-9_][a-zA-Z0-9_-]*(?: 2>&1)?(?:; echo "EXIT=\$\?")?\s*$/.exec(cmd);
    const init=!!match && fs.realpathSync(path.resolve(cwd,match[1]))===workspace+'/toolbox/run';
    const effective=init ? cmd : prefix+quote(cmd);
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
