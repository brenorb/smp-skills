import fs from 'node:fs';
import path from 'node:path';

export default function(pi) {
 const z=pi.zod;
 const root=process.env.BENCHMARK_WORKSPACE;
 const allowed=JSON.parse(process.env.BENCHMARK_ALLOWED_CLI);
 const inside=p=>p===root || p.startsWith(root+'/');
 function canonical(p) {
  const full=path.resolve(root,p);
  if(fs.existsSync(full)) return fs.realpathSync(full);
  return path.join(canonical(path.dirname(full)),path.basename(full));
 }
 function check(p,write=false) {
  const target=canonical(p);
  if(!inside(target)) throw Error('Only your workspace is accessible.');
  if(target===root+'/toolbox'||target.startsWith(root+'/toolbox/')) throw Error('Tool internals are private; use CLI help.');
  if(write&&(target===root+'/skill'||target.startsWith(root+'/skill/'))) throw Error('Skill resources are read-only.');
  return target;
 }
 pi.on('tool_call',async event=>{
  let result;
  try {
   if(!['read','edit','write','grep','glob','cli','files'].includes(event.toolName)) throw Error('Only workspace files and the assigned CLIs are permitted.');
   if(event.toolName==='cli') {
    if(!allowed.includes(event.input.program)) throw Error('This CLI is unavailable in your condition.');
    check(event.input.cwd||'.');
   } else if(event.toolName==='files') {
    check(event.input.path,true);
    if(event.input.source) check(event.input.source);
   } else {
    const declared=event.input.paths||event.input.path||'.';
    const paths=Array.isArray(declared)?declared:String(declared).split(';');
    for(const p of paths) {
     if(p.includes('://')) throw Error('External resources are unavailable.');
     check(p.trim().replace(/:\d[^/]*$/,''),['edit','write'].includes(event.toolName));
    }
   }
  } catch(e) { result={block:true,reason:e.message}; }
  fs.appendFileSync(process.env.BENCHMARK_POLICY_LOG,JSON.stringify({utc:new Date().toISOString(),tool:event.toolName,input:event.input,blocked:!!result?.block,reason:result?.reason})+'\n');
  return result;
 });
 const ref=z.object({file:z.string(),pointer:z.string().optional(),encoding:z.enum(['text','json','base64-to-hex']).optional(),prefix:z.string().optional(),suffix:z.string().optional()});
 pi.registerTool({
  name:'cli',label:'Assigned CLI',
  description:`Execute exactly one assigned command without a shell. Available programs: ${allowed.join(', ')}. argv entries may be strings or references to your saved output: {file, pointer:'/json/key', encoding:'text'|'json'|'base64-to-hex', prefix, suffix}. These references only read/encode workspace data. stdout_file optionally saves complete stdout. Exit code and output are returned; interpret any CLI JSON success/error fields too.`,
  parameters:z.object({program:z.enum(allowed),argv:z.array(z.union([z.string(),ref])),cwd:z.string().optional(),stdout_file:z.string().optional(),timeout_seconds:z.number().int().min(1).max(180).optional()}),
  async execute(_id,args,_update,_ctx,signal) {
   const response=await fetch(process.env.BENCHMARK_EXEC_URL,{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify(args),signal});
   const result=await response.json();
   return {content:[{type:'text',text:JSON.stringify(result)}],details:result,isError:result.exit_code!==0};
  }
 });
 pi.registerTool({
  name:'files',label:'Workspace files',description:'Create a directory, copy a workspace/skill file, or remove your own file. Filesystem operations only; cannot execute programs.',
  parameters:z.object({action:z.enum(['mkdir','copy','remove']),path:z.string(),source:z.string().optional()}),
  async execute(_id,args) {
   const target=check(args.path,true);
   if(args.action==='mkdir') fs.mkdirSync(target,{recursive:true});
   if(args.action==='copy') { fs.mkdirSync(path.dirname(target),{recursive:true});fs.copyFileSync(check(args.source),target); }
   if(args.action==='remove') fs.rmSync(target,{recursive:true,force:true});
   return {content:[{type:'text',text:JSON.stringify({action:args.action,path:target})}],details:{}};
  }
 });
}
