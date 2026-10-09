#!/usr/bin/env python3
"""Replay untouched saved C09/C13 contracts and C12 interface through pinned BitMachine executor.

Run from any directory: python3 /absolute/repo/benchmarks/spec-audit-2026-10-09/evidence/replay-c09-c16.py
Writes only c09-c16-fresh-results.json and c09-c16-fresh-run.json beside this script.
VM/jet environment acceptance is not blockchain inclusion, Taproot validation,
UTXO-age validation, or confidential balance/proof validation.
"""
from pathlib import Path
import datetime
import hashlib
import json
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
BINARY = ROOT / ".cache/std-validation-target/debug/simplicity-audit-vectors"
EXPECTED_BINARY_SHA256 = "ddd6f37c00da0d1ef1ab99aa06ccdca97d8822da9511440ea412428103014230"
VECTORS = HERE / "c09-c16-fresh-vectors.json"
RESULTS = HERE / "c09-c16-fresh-results.json"
RUN = HERE / "c09-c16-fresh-run.json"

def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()

if sha(BINARY) != EXPECTED_BINARY_SHA256:
    raise SystemExit("Pinned executor SHA256 mismatch; no execution performed.")
raw_vectors = VECTORS.read_text()
vectors = json.loads(raw_vectors)
source_manifest = {}
for vector in vectors:
    source = Path(vector["source"])
    actual = sha(source)
    if actual != vector["_audit_source_sha256"]:
        raise SystemExit("Saved contract SHA256 mismatch: " + str(source))
    source_manifest[str(source)] = actual
command = [str(BINARY), "/dev/stdin"]
process = subprocess.run(command, input=raw_vectors, text=True, capture_output=True, check=False)
if process.returncode:
    raise SystemExit("Executor failed: " + process.stderr)
parsed = json.loads(process.stdout)
if len(parsed) != len(vectors):
    raise SystemExit("Executor returned incorrect number of results.")
RESULTS.write_text(process.stdout)
run = {
    "utc_executed_at": datetime.datetime.now(datetime.timezone.utc).isoformat(),
    "command": command,
    "stdin_file": str(VECTORS),
    "replay_command": [sys.executable, str(Path(__file__).resolve())],
    "binary_sha256": sha(BINARY),
    "vectors_sha256": sha(VECTORS),
    "raw_results_sha256": sha(RESULTS),
    "script_sha256": sha(Path(__file__).resolve()),
    "returncode": process.returncode,
    "stderr": process.stderr,
    "source_sha256": source_manifest,
    "engine_source": str(ROOT / "benchmarks/std-vs-raw-2026-10-09/validation/engine/src/lib.rs"),
    "engine_source_sha256": sha(ROOT / "benchmarks/std-vs-raw-2026-10-09/validation/engine/src/lib.rs"),
    "engine_lock_sha256": sha(ROOT / "benchmarks/std-vs-raw-2026-10-09/validation/engine/Cargo.lock"),
    "key_fixture": "@PK1/@SIG1 are deterministic known private key1; C09 hot key is private key3. C13 parameter1G supports execution tests; no positive signature under original fixed9bef key is claimed.",
    "acceptance_scope": "BitMachine/jet environment only. C09 saved state-variation vectors are not chain-valid balance/Taproot proof demonstrations. C13 fee1000 vector balances explicit asset0 input100000 against payment50000,change49000,fee1000, but no blockchain acceptance is claimed.",
    "nifb_signature_method": "engine/src/lib.rs:26-37 independently computes nested C13 reference digest;119-122 signs it and sig_all separately.",
    "original_vector_files": [str(ROOT / "benchmarks/std-vs-raw-2026-10-09" / name / "vectors.json") for name in ["c09-raw","c09-std","c13-raw","c13-std"]],
    "balanced_fee_vector_edits": "Clone first valid reference vector, set inputs=[asset0,value100000,script51,sequence0xfffffffe],version2,locktime1734967235,fee1000,signature@SIG1. Outputs payment50000/script51 and change49000/script52 remain. Predicate expected false because strict requested fee cap is<1000.",
}
RUN.write_text(json.dumps(run, indent=2) + "\n")
print(json.dumps({"vectors": len(vectors), "results": str(RESULTS), "run": str(RUN), "returncode": process.returncode}, indent=2))
