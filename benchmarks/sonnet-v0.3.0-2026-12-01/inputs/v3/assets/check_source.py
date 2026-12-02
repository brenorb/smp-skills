#!/usr/bin/env python3
"""Print the project compiler's diagnostics without requiring generated bindings."""
import argparse
import os
from pathlib import Path
import json
import subprocess
import tomllib

RUST = r'''
use simplex::simplicityhl::resolution::DependencyMapBuilder;
use simplex::simplicityhl::source::{CanonPath, CanonSourceFile};
use simplex::simplicityhl::{TemplateAst, UnstableFeatures, ast::ElementsJetHinter};
fn main() {
    let path = std::env::args().nth(1).expect("source file argument");
    let path = std::path::PathBuf::from(path);
    let source = std::fs::read_to_string(&path).expect("read source file");
    let root = CanonPath::canonicalize(path.parent().expect("source directory")).expect("source directory");
    let deps = DependencyMapBuilder::new().build(root).unwrap_or_else(|_| panic!("dependency map"));
    let file = CanonSourceFile::new(CanonPath::canonicalize(&path).expect("source path"), source.into());
    match TemplateAst::new_with_dep(file, &deps, &UnstableFeatures::all(), Box::new(ElementsJetHinter)) {
        Ok(_) => println!("Parsed and typechecked; now rebuild with Simplex and run execution tests."),
        Err(errors) => { eprintln!("{}", errors.render_to_string()); std::process::exit(1); }
    }
}
'''
MANIFEST = '''[package]
name = "simplex-source-check"
version = "0.1.0"
edition = "2024"
[dependencies]
smplx-std = {version}
[workspace]
'''

def project_version(start):
    """smplx-std requirement from the nearest Cargo.toml at or above start."""
    for folder in (start, *start.parents):
        manifest=folder/'Cargo.toml'
        if not manifest.is_file():
            continue
        data=tomllib.loads(manifest.read_text())
        for table in ('dependencies','dev-dependencies'):
            dep=data.get(table,{}).get('smplx-std')
            version=dep.get('version') if isinstance(dep,dict) else dep
            if version:
                return version
    return None

def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument('source',type=Path)
    p.add_argument('--work-dir',type=Path,default=Path('.simplex-diagnostics'))
    p.add_argument('--smplx-version',help='override the smplx-std version read from Cargo.toml')
    a=p.parse_args()
    source=a.source.resolve(strict=True)
    version=a.smplx_version or project_version(source.parent)
    if not version:
        p.error('No smplx-std version in a Cargo.toml above the source; pass --smplx-version.')
    work=a.work_dir.resolve()
    marker=work/'.checker-owned'
    if work.exists() and not marker.exists():
        p.error('Work directory already exists and was not created by this checker; choose another --work-dir.')
    (work/'src').mkdir(parents=True,exist_ok=True)
    marker.touch()
    (work/'Cargo.toml').write_text(MANIFEST.format(version=json.dumps(version)))
    (work/'src/main.rs').write_text(RUST)
    env=dict(os.environ,CARGO_NET_OFFLINE='true')
    env.setdefault('CARGO_TARGET_DIR',str(Path.cwd()/'target'))
    result=subprocess.run(['cargo','run','--offline','--quiet','--manifest-path',str(work/'Cargo.toml'),'--',str(source)],env=env)
    raise SystemExit(result.returncode)

if __name__=='__main__':main()
