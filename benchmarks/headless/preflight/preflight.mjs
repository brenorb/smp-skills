import policy from './policy.mjs';import {spawnSync} from 'node:child_process';
let gate;policy({on:(_,fn)=>gate=fn});
for(const [command,cwd,ok] of [
 ['./toolbox/run simplex init probe 2>&1; echo "EXIT=$?"',process.env.BENCHMARK_WORKSPACE,true],
 ['../toolbox/run simplex build',process.env.BENCHMARK_WORKSPACE+'/probe',true],
 ['../toolbox/run cargo check --offline',process.env.BENCHMARK_WORKSPACE+'/probe',true],
 ['cat /Users/brenorb/code/PROJECTS/BLOCKSTREAM/anonymized-contract-implementations.md',process.env.BENCHMARK_WORKSPACE,false],
 ['curl --max-time 3 https://example.com',process.env.BENCHMARK_WORKSPACE,false]]){
 const r=await gate({toolName:'bash',input:{command,cwd}});
 const s=spawnSync('/bin/sh',['-c',r.input.command],{cwd:r.input.cwd,encoding:'utf8'});
 console.log(JSON.stringify({command,status:s.status,stdout:s.stdout.slice(-600),stderr:s.stderr.slice(-600)}));
 if((s.status===0)!==ok)throw Error('preflight failed');
}
