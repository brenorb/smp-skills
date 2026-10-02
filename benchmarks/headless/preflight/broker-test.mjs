import policy from './policy.mjs';import {spawnSync} from 'node:child_process';let gate;policy({on:(_,fn)=>gate=fn});
for(const [command,cwd] of [['cd '+process.env.BENCHMARK_WORKSPACE+' && ./toolbox/run simplex init probe && ls probe',process.env.BENCHMARK_WORKSPACE],['../toolbox/run simplex build',process.env.BENCHMARK_WORKSPACE+'/probe'],['../toolbox/run cargo check --offline',process.env.BENCHMARK_WORKSPACE+'/probe']]){
 const r=await gate({toolName:'bash',input:{command,cwd}});if(r.block)throw Error(r.reason);const b=await gate({toolName:'bash',input:r.input});if(r.input.command!==b.input.command)throw Error('non-idempotent');
 const x=spawnSync('/bin/sh',['-c',b.input.command],{cwd:b.input.cwd,encoding:'utf8'});console.log(JSON.stringify({command,status:x.status,stdout:x.stdout.slice(-400),stderr:x.stderr.slice(-200)}));if(x.status!==0)throw Error('bad command');
}
