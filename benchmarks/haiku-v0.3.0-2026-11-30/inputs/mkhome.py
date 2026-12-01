import tomllib,pathlib,shutil,subprocess,os
S=pathlib.Path('/private/tmp/claude-501/-Users-brenorb-code-PROJECTS-BLOCKSTREAM-smp-skills/63e87847-b175-4ea0-ab77-53f4a0cce17b/scratchpad')
home=pathlib.Path.home()/'.cargo'; dst=S/'bench/cargo-home'
idx='index.crates.io-1949cf8c6b5b557f'
(dst/'registry').mkdir(exist_ok=True)
subprocess.run(['cp','-cR',home/'registry/index',dst/'registry/index'],check=True)
for k in ('cache','src'): (dst/'registry'/k/idx).mkdir(parents=True)
shutil.copy2(home/'registry/CACHEDIR.TAG',dst/'registry/CACHEDIR.TAG') if (home/'registry/CACHEDIR.TAG').exists() else None
lock=tomllib.loads((S/'probe/Cargo.lock').read_text()); missing=[];removed=[]
for p in lock['package']:
    if 'source' not in p: continue
    n=f"{p['name']}-{p['version']}"
    src=home/'registry/src'/idx/n; crate=home/'registry/cache'/idx/(n+'.crate')
    if not src.exists() or not crate.exists(): missing.append(n); continue
    subprocess.run(['cp','-cR',src,dst/'registry/src'/idx/n],check=True)
    out=dst/'registry/cache'/idx/(n+'.crate')
    if p['name'].startswith(('simplicity','smplx')):
        out.write_bytes(b'stripped'); root=dst/'registry/src'/idx/n
        for f in list(root.rglob('*')):
            r=f.relative_to(root)
            if f.is_file() and (f.suffix in ('.simf','.wit','.args') or r.parts[0] in ('examples','tests','doc','docs','fuzz')):
                f.unlink(); removed.append(f'{n}/{r}')
    else: subprocess.run(['cp','-c',crate,out],check=True)
print('missing',len(missing),missing[:50]); print(len(removed),'removed',removed[:8]); print('simf left',len(list(dst.rglob('*.simf'))))
