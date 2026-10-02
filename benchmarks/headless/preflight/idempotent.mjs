import policy from './policy.mjs';import {spawnSync} from 'node:child_process';let gate;policy({on:(_,fn)=>gate=fn});
for(const command of ["../toolbox/run cargo check --offline 2>&1", "printf '%s' 'hello'", "cat /Users/brenorb/code/PROJECTS/BLOCKSTREAM/anonymized-contract-implementations.md"]){
 const a=await gate({toolName:'bash',input:{command,cwd:process.env.BENCHMARK_WORKSPACE+'/probe'}});
 const b=await gate({toolName:'bash',input:a.input});
 if(a.input.command!==b.input.command)throw Error('gate must be idempotent');
 const s=spawnSync('/bin/sh',['-c',b.input.command],{cwd:b.input.cwd,encoding:'utf8'});
 console.log(JSON.stringify({command,status:s.status,stdout:s.stdout.slice(-120),stderr:s.stderr.slice(-160)}));
 if((s.status===0)!==!command.startsWith('cat'))throw Error('unexpected command result');
}
